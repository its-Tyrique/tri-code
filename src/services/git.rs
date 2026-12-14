//! Reads a folder's git state by running git in it, on the folder's Environment.

use std::time::Duration;

use serde::Serialize;

use crate::models::Environment;
use crate::services::execution::{self, Unreachable};

/// A folder's branch, its upstream, and its changed files, as `git status` reports them.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GitStatus {
    /// The current branch; `HEAD (detached)` when there is none.
    pub branch: String,
    /// The branch it tracks, such as `origin/main`; none for a branch that was never pushed.
    pub upstream: Option<String>,
    /// Commits on the branch that its upstream doesn't have, and the other way round.
    pub ahead: u32,
    pub behind: u32,
    pub changes: Vec<Change>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// The two letters git prints: the index, then the working tree. `??` for an untracked file.
    pub code: String,
    pub path: String,
    /// Where a renamed or copied file came from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The file has changes in the index, to be committed.
    pub staged: bool,
    /// The file has changes in the working tree that aren't staged, or is untracked.
    pub unstaged: bool,
}

impl Change {
    fn new(code: &str, path: &str, from: Option<&str>) -> Self {
        let mut letters = code.chars();
        let (index, tree) = (letters.next().unwrap_or(' '), letters.next().unwrap_or(' '));
        Change {
            code: code.to_owned(),
            path: path.to_owned(),
            from: from.map(str::to_owned),
            staged: !matches!(index, ' ' | '?' | '!'),
            unstaged: tree != ' ',
        }
    }
}

/// Parses `git status --porcelain=v1 -b -z`: NUL-separated entries, the branch first, then a change
/// each, a rename or copy followed by the path it came from. Paths come as they are, never quoted.
pub fn parse(output: &str) -> GitStatus {
    let mut status = GitStatus {
        branch: String::from(DETACHED),
        upstream: None,
        ahead: 0,
        behind: 0,
        changes: Vec::new(),
    };
    let mut entries = output.split('\0').filter(|entry| !entry.is_empty());

    while let Some(entry) = entries.next() {
        if let Some(head) = entry.strip_prefix("## ") {
            read_head(head, &mut status);
        } else if let (Some(code), Some(path)) = (entry.get(..2), entry.get(3..)) {
            let from = if code.starts_with(['R', 'C']) {
                entries.next()
            } else {
                None
            };
            status.changes.push(Change::new(code, path, from));
        }
    }

    status
}

const DETACHED: &str = "HEAD (detached)";

/// `main...origin/main [ahead 1, behind 2]`, `No commits yet on main`, or `HEAD (no branch)`.
fn read_head(head: &str, status: &mut GitStatus) {
    let (names, counts) = match head.split_once(" [") {
        Some((names, counts)) => (names, counts.trim_end_matches(']')),
        None => (head, ""),
    };
    let names = names.strip_prefix("No commits yet on ").unwrap_or(names);
    if names.starts_with("HEAD (no branch)") {
        status.branch = DETACHED.to_owned();
        return;
    }

    let (branch, upstream) = match names.split_once("...") {
        Some((branch, upstream)) => (branch, Some(upstream)),
        None => (names, None),
    };
    status.branch = branch.to_owned();
    status.upstream = upstream.map(str::to_owned);
    for count in counts.split(", ") {
        if let Some(n) = count.strip_prefix("ahead ") {
            status.ahead = n.parse().unwrap_or(0);
        } else if let Some(n) = count.strip_prefix("behind ") {
            status.behind = n.parse().unwrap_or(0);
        }
    }
}

/// The status of `folder` on `environment`. An error is git's own message, such as the folder not
/// being a repository, or why the Environment couldn't run it.
///
/// git runs under `sh -c`, which prints a marker first: over ssh the remote login shell's rc files
/// may print before git does, and anything before the marker is theirs, not a changed file.
pub async fn status(environment: &Environment, folder: &str) -> Result<GitStatus, String> {
    let result = execution::run(
        environment,
        &["sh", "-c", SCRIPT, "sh", folder],
        Duration::from_secs(10),
    )
    .await
    .map_err(|Unreachable(message)| message)?;

    if !result.successful() {
        return Err(execution::failure_message(&result, "git"));
    }
    let output = result.output();
    let answer = output.find(MARKER).map_or("", |start| &output[start + MARKER.len()..]);
    Ok(parse(answer))
}

const SCRIPT: &str = r#"printf '\000tri-code-git\000' && exec git -C "$1" status --porcelain=v1 -b -z"#;
const MARKER: &str = "\0tri-code-git\0";

/// Stages `paths`, or every change when there are none: new, changed and deleted files alike.
pub async fn stage(environment: &Environment, folder: &str, paths: &[String]) -> Result<(), String> {
    git(environment, folder, &with_paths(&["add", "-A"], paths), None, 20).await
}

/// Takes `paths` out of the index again, or everything staged when there are none; the working
/// tree keeps the changes.
pub async fn unstage(environment: &Environment, folder: &str, paths: &[String]) -> Result<(), String> {
    git(environment, folder, &with_paths(&["reset", "-q"], paths), None, 20).await
}

/// Commits what is staged with `message`, which goes to git on stdin. Hooks run, so it has a minute.
pub async fn commit(environment: &Environment, folder: &str, message: &str) -> Result<(), String> {
    git(environment, folder, &["commit", "-q", "-F", "-"], Some(message), 60).await
}

/// The arguments, then `--` and the paths, so no path is read as an option.
fn with_paths<'a>(arguments: &[&'a str], paths: &'a [String]) -> Vec<&'a str> {
    let mut all = arguments.to_vec();
    if !paths.is_empty() {
        all.push("--");
        all.extend(paths.iter().map(String::as_str));
    }
    all
}

/// Runs `git -C <folder> <arguments>`; an error is git's own message, or why it couldn't run.
async fn git(
    environment: &Environment,
    folder: &str,
    arguments: &[&str],
    input: Option<&str>,
    seconds: u64,
) -> Result<(), String> {
    let mut command = vec!["git", "-C", folder];
    command.extend_from_slice(arguments);

    let result = execution::run_with_input(environment, &command, input, Duration::from_secs(seconds))
        .await
        .map_err(|Unreachable(message)| message)?;
    if !result.successful() {
        return Err(execution::failure_message(&result, "git"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_branch_and_its_upstream_are_read_from_the_first_entry() {
        let status = parse("## main...origin/main [ahead 1, behind 2]\0");

        assert_eq!(status.branch, "main");
        assert_eq!(status.upstream.as_deref(), Some("origin/main"));
        assert_eq!((status.ahead, status.behind), (1, 2));
        assert!(status.changes.is_empty());
    }

    #[test]
    fn a_branch_never_pushed_has_no_upstream() {
        let status = parse("## feature\0");

        assert_eq!(status.branch, "feature");
        assert_eq!(status.upstream, None);
        assert_eq!((status.ahead, status.behind), (0, 0));
    }

    #[test]
    fn a_gone_upstream_counts_nothing() {
        let status = parse("## main...origin/main [gone]\0");

        assert_eq!(status.upstream.as_deref(), Some("origin/main"));
        assert_eq!((status.ahead, status.behind), (0, 0));
    }

    #[test]
    fn a_repository_with_no_commits_names_its_branch() {
        assert_eq!(parse("## No commits yet on main\0").branch, "main");
    }

    #[test]
    fn a_detached_head_is_named_as_such() {
        assert_eq!(parse("## HEAD (no branch)\0").branch, "HEAD (detached)");
    }

    #[test]
    fn each_change_says_whether_it_is_staged_unstaged_or_both() {
        let status = parse("## main\0 M src/lib.rs\0A  new.rs\0MM both.rs\0?? notes.md\0");
        let sides: Vec<_> = status
            .changes
            .iter()
            .map(|change| (change.path.as_str(), change.staged, change.unstaged))
            .collect();

        assert_eq!(
            sides,
            [
                ("src/lib.rs", false, true),
                ("new.rs", true, false),
                ("both.rs", true, true),
                ("notes.md", false, true),
            ]
        );
    }

    #[test]
    fn a_rename_keeps_the_path_it_came_from() {
        let status = parse("## main\0R  new name.rs\0old.rs\0 M after.rs\0");

        assert_eq!(
            status.changes[0],
            Change {
                code: "R ".into(),
                path: "new name.rs".into(),
                from: Some("old.rs".into()),
                staged: true,
                unstaged: false,
            }
        );
        assert_eq!(status.changes[1].path, "after.rs");
    }

    #[test]
    fn paths_go_after_a_double_dash() {
        let paths = vec!["-n".to_owned(), "a.rs".to_owned()];

        assert_eq!(with_paths(&["add", "-A"], &paths), ["add", "-A", "--", "-n", "a.rs"]);
        assert_eq!(with_paths(&["add", "-A"], &[]), ["add", "-A"]);
    }
}
