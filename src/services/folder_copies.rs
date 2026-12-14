//! Folder Copy (ADR 0003): the Worktree of a folder that isn't a repo. The folder is copied to
//! `<folder>.worktrees/<name>` without what a build or install makes again, the repos nested in it
//! are added back as git worktrees on the branch, and a snapshot of every other file's hash goes
//! beside the copy so Finish can tell what changed where. Every step is one `sh` script run through
//! Execution, so a folder on an ssh Environment is copied there, the same way.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::models::Environment;
use crate::services::execution::quote;
use crate::services::{git, worktrees};

/// Folders a build or an install makes again: never copied. You install again in the copy.
pub const SKIPPED: [&str; 8] = [
    "node_modules",
    "target",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    ".turbo",
    ".gradle",
];

/// How deep in the folder a nested repo is looked for.
const REPO_DEPTH: usize = 4;

/// Relative path → `cksum`'s CRC and size, for every file a copy carries.
type Manifest = BTreeMap<String, String>;

/// What finishing a copy would carry back to its folder.
#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Changes {
    /// Changed or added in the copy only: copied back.
    pub changed: Vec<String>,
    /// Deleted in the copy only: deleted in the folder.
    pub deleted: Vec<String>,
    /// Changed in both since the copy was made, differently: the user picks which wins.
    pub conflicts: Vec<String>,
}

/// Copies `folder` to `copy`, snapshots it, and adds each nested repo back as a worktree on `branch`
/// (checked out when the repo has it, else new from what the repo has checked out).
pub async fn make(environment: &Environment, folder: &str, copy: &str, branch: &str) -> Result<(), String> {
    let repos = repos_in(environment, folder).await?;
    let excludes: Vec<String> = SKIPPED
        .iter()
        .map(|name| format!("--exclude={}", quote(name)))
        .chain(
            repos
                .iter()
                .map(|repo| format!("--exclude={}", quote(&format!("./{repo}")))),
        )
        .collect();
    let script = format!(
        r#"[ -e "$2" ] && {{ echo "$2 already exists" >&2; exit 1; }}; mkdir -p "$2" && cd "$1" && tar cf - {} . | (cd "$2" && tar xf -)"#,
        excludes.join(" ")
    );
    sh(environment, &script, &[folder, copy], None, 600).await?;

    let snapshot = manifest(environment, copy, &repos).await?;
    let json = serde_json::to_string(&snapshot).map_err(|error| error.to_string())?;
    sh(environment, r#"cat > "$1""#, &[&snapshot_path(copy)], Some(&json), 30).await?;

    for repo in &repos {
        let (from, to) = (format!("{folder}/{repo}"), format!("{copy}/{repo}"));
        let reference = format!("refs/heads/{branch}");
        let has_branch = git::read(
            environment,
            &from,
            &["rev-parse", "--verify", "--quiet", &reference],
            false,
        )
        .await
        .is_ok();
        let arguments = if has_branch {
            vec!["worktree", "add", "-q", &to, branch]
        } else {
            vec!["worktree", "add", "-q", "-b", branch, &to]
        };
        git::git(environment, &from, &arguments, None, 120).await?;
    }
    Ok(())
}

/// The repos nested in `folder`, outermost only, by path inside it.
pub async fn repos_in(environment: &Environment, folder: &str) -> Result<Vec<String>, String> {
    let script = format!(
        r#"cd "$1" || exit 1; find . -mindepth 2 -maxdepth {} \( {} \) -prune -o -name .git -print"#,
        REPO_DEPTH + 1,
        names(&SKIPPED)
    );
    let output = sh(environment, &script, &[folder], None, 60).await?;
    let found = output
        .lines()
        .filter_map(|line| line.strip_prefix("./")?.strip_suffix("/.git"))
        .map(str::to_owned)
        .collect();
    Ok(outermost(found))
}

/// The branch each repo nested in the copy is on; None when the copy's folder is gone.
pub async fn branches(environment: &Environment, copy: &str) -> Result<Option<Vec<String>>, String> {
    let script = format!(
        r#"[ -d "$1" ] || exit 0; echo here; cd "$1" && find . -mindepth 2 -maxdepth {} \( {} \) -prune -o -name .git -print | while IFS= read -r g; do git -C "${{g%/.git}}" branch --show-current 2>/dev/null || echo; done"#,
        REPO_DEPTH + 1,
        names(&SKIPPED)
    );
    let output = sh(environment, &script, &[copy], None, 60).await?;
    let mut lines = output.lines();
    if lines.next() != Some("here") {
        return Ok(None);
    }
    Ok(Some(lines.map(str::to_owned).collect()))
}

/// What finishing `copy` of `folder` would carry back, and what changed on both sides.
pub async fn changes(environment: &Environment, folder: &str, copy: &str) -> Result<Changes, String> {
    let repos = repos_in(environment, folder).await?;
    let json = sh(environment, r#"cat "$1""#, &[&snapshot_path(copy)], None, 30).await?;
    let then: Manifest = serde_json::from_str(&json).map_err(|error| format!("{}: {error}", snapshot_path(copy)))?;

    Ok(compare(
        &then,
        &manifest(environment, copy, &repos).await?,
        &manifest(environment, folder, &repos).await?,
    ))
}

/// The uncommitted changes in the copy's nested worktrees, by path inside the copy.
pub async fn uncommitted(environment: &Environment, folder: &str, copy: &str) -> Result<Vec<String>, String> {
    let mut paths = Vec::new();
    for repo in repos_in(environment, folder).await? {
        let changed = worktrees::uncommitted(environment, &format!("{copy}/{repo}"))
            .await
            .unwrap_or_default();
        paths.extend(changed.into_iter().map(|path| format!("{repo}/{path}")));
    }
    Ok(paths)
}

/// Removes the nested worktrees and deletes `branch` in each repo where it is merged. True when it
/// was deleted in every one, of at least one.
pub async fn remove_worktrees(
    environment: &Environment,
    folder: &str,
    copy: &str,
    branch: &str,
) -> Result<bool, String> {
    let repos = repos_in(environment, folder).await?;
    let mut is_deleted_everywhere = !repos.is_empty();
    for repo in repos {
        let (from, to) = (format!("{folder}/{repo}"), format!("{copy}/{repo}"));
        worktrees::remove(environment, &from, &to, !exists(environment, &to).await).await?;
        is_deleted_everywhere &= worktrees::delete_if_merged(environment, &from, branch).await;
    }
    Ok(is_deleted_everywhere)
}

/// Copies `files` from the copy back into the folder (one the copy no longer has is deleted there),
/// deletes `deleted` from the folder, then deletes the copy and its snapshot. The nested worktrees
/// must be removed first.
pub async fn finish(
    environment: &Environment,
    folder: &str,
    copy: &str,
    files: &[String],
    deleted: &[String],
) -> Result<(), String> {
    if !copy.contains(".worktrees/") {
        return Err(format!("{copy} is not in a .worktrees folder, so it is not deleted."));
    }
    if let Some(path) = files.iter().chain(deleted).find(|path| worktrees::leaves(path)) {
        return Err(format!("{path} is not inside the folder."));
    }
    let snapshot = snapshot_path(copy);
    let mut arguments = vec![folder, copy, snapshot.as_str()];
    arguments.extend(files.iter().map(String::as_str));
    arguments.push(DELETED);
    arguments.extend(deleted.iter().map(String::as_str));
    sh(environment, FINISH, &arguments, None, 600).await.map(|_| ())
}

/// Whether the folder is there.
pub async fn exists(environment: &Environment, folder: &str) -> bool {
    sh(environment, r#"[ -d "$1" ]"#, &[folder], None, 30).await.is_ok()
}

/// Between the files to copy back and the files to delete in `FINISH`'s arguments.
const DELETED: &str = "--then-delete--";

// `${s:?}` stops the script rather than let an empty folder turn a path into one at the root...
const FINISH: &str = r#"s=$1; d=$2; side=$3; shift 3; mode=copy
for f; do
  if [ "$f" = "--then-delete--" ]; then mode=delete; continue; fi
  if [ $mode = copy ] && [ -e "${d:?}/${f:?}" ]; then mkdir -p "$(dirname -- "${s:?}/$f")" && cp -p -- "${d:?}/$f" "${s:?}/$f" || exit 1
  else rm -f -- "${s:?}/${f:?}"; fi
done
rm -rf -- "${d:?}" "${side:?}""#;

/// Every file under `folder` with its `cksum`, leaving out what isn't copied and the nested repos.
async fn manifest(environment: &Environment, folder: &str, repos: &[String]) -> Result<Manifest, String> {
    let prune: Vec<String> = std::iter::once(names(&SKIPPED))
        .chain(
            repos
                .iter()
                .map(|repo| format!("-path {}", quote(&format!("./{repo}")))),
        )
        .collect();
    let script = format!(
        r#"cd "$1" || exit 1; find . \( {} \) -prune -o -type f -exec cksum {{}} +"#,
        prune.join(" -o ")
    );
    let output = sh(environment, &script, &[folder], None, 300).await?;
    Ok(output
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, ' ');
            let (crc, size, name) = (parts.next()?, parts.next()?, parts.next()?);
            Some((
                name.strip_prefix("./").unwrap_or(name).to_owned(),
                format!("{crc} {size}"),
            ))
        })
        .collect())
}

/// A file changed in the copy goes back unless the folder changed it too; then it's a conflict.
fn compare(then: &Manifest, copy: &Manifest, folder: &Manifest) -> Changes {
    let mut changes = Changes::default();
    let paths: BTreeSet<&String> = then.keys().chain(copy.keys()).collect();
    for path in paths {
        let (was, now, theirs) = (then.get(path), copy.get(path), folder.get(path));
        if now == was || now == theirs {
            continue;
        }
        if theirs != was {
            changes.conflicts.push(path.clone());
        } else if now.is_none() {
            changes.deleted.push(path.clone());
        } else {
            changes.changed.push(path.clone());
        }
    }
    changes
}

/// Leaves out repos inside other repos (submodules, vendored checkouts): the outer worktree has them.
fn outermost(mut found: Vec<String>) -> Vec<String> {
    found.sort();
    let mut repos: Vec<String> = Vec::new();
    for repo in found {
        if !repo.is_empty() && !repos.iter().any(|outer| repo.starts_with(&format!("{outer}/"))) {
            repos.push(repo);
        }
    }
    repos
}

/// `<folder>.worktrees/.<name>.copy.json`, beside the copy.
fn snapshot_path(copy: &str) -> String {
    let copy = copy.trim_end_matches('/');
    let (parent, name) = copy.rsplit_once('/').unwrap_or(("", copy));
    format!("{parent}/.{name}.copy.json")
}

fn names(names: &[&str]) -> String {
    names
        .iter()
        .map(|name| format!("-name {}", quote(name)))
        .collect::<Vec<_>>()
        .join(" -o ")
}

async fn sh(
    environment: &Environment,
    script: &str,
    arguments: &[&str],
    input: Option<&str>,
    seconds: u64,
) -> Result<String, String> {
    let script = format!("printf '\\000tri-code-git\\000'; {script}");
    let mut command = vec!["sh", "-c", script.as_str(), "sh"];
    command.extend_from_slice(arguments);
    git::run(environment, &command, input, seconds, false).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(entries: &[(&str, &str)]) -> Manifest {
        entries
            .iter()
            .map(|(path, hash)| ((*path).to_owned(), (*hash).to_owned()))
            .collect()
    }

    #[test]
    fn a_change_on_one_side_goes_back_and_one_on_both_sides_is_a_conflict() {
        let then = manifest(&[("a", "1"), ("b", "1"), ("c", "1"), ("d", "1")]);
        let copy = manifest(&[("a", "2"), ("c", "2"), ("d", "1"), ("new", "1")]);
        let folder = manifest(&[("a", "1"), ("b", "1"), ("c", "3"), ("d", "9")]);

        let changes = compare(&then, &copy, &folder);

        assert_eq!(changes.changed, ["a", "new"]);
        assert_eq!(changes.deleted, ["b"]);
        assert_eq!(changes.conflicts, ["c"]);
    }

    #[test]
    fn only_the_outermost_repos_count_and_the_snapshot_sits_beside_the_copy() {
        assert_eq!(
            outermost(vec!["api/vendor/x".into(), "web".into(), "api".into()]),
            ["api", "web"]
        );
        assert_eq!(
            snapshot_path("/code/app.worktrees/fix"),
            "/code/app.worktrees/.fix.copy.json"
        );
    }
}
