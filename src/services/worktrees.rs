//! Worktrees: more checkouts of a repo, each on its own branch in `<repo>.worktrees/<name>`, so
//! several agents can work on different branches at once. A Worktree is a Project under its repo's.
//! git is the source of truth for which checkouts exist; the rows follow it.

use laravel::model::create;
use serde::Serialize;

use crate::models::{Environment, Project};
use crate::services::execution::quote;
use crate::services::{folder_copies, git};

/// One entry of `git worktree list`.
#[derive(Debug, PartialEq, Clone)]
pub struct Checkout {
    pub path: String,
    /// None on a detached HEAD.
    pub branch: Option<String>,
    /// The repo's own folder, listed first.
    pub main: bool,
    /// Its folder is gone; git still holds its branch until `git worktree prune`.
    pub prunable: bool,
}

/// What git says of one Worktree row, for the sidebar.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeState {
    pub project_id: u64,
    /// The branch it is on now; none on a detached HEAD or when its folder is gone.
    pub branch: Option<String>,
    /// Its folder is gone from disk.
    pub missing: bool,
    /// A Folder Copy whose nested repos are on different branches.
    pub is_mixed: bool,
}

/// What a scan of a repo's checkouts found.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Scan {
    /// The branch the repo's own folder is on; none when it isn't a repo.
    pub branch: Option<String>,
    pub worktrees: Vec<WorktreeState>,
    /// How many checkouts were new to the sidebar and became rows.
    pub adopted: usize,
}

/// The repo's checkouts, as `git worktree list --porcelain` gives them; an error when it isn't a repo.
pub async fn list(environment: &Environment, folder: &str) -> Result<Vec<Checkout>, String> {
    let output = git::read(environment, folder, &["worktree", "list", "--porcelain"], false).await?;
    Ok(parse(&output))
}

/// Reads the repo's checkouts: those in `<repo>.worktrees/` that the sidebar doesn't list become
/// Worktree rows, and each row says which branch it is on or that its folder is gone.
pub async fn scan(repo: &Project) -> laravel::Result<Scan> {
    let environment = Environment::find_or_fail(repo.environment_id).await?;
    let Ok(checkouts) = list(&environment, &repo.path).await else {
        // Not a repo, so its Worktrees are Folder Copies; unreachable, the rows stay as they were...
        return Ok(Scan {
            branch: None,
            worktrees: copy_states(&environment, repo).await?,
            adopted: 0,
        });
    };

    let rows = Project::query().filter(Project::parent_id.eq(repo.id)).get().await?;
    let mut adopted = 0;
    for checkout in &checkouts {
        let is_ours = !checkout.main && name_in(&repo.path, &checkout.path).is_some();
        let is_listed = rows.iter().any(|row| same_path(&row.path, &checkout.path));
        if is_ours && !is_listed {
            adopt(repo, checkout).await?;
            adopted += 1;
        }
    }

    let rows = Project::query()
        .filter(Project::parent_id.eq(repo.id))
        .order_by(Project::position)
        .order_by(Project::id)
        .get()
        .await?;
    let worktrees = rows
        .iter()
        .map(|row| {
            let checkout = checkouts.iter().find(|checkout| same_path(&checkout.path, &row.path));
            WorktreeState {
                project_id: row.id,
                branch: checkout.and_then(|checkout| checkout.branch.clone()),
                missing: checkout.is_none_or(|checkout| checkout.prunable),
                is_mixed: false,
            }
        })
        .collect();
    let branch = checkouts
        .iter()
        .find(|checkout| checkout.main)
        .and_then(|checkout| checkout.branch.clone());

    Ok(Scan {
        branch,
        worktrees,
        adopted,
    })
}

async fn adopt(repo: &Project, checkout: &Checkout) -> laravel::Result<Project> {
    let environment = Environment::find_or_fail(repo.environment_id).await?;
    let name = name_in(&repo.path, &checkout.path).unwrap_or_default();
    let last_position: Option<i64> = Project::query()
        .filter(Project::parent_id.eq(repo.id))
        .max(Project::position)
        .await?;

    create!(Project {
        environment: &environment,
        name,
        path: checkout.path.clone(),
        position: last_position.map_or(0, |position| position + 1),
        color: repo.color.clone(),
        parent_id: Some(repo.id),
        branch: checkout.branch.clone(),
    })
    .await
}

/// A Folder Copy is on the branch its nested repos are on, mixed when they differ, and missing
/// when its folder is gone. One that can't be read is left out.
async fn copy_states(environment: &Environment, repo: &Project) -> laravel::Result<Vec<WorktreeState>> {
    let copies = Project::query()
        .filter(Project::parent_id.eq(repo.id) & Project::copy.eq(true))
        .get()
        .await?;
    let mut states = Vec::new();
    for copy in copies {
        let Ok(branches) = folder_copies::branches(environment, &copy.path).await else {
            continue;
        };
        let branch = branches.as_ref().and_then(|branches| branches.first().cloned());
        states.push(WorktreeState {
            project_id: copy.id,
            is_mixed: branches
                .as_ref()
                .is_some_and(|branches| branches.iter().any(|other| Some(other) != branch.as_ref())),
            missing: branches.is_none(),
            branch,
        });
    }
    Ok(states)
}

/// An ignored file New worktree offers to copy into the new checkout.
#[derive(Debug, Serialize, PartialEq)]
pub struct IgnoredFile {
    pub path: String,
    pub size: u64,
}

/// What is offered as ignored files worth copying, as main offers them: env files, local databases
/// and data files, never what a build or an install makes again.
const WANTED: [&str; 12] = [
    "**/.env*",
    "**/*.db",
    "**/*.sqlite",
    "**/*.sqlite3",
    ".dev/*.conf.json",
    "**/*.csv",
    "**/*.tsv",
    "**/*.parquet",
    "**/*.jsonl",
    "**/*.ndjson",
    "**/*.xlsx",
    "**/data/**",
];

/// Folders a build or an install makes again: never copied, never offered.
pub const REBUILDABLE: [&str; 12] = [
    "node_modules",
    "target",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    ".turbo",
    ".gradle",
    "dist",
    "build",
    "out",
    ".cache",
];

/// The most ignored files offered, so a huge data folder doesn't flood the dialog.
const MOST_OFFERED: usize = 500;

/// The ignored files in the repo worth copying, with their sizes, by path.
pub async fn ignored(environment: &Environment, folder: &str) -> Result<Vec<IgnoredFile>, String> {
    let mut command = vec![
        "sh".to_owned(),
        "-c".to_owned(),
        IGNORED.to_owned(),
        "sh".to_owned(),
        folder.to_owned(),
    ];
    command.extend(WANTED.iter().map(|pattern| format!(":(glob){pattern}")));
    command.extend(
        REBUILDABLE
            .iter()
            .map(|folder| format!(":(exclude,glob)**/{folder}/**")),
    );
    let command: Vec<&str> = command.iter().map(String::as_str).collect();
    let output = git::run(environment, &command, None, 30, false).await?;

    let mut files: Vec<IgnoredFile> = output
        .lines()
        .filter_map(|line| {
            let (size, path) = line.split_once('\t')?;
            Some(IgnoredFile {
                path: path.to_owned(),
                size: size.trim().parse().ok()?,
            })
        })
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files.truncate(MOST_OFFERED);
    Ok(files)
}

const IGNORED: &str = r#"cd "$1" || exit 1
shift
printf '\000tri-code-git\000'
git ls-files -z --others --ignored --exclude-standard -- "$@" | xargs -0 sh -c 'for f; do [ -f "$f" ] && printf "%s\t%s\n" "$(wc -c < "$f" | tr -d " ")" "$f"; done' sh"#;

/// The repo's local branches, for checking out one that exists.
pub async fn branches(environment: &Environment, folder: &str) -> Result<Vec<String>, String> {
    let output = git::read(
        environment,
        folder,
        &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
        false,
    )
    .await?;
    Ok(output.lines().map(str::to_owned).collect())
}

/// Whether git takes `branch` as a branch name.
pub async fn is_branch_name(environment: &Environment, folder: &str, branch: &str) -> bool {
    git::read(environment, folder, &["check-ref-format", "--branch", branch], false)
        .await
        .is_ok()
}

/// Checks `branch` out into `folder`: a new branch from HEAD, or one the repo has.
pub async fn add(
    environment: &Environment,
    repo: &str,
    folder: &str,
    branch: &str,
    is_new: bool,
) -> Result<(), String> {
    let arguments = if is_new {
        vec!["worktree", "add", "-q", "-b", branch, folder]
    } else {
        vec!["worktree", "add", "-q", folder, branch]
    };
    git::git(environment, repo, &arguments, None, 120).await
}

/// Copies `files`, paths inside `from`, to the same places in `to`. A path that would leave the
/// folder is refused before anything is copied.
pub async fn copy_files(environment: &Environment, from: &str, to: &str, files: &[String]) -> Result<(), String> {
    if let Some(file) = files.iter().find(|file| leaves(file)) {
        return Err(format!("{file} is not inside the repo."));
    }
    if files.is_empty() {
        return Ok(());
    }
    let mut command = vec!["sh", "-c", COPY, "sh", from, to];
    command.extend(files.iter().map(String::as_str));
    git::run(environment, &command, None, 120, false).await.map(|_| ())
}

const COPY: &str = r#"from=$1; to=$2; shift 2
printf '\000tri-code-git\000'
for f; do
  if [ -f "$from/$f" ]; then mkdir -p "$(dirname -- "$to/$f")" && cp -p -- "$from/$f" "$to/$f" || exit 1; fi
done"#;

/// Whether a path to copy would leave the repo's folder.
pub fn leaves(path: &str) -> bool {
    path.is_empty() || path.starts_with('/') || path.split('/').any(|part| part == "..")
}

/// The setup script as one command line: `{repo}`, `{worktree}` and `{branch}` filled in (quoted
/// for the shell), blank lines dropped, stopping at the first line that fails and leaving a shell in
/// the new checkout then. None when there is nothing to run.
pub fn setup_line(script: &str, repo: &str, worktree: &str, branch: &str) -> Option<String> {
    let lines: Vec<String> = script
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            line.replace("{repo}", &quote(repo))
                .replace("{worktree}", &quote(worktree))
                .replace("{branch}", &quote(branch))
        })
        .map(|line| format!("{{ {line}; }}"))
        .collect();
    if lines.is_empty() {
        return None;
    }
    Some(format!(
        r#"{} || {{ printf '\n%s\n' '[setup stopped: this shell is in the new worktree; exit closes it]'; exec "${{SHELL:-/bin/sh}}" -l; }}"#,
        lines.join(" && ")
    ))
}

/// What `git status` says is uncommitted in a checkout, by path: what finishing it would lose.
pub async fn uncommitted(environment: &Environment, folder: &str) -> Result<Vec<String>, String> {
    let output = git::read(
        environment,
        folder,
        &["status", "--porcelain", "--untracked-files=all"],
        false,
    )
    .await?;
    Ok(output
        .lines()
        .filter_map(|line| line.get(3..))
        .map(|path| path.rsplit(" -> ").next().unwrap_or(path).to_owned())
        .collect())
}

/// Removes the checkout at `folder` from `repo`, uncommitted changes and all; a folder already gone
/// is pruned from git's list instead.
pub async fn remove(environment: &Environment, repo: &str, folder: &str, is_missing: bool) -> Result<(), String> {
    if is_missing {
        return git::git(environment, repo, &["worktree", "prune"], None, 60).await;
    }
    git::git(environment, repo, &["worktree", "remove", "--force", folder], None, 120).await
}

/// Deletes `branch` when it is merged; git refuses an unmerged one, and then it is kept.
pub async fn delete_if_merged(environment: &Environment, repo: &str, branch: &str) -> bool {
    git::git(environment, repo, &["branch", "-d", branch], None, 60)
        .await
        .is_ok()
}

/// The folder a new Worktree of `repo` goes to: `<repo>.worktrees/<branch less the prefix>`, any `/`
/// left in the name made `-`.
pub fn folder_for(repo: &str, branch: &str, prefix: Option<&str>) -> String {
    let name = unprefixed(branch, prefix).replace(['/', '\\'], "-");
    format!("{}.worktrees/{name}", repo.trim_end_matches('/'))
}

/// `branch` less the repo's branch prefix, as its folder and label show it.
pub fn unprefixed<'a>(branch: &'a str, prefix: Option<&str>) -> &'a str {
    match prefix.map(str::trim).filter(|prefix| !prefix.is_empty()) {
        Some(prefix) if branch.len() > prefix.len() => branch.strip_prefix(prefix).unwrap_or(branch),
        _ => branch,
    }
}

/// The `<name>` of `path` when it is a folder right inside `<repo>.worktrees/`.
fn name_in(repo: &str, path: &str) -> Option<String> {
    let base = format!("{}.worktrees/", repo.trim_end_matches('/'));
    let name = path.trim_end_matches('/').strip_prefix(&base)?;
    (!name.is_empty() && !name.contains('/')).then(|| name.to_owned())
}

fn same_path(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

/// Parses `git worktree list --porcelain`: blank-line separated records, the main one first.
pub fn parse(output: &str) -> Vec<Checkout> {
    output
        .split("\n\n")
        .filter_map(|record| {
            let mut lines = record.lines();
            let path = lines.next()?.strip_prefix("worktree ")?.to_owned();
            let mut checkout = Checkout {
                path,
                branch: None,
                main: false,
                prunable: false,
            };
            for line in lines {
                if let Some(branch) = line.strip_prefix("branch ") {
                    checkout.branch = Some(branch.strip_prefix("refs/heads/").unwrap_or(branch).to_owned());
                } else if line.starts_with("prunable") {
                    checkout.prunable = true;
                }
            }
            Some(checkout)
        })
        .enumerate()
        .map(|(index, checkout)| Checkout {
            main: index == 0,
            ..checkout
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_marks_the_main_one_detached_heads_and_gone_folders() {
        let checkouts = parse(
            "worktree /r\nHEAD aaa\nbranch refs/heads/main\n\nworktree /r.worktrees/feat-x\nHEAD bbb\nbranch refs/heads/feat/x\n\nworktree /tmp/d\nHEAD ccc\ndetached\n\nworktree /r.worktrees/gone\nHEAD ddd\nbranch refs/heads/gone\nprunable gitdir file points to non-existent location\n\n",
        );

        let summary: Vec<_> = checkouts
            .iter()
            .map(|checkout| {
                (
                    checkout.path.as_str(),
                    checkout.branch.as_deref(),
                    checkout.main,
                    checkout.prunable,
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                ("/r", Some("main"), true, false),
                ("/r.worktrees/feat-x", Some("feat/x"), false, false),
                ("/tmp/d", None, false, false),
                ("/r.worktrees/gone", Some("gone"), false, true),
            ]
        );
    }

    #[test]
    fn a_worktrees_folder_leaves_out_the_prefix() {
        assert_eq!(
            folder_for("/code/app/", "waldo/fix-sync", Some("waldo/")),
            "/code/app.worktrees/fix-sync"
        );
        assert_eq!(folder_for("/code/app", "feat/x", None), "/code/app.worktrees/feat-x");
        assert_eq!(unprefixed("waldo/", Some("waldo/")), "waldo/");
    }

    #[test]
    fn the_setup_script_stops_at_the_first_failure_and_quotes_what_it_fills_in() {
        let line = setup_line(
            "cp {repo}/.env {worktree}/\n\n  bun install  \n",
            "/code/my app",
            "/w",
            "b",
        )
        .unwrap();
        assert!(line.starts_with("{ cp '/code/my app'/.env /w/; } && { bun install; } || {"));
        assert!(line.ends_with(r#"exec "${SHELL:-/bin/sh}" -l; }"#));
        assert_eq!(setup_line(" \n ", "/r", "/w", "b"), None);
    }

    #[test]
    fn a_file_to_copy_never_leaves_the_repo() {
        assert!(leaves("../secrets"));
        assert!(leaves("/etc/passwd"));
        assert!(leaves("a/../../b"));
        assert!(!leaves(".env.local"));
    }

    #[test]
    fn only_folders_right_inside_the_worktrees_folder_are_ours() {
        assert_eq!(name_in("/code/app", "/code/app.worktrees/fix").as_deref(), Some("fix"));
        assert_eq!(name_in("/code/app", "/code/app.worktrees/a/b"), None);
        assert_eq!(name_in("/code/app", "/elsewhere/fix"), None);
    }
}
