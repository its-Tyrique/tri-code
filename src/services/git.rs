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
    /// A rebase or merge a pull stopped on a conflict, waiting for Continue or Abort.
    pub operation: Option<Operation>,
}

#[derive(Debug, Serialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum Operation {
    Rebase,
    Merge,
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
    /// A pull stopped on a conflict in this file: it is neither staged nor unstaged until resolved.
    pub conflicted: bool,
}

impl Change {
    fn new(code: &str, path: &str, from: Option<&str>) -> Self {
        let mut letters = code.chars();
        let (index, tree) = (letters.next().unwrap_or(' '), letters.next().unwrap_or(' '));
        let conflicted = matches!(code, "DD" | "AU" | "UD" | "UA" | "DU" | "AA" | "UU");
        Change {
            code: code.to_owned(),
            path: path.to_owned(),
            from: from.map(str::to_owned),
            staged: !conflicted && !matches!(index, ' ' | '?' | '!'),
            unstaged: !conflicted && tree != ' ',
            conflicted,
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
        operation: None,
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
pub async fn status(environment: &Environment, folder: &str) -> Result<GitStatus, String> {
    let output = run(environment, &["sh", "-c", STATUS, "sh", folder], None, 10, false).await?;
    let (changes, operation) = output.split_once(OPERATION).unwrap_or((&output, ""));

    let mut status = parse(changes);
    status.operation = match operation {
        "rebase" => Some(Operation::Rebase),
        "merge" => Some(Operation::Merge),
        _ => None,
    };
    Ok(status)
}

/// The status, then whether a rebase or merge is stopped part way.
const STATUS: &str = r#"cd "$1" || exit 1
printf '\000tri-code-git\000'
git status --porcelain=v1 -b -z || exit
printf '\000tri-code-op\000'
if [ -d "$(git rev-parse --git-path rebase-merge)" ] || [ -d "$(git rev-parse --git-path rebase-apply)" ]; then
  printf rebase
elif git rev-parse -q --verify MERGE_HEAD >/dev/null; then
  printf merge
fi"#;
const OPERATION: &str = "\0tri-code-op\0";

/// Which side of a file a diff shows.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, serde::Deserialize, laravel::prelude::Enum)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// What is staged, against HEAD.
    Staged,
    /// The working tree against what is staged.
    Unstaged,
    /// A file git doesn't track yet: all of it is new.
    Untracked,
}

/// The diff of one file's `side`; `from` is where a staged rename came from.
pub async fn diff(
    environment: &Environment,
    folder: &str,
    path: &str,
    from: Option<&str>,
    side: Side,
) -> Result<FileDiff, String> {
    let mut arguments = vec!["diff", "--no-color", "--no-ext-diff"];
    match (side, from) {
        (Side::Untracked, _) => arguments.extend(["--no-index", "--", "/dev/null", path]),
        (Side::Staged, Some(from)) => arguments.extend(["--cached", "-M", "--", from, path]),
        (Side::Staged, None) => arguments.extend(["--cached", "--", path]),
        (Side::Unstaged, _) => arguments.extend(["--", path]),
    }
    // `--no-index` exits 1 when the files differ, which for a new file they always do...
    let output = read(environment, folder, &arguments, side == Side::Untracked).await?;
    Ok(parse_diff(&output, LINE_LIMIT))
}

/// The most diff lines sent to the page; past it the diff is cut off with a note.
pub const LINE_LIMIT: usize = 5_000;

/// One file's diff, parsed for drawing.
#[derive(Debug, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    /// git called it binary: there are no lines to show.
    pub binary: bool,
    pub hunks: Vec<Hunk>,
    pub added: usize,
    pub removed: usize,
    /// The diff's lines in all, when there were more than were sent.
    pub cut_off_at: Option<usize>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Hunk {
    /// The `@@ -a,b +c,d @@` line, with the function git names after it.
    pub header: String,
    pub lines: Vec<Line>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Line {
    pub kind: LineKind,
    /// The line's number before and after; a removed line has no new number, an added one no old.
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub text: String,
}

#[derive(Debug, Serialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum LineKind {
    Context,
    Added,
    Removed,
}

/// Parses `git diff` output into hunks, sending at most `limit` lines; the counts cover them all.
pub fn parse_diff(output: &str, limit: usize) -> FileDiff {
    let mut diff = FileDiff::default();
    let (mut old, mut new) = (0u32, 0u32);
    let mut total = 0usize;

    for raw in output.lines() {
        if let Some(header) = raw.strip_prefix("@@ ") {
            (old, new) = hunk_starts(header);
            total += 1;
            if total <= limit {
                diff.hunks.push(Hunk {
                    header: raw.to_owned(),
                    lines: Vec::new(),
                });
            }
            continue;
        }
        if diff.hunks.is_empty() && total == 0 {
            if raw.starts_with("Binary files ") || raw == "GIT binary patch" {
                diff.binary = true;
            }
            continue;
        }

        let (kind, text) = match raw.split_at_checked(1) {
            Some(("+", text)) => (LineKind::Added, text),
            Some(("-", text)) => (LineKind::Removed, text),
            Some((" ", text)) => (LineKind::Context, text),
            None => (LineKind::Context, ""),
            _ => continue,
        };
        let line = Line {
            kind,
            old: (kind != LineKind::Added).then_some(old),
            new: (kind != LineKind::Removed).then_some(new),
            text: text.to_owned(),
        };
        match kind {
            LineKind::Added => {
                diff.added += 1;
                new += 1;
            }
            LineKind::Removed => {
                diff.removed += 1;
                old += 1;
            }
            LineKind::Context => {
                old += 1;
                new += 1;
            }
        }
        total += 1;
        if total <= limit
            && let Some(hunk) = diff.hunks.last_mut()
        {
            hunk.lines.push(line);
        }
    }

    if total > limit {
        diff.cut_off_at = Some(total);
    }
    diff
}

/// The first old and new line numbers of `-a,b +c,d @@`.
fn hunk_starts(header: &str) -> (u32, u32) {
    let start = |mark: char| {
        header
            .split(' ')
            .find_map(|part| part.strip_prefix(mark))
            .and_then(|range| range.split(',').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(0)
    };
    (start('-'), start('+'))
}

/// Runs `git -C <folder> <arguments>` for at most 10s and gives what it printed; an exit of 1
/// counts as success when `one_is_ok`.
pub(crate) async fn read(
    environment: &Environment,
    folder: &str,
    arguments: &[&str],
    one_is_ok: bool,
) -> Result<String, String> {
    let mut command = vec!["sh", "-c", SCRIPT, "sh", folder];
    command.extend_from_slice(arguments);
    run(environment, &command, None, 10, one_is_ok).await
}

/// Runs `git -C <folder> <arguments>` for at most `seconds`, `input` on its stdin; an error is git's
/// own message, or why it couldn't run.
pub(crate) async fn git(
    environment: &Environment,
    folder: &str,
    arguments: &[&str],
    input: Option<&str>,
    seconds: u64,
) -> Result<(), String> {
    let mut command = vec!["sh", "-c", SCRIPT, "sh", folder];
    command.extend_from_slice(arguments);
    run(environment, &command, input, seconds, false).await.map(|_| ())
}

/// Runs a script that prints the marker first and gives what came after it. git runs under `sh -c`
/// because over ssh the remote login shell's rc files may print before git does, and anything
/// before the marker is theirs. git never asks for a password at a terminal: there is none to type in.
pub(crate) async fn run(
    environment: &Environment,
    command: &[&str],
    input: Option<&str>,
    seconds: u64,
    one_is_ok: bool,
) -> Result<String, String> {
    let result = execution::run_with_input(environment, command, input, Duration::from_secs(seconds))
        .await
        .map_err(|Unreachable(message)| message)?;
    if !result.successful() && !(one_is_ok && result.exit_code() == Some(1)) {
        return Err(execution::failure_message(&result, "git"));
    }
    let output = result.output();
    Ok(output
        .find(MARKER)
        .map_or("", |start| &output[start + MARKER.len()..])
        .to_owned())
}

const SCRIPT: &str =
    r#"dir=$1; shift; export GIT_TERMINAL_PROMPT=0; printf '\000tri-code-git\000' && exec git -C "$dir" "$@""#;
pub(crate) const MARKER: &str = "\0tri-code-git\0";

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

/// What Undo needs to put a discarded file back: its content as a blob in git's object store,
/// or none when there was no file to save (it was deleted, or was a folder).
#[derive(Debug, Serialize, PartialEq)]
pub struct Saved {
    pub path: String,
    pub blob: Option<String>,
}

/// Throws away `change`'s changes, saving the file's content first so Undo can put it back:
/// - an untracked file is deleted;
/// - a file new in the index, or a staged rename's new path, is removed (a rename's old path comes back);
/// - a staged file is restored from HEAD, in the index and the working tree;
/// - any other file is restored from the index.
pub async fn discard(environment: &Environment, folder: &str, change: &Change) -> Result<Saved, String> {
    let path = change.path.as_str();
    let blob = if path.ends_with('/') {
        None
    } else {
        read(environment, folder, &["hash-object", "-w", "--", path], false)
            .await
            .ok()
            .map(|blob| blob.trim().to_owned())
            .filter(|blob| !blob.is_empty())
    };
    let index = change.code.chars().next().unwrap_or(' ');

    match index {
        '?' => git(environment, folder, &["clean", "-f", "-d", "-q", "--", path], None, 20).await?,
        'A' => git(environment, folder, &["rm", "-f", "-q", "--", path], None, 20).await?,
        'R' => {
            git(environment, folder, &["rm", "-f", "-q", "--", path], None, 20).await?;
            if let Some(from) = &change.from {
                let restore = ["restore", "--source=HEAD", "--staged", "--worktree", "--", from];
                git(environment, folder, &restore, None, 20).await?;
            }
        }
        ' ' => git(environment, folder, &["restore", "--worktree", "--", path], None, 20).await?,
        _ => {
            let restore = ["restore", "--source=HEAD", "--staged", "--worktree", "--", path];
            git(environment, folder, &restore, None, 20).await?;
        }
    }

    Ok(Saved {
        path: path.to_owned(),
        blob,
    })
}

/// Undoes a discard: writes the saved blob back to its file, or deletes the file when there was none.
pub async fn restore_saved(environment: &Environment, folder: &str, saved: &Saved) -> Result<(), String> {
    let blob = saved.blob.as_deref().unwrap_or("");
    let command = ["sh", "-c", RESTORE, "sh", folder, &saved.path, blob];

    let result = execution::run(environment, &command, Duration::from_secs(20))
        .await
        .map_err(|Unreachable(message)| message)?;
    if !result.successful() {
        return Err(execution::failure_message(&result, "git"));
    }
    Ok(())
}

/// Bytes, not text, go back to the file: it may be binary.
const RESTORE: &str = r#"cd "$1" || exit 1
if [ -z "$3" ]; then exec rm -f -- "$2"; fi
mkdir -p -- "$(dirname -- "$2")" && git cat-file blob "$3" > "$2""#;

/// The last commit's subject; none on a branch with no commits.
pub async fn last_subject(environment: &Environment, folder: &str) -> Option<String> {
    let subject = read(environment, folder, &["log", "-1", "--format=%s"], false)
        .await
        .ok()?;
    Some(subject.trim().to_owned()).filter(|subject| !subject.is_empty())
}

/// A remote a branch can be pushed to.
#[derive(Debug, Serialize, PartialEq)]
pub struct Remote {
    pub name: String,
    /// Where it fetches from.
    pub url: String,
}

/// The remotes, for the Push drawer, and how many commits on HEAD no remote has yet.
#[derive(Debug, Serialize, PartialEq)]
pub struct Remotes {
    pub remotes: Vec<Remote>,
    pub unpushed: u32,
}

pub async fn remotes(environment: &Environment, folder: &str) -> Result<Remotes, String> {
    let listed = read(environment, folder, &["remote", "-v"], false).await?;
    // A branch with no commits yet has nothing to count...
    let unpushed = read(
        environment,
        folder,
        &["rev-list", "--count", "HEAD", "--not", "--remotes"],
        false,
    )
    .await
    .ok()
    .and_then(|count| count.trim().parse().ok())
    .unwrap_or(0);

    Ok(Remotes {
        remotes: parse_remotes(&listed),
        unpushed,
    })
}

/// Parses `git remote -v`: a fetch and a push line per remote; the fetch URL is the one kept.
pub fn parse_remotes(output: &str) -> Vec<Remote> {
    output
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once('\t')?;
            let url = rest.strip_suffix(" (fetch)")?;
            Some(Remote {
                name: name.to_owned(),
                url: url.to_owned(),
            })
        })
        .collect()
}

/// Pushes the branch to its upstream, or to `remote` under the same name, which becomes its upstream.
pub async fn push(environment: &Environment, folder: &str, remote: Option<&str>) -> Result<(), String> {
    match remote {
        Some(remote) => {
            git(
                environment,
                folder,
                &["push", "--quiet", "-u", remote, "HEAD"],
                None,
                120,
            )
            .await
        }
        None => git(environment, folder, &["push", "--quiet"], None, 120).await,
    }
}

/// How a pull brings the upstream's commits in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, serde::Deserialize, laravel::prelude::Enum)]
#[serde(rename_all = "snake_case")]
pub enum PullMode {
    Rebase,
    Merge,
    FastForwardOnly,
}

/// Pulls the upstream in. With `autostash`, uncommitted changes are set aside and put back after.
/// A conflict leaves the rebase or merge stopped, for Continue or Abort; git says so as an error.
pub async fn pull(environment: &Environment, folder: &str, mode: PullMode, autostash: bool) -> Result<(), String> {
    // core.editor=true: a merge commit takes its default message rather than waiting on an editor...
    let mut arguments = vec!["-c", "core.editor=true", "pull", "--quiet"];
    arguments.extend(match mode {
        PullMode::Rebase => &["--rebase"][..],
        PullMode::Merge => &["--no-rebase", "--no-edit"][..],
        PullMode::FastForwardOnly => &["--ff-only"][..],
    });
    if autostash {
        arguments.push("--autostash");
    }
    git(environment, folder, &arguments, None, 120).await
}

/// Fetches the upstream's remote, so the count of commits to pull is current.
pub async fn fetch(environment: &Environment, folder: &str) -> Result<(), String> {
    git(environment, folder, &["fetch", "--quiet"], None, 60).await
}

/// Continues the stopped rebase or merge once its conflicts are resolved and staged.
pub async fn continue_operation(environment: &Environment, folder: &str, operation: Operation) -> Result<(), String> {
    let command = match operation {
        Operation::Rebase => "rebase",
        Operation::Merge => "merge",
    };
    git(
        environment,
        folder,
        &["-c", "core.editor=true", command, "--continue"],
        None,
        60,
    )
    .await
}

/// Abandons the stopped rebase or merge, putting the branch back as it was before the pull.
pub async fn abort_operation(environment: &Environment, folder: &str, operation: Operation) -> Result<(), String> {
    let command = match operation {
        Operation::Rebase => "rebase",
        Operation::Merge => "merge",
    };
    git(environment, folder, &[command, "--abort"], None, 60).await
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
                conflicted: false,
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

    const DIFF: &str = "diff --git a/a.rs b/a.rs\nindex 1..2 100644\n--- a/a.rs\n+++ b/a.rs\n@@ -3,3 +3,4 @@ fn main() {\n keep\n-old\n+new\n+more\n \n\\ No newline at end of file\n";

    #[test]
    fn a_diff_is_read_into_numbered_lines() {
        let diff = parse_diff(DIFF, LINE_LIMIT);
        let lines: Vec<_> = diff.hunks[0]
            .lines
            .iter()
            .map(|line| (line.kind, line.old, line.new, line.text.as_str()))
            .collect();

        assert_eq!(diff.hunks[0].header, "@@ -3,3 +3,4 @@ fn main() {");
        assert_eq!(
            lines,
            [
                (LineKind::Context, Some(3), Some(3), "keep"),
                (LineKind::Removed, Some(4), None, "old"),
                (LineKind::Added, None, Some(4), "new"),
                (LineKind::Added, None, Some(5), "more"),
                (LineKind::Context, Some(5), Some(6), ""),
            ]
        );
        assert_eq!((diff.added, diff.removed), (2, 1));
        assert!(!diff.binary);
        assert_eq!(diff.cut_off_at, None);
    }

    #[test]
    fn a_binary_file_has_no_lines() {
        let diff = parse_diff(
            "diff --git a/i.png b/i.png\nBinary files a/i.png and b/i.png differ\n",
            LINE_LIMIT,
        );

        assert!(diff.binary);
        assert!(diff.hunks.is_empty());
    }

    #[test]
    fn a_long_diff_is_cut_off_but_counted_whole() {
        let diff = parse_diff(DIFF, 3);

        assert_eq!(diff.hunks[0].lines.len(), 2);
        assert_eq!(diff.cut_off_at, Some(6));
        assert_eq!((diff.added, diff.removed), (2, 1));
    }

    #[test]
    fn a_new_files_hunk_starts_at_zero_before() {
        assert_eq!(hunk_starts("-0,0 +1,3 @@"), (0, 1));
        assert_eq!(hunk_starts("-1 +1 @@"), (1, 1));
    }

    #[test]
    fn a_conflicted_file_is_neither_staged_nor_unstaged() {
        let change = &parse("## main\0UU app.rs\0").changes[0];

        assert!(change.conflicted);
        assert!(!change.staged && !change.unstaged);
    }

    #[test]
    fn each_remote_keeps_its_fetch_url() {
        let remotes = parse_remotes(
            "fork\tgit@github.com:me/repo.git (fetch)\nfork\tgit@github.com:me/repo.git (push)\norigin\thttps://github.com/them/repo (fetch)\norigin\thttps://github.com/them/repo (push)\n",
        );

        assert_eq!(
            remotes,
            [
                Remote {
                    name: "fork".into(),
                    url: "git@github.com:me/repo.git".into()
                },
                Remote {
                    name: "origin".into(),
                    url: "https://github.com/them/repo".into()
                },
            ]
        );
    }
}
