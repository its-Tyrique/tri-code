//! Worktrees: more checkouts of a repo, each on its own branch in `<repo>.worktrees/<name>`, so
//! several agents can work on different branches at once. A Worktree is a Project under its repo's.
//! git is the source of truth for which checkouts exist; the rows follow it.

use laravel::model::create;
use serde::Serialize;

use crate::models::{Environment, Project};
use crate::services::git;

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
        // Not a repo, or the Environment is unreachable: the rows stay as they were.
        return Ok(Scan {
            branch: None,
            worktrees: Vec::new(),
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
    fn only_folders_right_inside_the_worktrees_folder_are_ours() {
        assert_eq!(name_in("/code/app", "/code/app.worktrees/fix").as_deref(), Some("fix"));
        assert_eq!(name_in("/code/app", "/code/app.worktrees/a/b"), None);
        assert_eq!(name_in("/code/app", "/elsewhere/fix"), None);
    }
}
