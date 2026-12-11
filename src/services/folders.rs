//! The folders in a path on an Environment, for the Open Project Dialog's Folder Picker.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use crate::models::Environment;
use crate::services::execution::{self, Unreachable};

/// One folder and the folders directly inside it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderListing {
    /// Absolute, with `~`, `..` and symlinks resolved.
    pub path: String,
    /// `None` at the root.
    pub parent: Option<String>,
    pub folders: Vec<Folder>,
    /// The VS Code `.code-workspace` files in it: each opens the folder that holds it.
    pub workspaces: Vec<Folder>,
}

#[derive(Debug, Serialize)]
pub struct Folder {
    pub name: String,
    pub path: String,
    /// Whether the folder holds a `.git`, so it is a git repository.
    pub repository: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum FolderError {
    #[error("There is no folder at {0}.")]
    Missing(String),
    #[error("{0} is not a folder.")]
    NotAFolder(String),
    #[error("{0} can't be read.")]
    Unreadable(String),
    /// The listing couldn't run, as over an ssh Environment that can't be reached: the message says
    /// why, as the Environment's problem does.
    #[error("{0}")]
    Unreachable(String),
}

/// Resolves `path` on the Environment, or its home folder when there is none.
pub async fn resolve(environment: &Environment, path: Option<&str>) -> Result<PathBuf, FolderError> {
    let listing = run_script(environment, path, Mode::Resolve).await?;
    Ok(PathBuf::from(listing.path))
}

/// Lists the folders in `path` on the Environment, sorted by name; dot-folders only when `include_hidden`.
pub async fn list(
    environment: &Environment,
    path: Option<&str>,
    include_hidden: bool,
) -> Result<FolderListing, FolderError> {
    run_script(environment, path, Mode::List { include_hidden }).await
}

fn listing_of(resolved: &Path, mut folders: Vec<Folder>, mut workspaces: Vec<Folder>) -> FolderListing {
    let by_name = |a: &Folder, b: &Folder| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    };
    folders.sort_by(by_name);
    workspaces.sort_by(by_name);

    FolderListing {
        path: display(resolved),
        parent: resolved.parent().map(display),
        folders,
        workspaces,
    }
}

/// Resolves a path on the Environment and lists the folders in it, in one command, the same script
/// on Local as over ssh.
///
/// Run as `sh -c <script> sh <path> <mode>`. `~` and relative paths are taken from the home
/// folder; symlinks and `..` are resolved with `cd -P`. Over ssh the remote login shell's rc files may print
/// first, so the answer starts after a marker, then is NUL-separated: the path, then one name per
/// folder inside it, each followed by `git` when it is a repository or nothing, then each `.code-workspace` file
/// followed by `workspace` (none of these for `resolve`). A file name can't hold a NUL, so every name parses.
/// The path is the resolved one on success, the expanded one with exit codes 3, 4 and 5: a missing
/// path, a file, and an unreadable folder.
const SCRIPT: &str = r#"
path=$1
case $path in
    "~") path=$HOME ;;
    "~/"*) path=$HOME/${path#"~/"} ;;
    /*) ;;
    *) path=$HOME/$path ;;
esac
printf '\000tri-code-folders\000'
[ -e "$path" ] || { printf '%s\000' "$path"; exit 3; }
[ -d "$path" ] || { printf '%s\000' "$path"; exit 4; }
cd -P -- "$path" 2>/dev/null || { printf '%s\000' "$path"; exit 5; }
printf '%s\000' "$(pwd -P)"
[ "$2" = resolve ] && exit 0
[ -r . ] || exit 5
for name in * .*; do
    case $name in
        . | ..) continue ;;
        .*) [ "$2" = hidden ] || continue ;;
    esac
    if [ -d "$name" ]; then
        if [ -e "$name/.git" ]; then repo=git; else repo=; fi
        printf '%s\000%s\000' "$name" "$repo"
    fi
done
for name in *.code-workspace; do
    [ -f "$name" ] && printf '%s\000workspace\000' "$name"
done
exit 0
"#;
const MARKER: &str = "\0tri-code-folders\0";
const EXIT_MISSING: i32 = 3;
const EXIT_NOT_A_FOLDER: i32 = 4;
const EXIT_UNREADABLE: i32 = 5;

#[derive(Clone, Copy)]
enum Mode {
    Resolve,
    List { include_hidden: bool },
}

async fn run_script(environment: &Environment, path: Option<&str>, mode: Mode) -> Result<FolderListing, FolderError> {
    let wanted = path.unwrap_or("~");
    let mode_argument = match mode {
        Mode::Resolve => "resolve",
        Mode::List { include_hidden: true } => "hidden",
        Mode::List { include_hidden: false } => "visible",
    };

    let result = execution::run(
        environment,
        &["sh", "-c", SCRIPT, "sh", wanted, mode_argument],
        Duration::from_secs(10),
    )
    .await
    .map_err(|Unreachable(message)| FolderError::Unreachable(message))?;

    let output = result.output();
    let mut fields = output
        .find(MARKER)
        .map(|start| output[start + MARKER.len()..].split('\0'));
    let answered_path = fields
        .as_mut()
        .and_then(Iterator::next)
        .map_or_else(|| wanted.to_owned(), str::to_owned);

    match (result.exit_code(), fields) {
        (Some(0), Some(names)) => {
            let resolved = PathBuf::from(answered_path);
            let mut folders = Vec::new();
            let mut workspaces = Vec::new();
            for pair in names.collect::<Vec<_>>().chunks(2).filter(|pair| !pair[0].is_empty()) {
                let entry = Folder {
                    path: display(&resolved.join(pair[0])),
                    name: pair[0].to_owned(),
                    repository: pair.get(1) == Some(&"git"),
                };
                if pair.get(1) == Some(&"workspace") {
                    workspaces.push(entry);
                } else {
                    folders.push(entry);
                }
            }

            Ok(listing_of(&resolved, folders, workspaces))
        }
        (Some(EXIT_MISSING), _) => Err(FolderError::Missing(answered_path)),
        (Some(EXIT_NOT_A_FOLDER), _) => Err(FolderError::NotAFolder(answered_path)),
        (Some(EXIT_UNREADABLE), _) => Err(FolderError::Unreadable(answered_path)),
        _ => Err(FolderError::Unreachable(execution::failure_message(
            &result,
            "The folder listing",
        ))),
    }
}

fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
