//! The Editor Window's files: a Project's folders listed one at a time, and its files read, on the
//! Project's Environment.
//!
//! Each operation is one script run through `execution`, the same on Local as over ssh, as
//! `folders.rs` and `git.rs` do, so one code path serves both and a test of either covers the
//! other. Paths reach the script as arguments, never inside its text.

use std::time::Duration;

use serde::Serialize;

use crate::models::Environment;
use crate::services::execution::{self, Unreachable};

/// A file up to this size opens to edit.
pub const EDITABLE_LIMIT: u64 = 5 * 1024 * 1024;
/// A file up to this size opens read-only; a bigger one is too large to open.
pub const READABLE_LIMIT: u64 = 20 * 1024 * 1024;
/// A NUL byte in this much of the start of a file makes it binary.
const BINARY_SNIFF: usize = 8 * 1024;

/// The entries directly inside one of a Project's folders.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FolderListing {
    /// The folder, relative to the Project's folder: `""` is the Project's folder itself.
    pub path: String,
    /// Folders first, then files, each by name.
    pub entries: Vec<Entry>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub is_folder: bool,
    /// Git's letter for a changed file: M, A, D, R, C, U for one git doesn't track yet, or `!` for a
    /// conflict a pull stopped on.
    pub git_letter: Option<char>,
    /// A folder with a changed file somewhere inside it.
    pub has_changes: bool,
    /// Kept out of git by a `.gitignore`.
    pub is_ignored: bool,
}

/// A file as the Editor Window shows it.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileContent {
    /// Relative to the Project's folder.
    pub path: String,
    /// In bytes.
    pub size: u64,
    /// The text, or `None` for a binary file or one too large to open.
    pub text: Option<String>,
    pub is_binary: bool,
    pub is_too_large: bool,
    /// Between `EDITABLE_LIMIT` and `READABLE_LIMIT`: shown, never edited.
    pub is_read_only: bool,
    /// The file's Stamp when it was read, for a save to carry.
    pub stamp: String,
}

/// A file's Stamp after a save.
#[derive(Debug, Serialize, PartialEq)]
pub struct Saved {
    pub stamp: String,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum FileError {
    /// Absolute, or climbing out with `..`: the Editor Window reaches only its Project's folder.
    #[error("{0} is outside the Project.")]
    Outside(String),
    #[error("There is nothing at {0}.")]
    Missing(String),
    #[error("{0} is not a folder.")]
    NotAFolder(String),
    #[error("{0} is not a file.")]
    NotAFile(String),
    #[error("{0} can't be read.")]
    Unreadable(String),
    #[error("{0} can't be written.")]
    Unwritable(String),
    /// Its Stamp moved since the Editor Window read it: something else wrote to it.
    #[error("{0} changed on disk.")]
    Changed(String),
    #[error("{0} is too large to save.")]
    TooLarge(String),
    /// The script couldn't run, as over an ssh Environment that can't be reached.
    #[error("{0}")]
    Unreachable(String),
}

/// `path` made safe to join onto the Project's folder: relative, `/`-separated, without `.`, `..`
/// or empty parts. A path that is absolute or climbs out is refused.
pub fn relative_path(path: &str) -> Result<String, FileError> {
    if path.starts_with('/') || path.starts_with('~') {
        return Err(FileError::Outside(path.to_owned()));
    }
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => return Err(FileError::Outside(path.to_owned())),
            part => parts.push(part),
        }
    }
    Ok(parts.join("/"))
}

/// Lists the folder at `path` inside the Project's `root`, with git's view of each entry when
/// `root` is in a repository.
pub async fn list(environment: &Environment, root: &str, path: &str) -> Result<FolderListing, FileError> {
    let path = relative_path(path)?;
    let pathspec = if path.is_empty() { "." } else { path.as_str() };
    let result = run(environment, LIST, &[root, pathspec]).await?;
    let output = result.output();
    let answer = after_marker(&output, MARKER);

    match (result.exit_code(), answer) {
        (Some(0), Some(answer)) => {
            let (names, git) = answer.split_once(GIT_MARKER).unwrap_or((answer, ""));
            Ok(listing(&path, names, git))
        }
        (Some(EXIT_MISSING), _) => Err(FileError::Missing(display_path(&path))),
        (Some(EXIT_WRONG_KIND), _) => Err(FileError::NotAFolder(display_path(&path))),
        (Some(EXIT_UNREADABLE), _) => Err(FileError::Unreadable(display_path(&path))),
        _ => Err(FileError::Unreachable(execution::failure_message(
            &result,
            "The folder listing",
        ))),
    }
}

/// Reads the file at `path` inside the Project's `root`. A file too large to open is not read.
pub async fn read(environment: &Environment, root: &str, path: &str) -> Result<FileContent, FileError> {
    let path = relative_path(path)?;
    if path.is_empty() {
        return Err(FileError::NotAFile(display_path(&path)));
    }
    let limit = READABLE_LIMIT.to_string();
    let result = run(environment, READ, &[root, &path, &limit]).await?;
    let bytes = result.output_bytes();
    let marker = MARKER.as_bytes();
    let body = bytes
        .windows(marker.len())
        .position(|window| window == marker)
        .map(|start| &bytes[start + marker.len()..]);

    match (result.exit_code(), body) {
        (Some(0), Some(body)) => Ok(content(path, body)),
        (Some(EXIT_MISSING), _) => Err(FileError::Missing(path)),
        (Some(EXIT_WRONG_KIND), _) => Err(FileError::NotAFile(path)),
        (Some(EXIT_UNREADABLE), _) => Err(FileError::Unreadable(path)),
        _ => Err(FileError::Unreachable(execution::failure_message(
            &result,
            "Reading the file",
        ))),
    }
}

/// Writes `text` over the file at `path` inside the Project's `root`, in place, so the file keeps its
/// permissions and a link stays a link. With `stamp`, the file is left alone when it changed since
/// the Editor Window read it; without, it is overwritten whatever happened. Answers its new Stamp.
pub async fn write(
    environment: &Environment,
    root: &str,
    path: &str,
    text: &str,
    stamp: Option<&str>,
) -> Result<Saved, FileError> {
    let path = relative_path(path)?;
    if path.is_empty() {
        return Err(FileError::NotAFile(display_path(&path)));
    }
    if text.len() as u64 > EDITABLE_LIMIT {
        return Err(FileError::TooLarge(path));
    }
    let result = run_with_input(
        environment,
        WRITE,
        &[root, &path, stamp.unwrap_or_default()],
        Some(text),
    )
    .await?;
    let output = result.output();

    match (result.exit_code(), after_marker(&output, MARKER)) {
        (Some(0), Some(stamp)) => Ok(Saved {
            stamp: stamp.trim().to_owned(),
        }),
        (Some(EXIT_MISSING), _) => Err(FileError::Missing(path)),
        (Some(EXIT_WRONG_KIND), _) => Err(FileError::NotAFile(path)),
        (Some(EXIT_UNREADABLE), _) => Err(FileError::Unwritable(path)),
        (Some(EXIT_CHANGED), _) => Err(FileError::Changed(path)),
        _ => Err(FileError::Unreachable(execution::failure_message(
            &result,
            "Saving the file",
        ))),
    }
}

async fn run(
    environment: &Environment,
    script: &str,
    arguments: &[&str],
) -> Result<laravel::process::ProcessResult, FileError> {
    run_with_input(environment, script, arguments, None).await
}

/// Runs `sh -c <script> sh <arguments>`, with `input` on its stdin: over ssh too, never in a shell line.
async fn run_with_input(
    environment: &Environment,
    script: &str,
    arguments: &[&str],
    input: Option<&str>,
) -> Result<laravel::process::ProcessResult, FileError> {
    let mut command = vec!["sh", "-c", script, "sh"];
    command.extend_from_slice(arguments);
    execution::run_with_input(environment, &command, input, Duration::from_secs(20))
        .await
        .map_err(|Unreachable(message)| FileError::Unreachable(message))
}

/// The answer starts after a marker, since over ssh a login shell's rc files may print first.
fn after_marker<'a>(output: &'a str, marker: &str) -> Option<&'a str> {
    output.find(marker).map(|start| &output[start + marker.len()..])
}

/// A path as an error names it: the Project's folder itself has no path of its own.
fn display_path(path: &str) -> String {
    if path.is_empty() {
        "The Project's folder".to_owned()
    } else {
        path.to_owned()
    }
}

/// Lists a folder: `sh -c LIST sh <root> <folder>`. After the marker, NUL-separated: each entry's
/// name, then `d` for a folder or `f`. Then, inside a repository, a second marker, the Project's
/// folder's place in the repository (`git rev-parse --show-prefix`), and `git status -z` for the
/// folder, ignored entries included. `.git` itself is never listed.
const LIST: &str = r#"cd -- "$1" 2>/dev/null || exit 3
[ -e "$2" ] || exit 3
[ -d "$2" ] || exit 4
cd -- "$2" 2>/dev/null && [ -r . ] || exit 5
printf '\000tri-code-files\000'
for name in * .*; do
    case $name in
        . | .. | .git) continue ;;
    esac
    [ -e "$name" ] || [ -L "$name" ] || continue
    if [ -d "$name" ]; then kind=d; else kind=f; fi
    printf '%s\000%s\000' "$name" "$kind"
done
cd -- "$1" || exit 0
prefix=$(git rev-parse --show-prefix 2>/dev/null) || exit 0
printf '\000tri-code-git\000%s\000' "$prefix"
git status --porcelain=v1 -z --ignored=matching --untracked-files=all -- "$2" 2>/dev/null
exit 0"#;
const MARKER: &str = "\0tri-code-files\0";
const GIT_MARKER: &str = "\0tri-code-git\0";

/// Reads a file: `sh -c READ sh <root> <file> <limit>`. After the marker: its Stamp and a NUL, then
/// its bytes when it is no bigger than the limit.
///
/// A Stamp is the file's modification time in seconds and its size, from GNU `stat`, else BSD's.
/// Seconds are what both give, so a change of the same size within the second of a read goes unseen.
const READ: &str = r#"stamp() { stat -c '%Y %s' -- "$1" 2>/dev/null || stat -f '%m %z' -- "$1"; }
cd -- "$1" 2>/dev/null || exit 3
[ -e "$2" ] || exit 3
[ -f "$2" ] || exit 4
[ -r "$2" ] || exit 5
stamp=$(stamp "$2") || exit 5
printf '\000tri-code-files\000%s\000' "$stamp"
[ "${stamp#* }" -le "$3" ] && cat -- "$2"
exit 0"#;

/// Saves a file: `sh -c WRITE sh <root> <file> <stamp>`, its text on stdin. An empty stamp
/// overwrites whatever is there. A refusal still reads stdin to its end, so ssh isn't left writing
/// into a closed pipe. After the marker: the new Stamp.
const WRITE: &str = r#"stamp() { stat -c '%Y %s' -- "$1" 2>/dev/null || stat -f '%m %z' -- "$1"; }
refuse() { cat > /dev/null; exit "$1"; }
cd -- "$1" 2>/dev/null || refuse 3
[ -e "$2" ] || refuse 3
[ -f "$2" ] || refuse 4
[ -w "$2" ] || refuse 5
[ -z "$3" ] || [ "$(stamp "$2")" = "$3" ] || refuse 6
cat > "$2" || exit 5
printf '\000tri-code-files\000%s' "$(stamp "$2")"
exit 0"#;

const EXIT_MISSING: i32 = 3;
const EXIT_WRONG_KIND: i32 = 4;
const EXIT_UNREADABLE: i32 = 5;
const EXIT_CHANGED: i32 = 6;

/// The listing from the script's answer: `names` as pairs of name and kind, `git` as the prefix
/// then `git status -z`'s entries.
fn listing(path: &str, names: &str, git: &str) -> FolderListing {
    let mut entries: Vec<Entry> = names
        .split('\0')
        .collect::<Vec<_>>()
        .chunks(2)
        .filter(|pair| pair.len() == 2 && !pair[0].is_empty())
        .map(|pair| Entry {
            name: pair[0].to_owned(),
            is_folder: pair[1] == "d",
            git_letter: None,
            has_changes: false,
            is_ignored: false,
        })
        .collect();

    let mut fields = git.split('\0');
    if let Some(prefix) = fields.next() {
        let folder = match path {
            "" => prefix.to_owned(),
            path => format!("{prefix}{path}/"),
        };
        mark(&mut entries, &folder, fields);
    }

    entries.sort_by(|a, b| {
        b.is_folder
            .cmp(&a.is_folder)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
    FolderListing {
        path: path.to_owned(),
        entries,
    }
}

/// Puts git's view on the entries of `folder` (relative to the repository, ending in `/` unless it
/// is the repository's root): a letter on a changed file, a dot on a folder with changes inside,
/// and ignored ones muted. Paths in `git status -z` are from the repository's root, and a rename
/// is followed by the path it came from.
fn mark<'a>(entries: &mut [Entry], folder: &str, mut fields: impl Iterator<Item = &'a str>) {
    while let Some(field) = fields.next() {
        let (Some(code), Some(path)) = (field.get(..2), field.get(3..)) else {
            continue;
        };
        if matches!(code.as_bytes()[0], b'R' | b'C') {
            fields.next();
        }
        let Some(inside) = path.strip_prefix(folder) else {
            continue;
        };
        let (name, rest) = inside.split_once('/').unwrap_or((inside, ""));
        let Some(entry) = entries.iter_mut().find(|entry| entry.name == name) else {
            continue;
        };
        match (code, rest.is_empty()) {
            ("!!", true) => entry.is_ignored = true,
            ("!!", false) => {}
            (_, true) if !entry.is_folder => entry.git_letter = Some(letter(code)),
            _ => entry.has_changes = true,
        }
    }
}

/// The one letter the tree shows for git's two: the working tree's change, else the index's;
/// a file git doesn't track is U, and a conflict is `!`, so it never looks like a new file.
fn letter(code: &str) -> char {
    if matches!(code, "DD" | "AU" | "UD" | "UA" | "DU" | "AA" | "UU") {
        return '!';
    }
    let mut letters = code.chars();
    let (index, tree) = (letters.next().unwrap_or(' '), letters.next().unwrap_or(' '));
    match (index, tree) {
        ('?', _) => 'U',
        (index, ' ') => index,
        (_, tree) => tree,
    }
}

/// The file from the script's answer: its Stamp, a NUL, then its bytes unless it is too large.
fn content(path: String, body: &[u8]) -> FileContent {
    let (stamp, bytes) = match body.iter().position(|&byte| byte == 0) {
        Some(end) => (&body[..end], &body[end + 1..]),
        None => (body, &[][..]),
    };
    let stamp = String::from_utf8_lossy(stamp).trim().to_owned();
    let size: u64 = stamp
        .split_once(' ')
        .and_then(|(_, size)| size.parse().ok())
        .unwrap_or_default();
    let is_too_large = size > READABLE_LIMIT;
    let is_binary = !is_too_large && bytes[..bytes.len().min(BINARY_SNIFF)].contains(&0);
    let text = (!is_too_large && !is_binary).then(|| String::from_utf8_lossy(bytes).into_owned());

    FileContent {
        path,
        size,
        text,
        is_binary,
        is_too_large,
        is_read_only: size > EDITABLE_LIMIT,
        stamp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_that_climbs_out_or_is_absolute_is_refused() {
        assert_eq!(relative_path("src/./main.rs//"), Ok("src/main.rs".to_owned()));
        assert_eq!(relative_path(""), Ok(String::new()));
        assert!(relative_path("../secrets").is_err());
        assert!(relative_path("src/../../x").is_err());
        assert!(relative_path("/etc/passwd").is_err());
        assert!(relative_path("~/.ssh/id_rsa").is_err());
    }

    #[test]
    fn git_letters_dots_and_ignored_names_land_on_the_folders_entries() {
        let names = "src\0d\0target\0d\0README.md\0f\0new.txt\0f\0old.rs\0f\0clash.rs\0f\0";
        let git = "app/\0 M app/README.md\0?? app/new.txt\0R  app/old.rs\0app/older.rs\0 M app/src/lib.rs\0!! app/target/\0UU app/clash.rs\0";
        let listing = listing("", names, git);
        let entry = |name: &str| listing.entries.iter().find(|entry| entry.name == name).unwrap();

        assert_eq!(entry("README.md").git_letter, Some('M'));
        assert_eq!(entry("new.txt").git_letter, Some('U'));
        assert_eq!(entry("old.rs").git_letter, Some('R'));
        assert_eq!(entry("clash.rs").git_letter, Some('!'));
        assert!(entry("src").has_changes);
        assert!(entry("target").is_ignored);
        assert_eq!(
            listing
                .entries
                .iter()
                .map(|entry| entry.name.as_str())
                .collect::<Vec<_>>(),
            ["src", "target", "clash.rs", "new.txt", "old.rs", "README.md"]
        );
    }

    #[test]
    fn a_nul_near_the_start_makes_a_file_binary_and_a_huge_one_is_not_read() {
        let binary = content("a.png".into(), b"1700000000 4\0\x89P\0G");
        assert!(binary.is_binary);
        assert_eq!(binary.text, None);

        let huge = content(
            "big.log".into(),
            format!("1700000000 {}\0", READABLE_LIMIT + 1).as_bytes(),
        );
        assert!(huge.is_too_large);
        assert_eq!(huge.text, None);

        let text = content("a.rs".into(), b"1700000000 10\0fn x() {}");
        assert_eq!(text.text.as_deref(), Some("fn x() {}"));
        assert!(!text.is_read_only);
        assert_eq!(text.size, 10);
        assert_eq!(text.stamp, "1700000000 10");
    }
}
