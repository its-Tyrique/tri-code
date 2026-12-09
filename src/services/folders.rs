//! The folders in a path on an Environment, for the Open Project Dialog's Folder Picker.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use crate::config::ssh::Ssh;
use crate::models::Environment;
use crate::services::commands;

/// One folder and the folders directly inside it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderListing {
    /// Absolute, with `~`, `..` and symlinks resolved.
    pub path: String,
    /// `None` at the root.
    pub parent: Option<String>,
    pub folders: Vec<Folder>,
}

#[derive(Debug, Serialize)]
pub struct Folder {
    pub name: String,
    pub path: String,
}

#[derive(Debug, thiserror::Error)]
pub enum FolderError {
    #[error("There is no folder at {0}.")]
    Missing(String),
    #[error("{0} is not a folder.")]
    NotAFolder(String),
    #[error("{0} can't be read.")]
    Unreadable(String),
    /// ssh failed or timed out: the message says why, as the Environment's problem does.
    #[error("{0}")]
    Unreachable(String),
}

/// Resolves `path` on the Environment, or its home folder when there is none.
pub async fn resolve(environment: &Environment, path: Option<&str>) -> Result<PathBuf, FolderError> {
    if let Some(destination) = &environment.destination {
        let listing = remote(environment, destination, path, RemoteMode::Resolve).await?;
        return Ok(PathBuf::from(listing.path));
    }

    let wanted = expand_home(path.unwrap_or("~"));
    let resolved = tokio::fs::canonicalize(&wanted)
        .await
        .map_err(|error| describe(&error, &wanted))?;

    if !tokio::fs::metadata(&resolved)
        .await
        .map_err(|error| describe(&error, &resolved))?
        .is_dir()
    {
        return Err(FolderError::NotAFolder(display(&resolved)));
    }

    Ok(resolved)
}

/// Lists the folders in `path` on the Environment, sorted by name; dot-folders only when `include_hidden`.
pub async fn list(
    environment: &Environment,
    path: Option<&str>,
    include_hidden: bool,
) -> Result<FolderListing, FolderError> {
    if let Some(destination) = &environment.destination {
        let mode = RemoteMode::List { include_hidden };
        return remote(environment, destination, path, mode).await;
    }

    let resolved = resolve(environment, path).await?;
    let mut entries = tokio::fs::read_dir(&resolved)
        .await
        .map_err(|error| describe(&error, &resolved))?;

    let mut folders = Vec::new();
    while let Some(entry) = entries
        .next_entry()
        .await
        .map_err(|error| describe(&error, &resolved))?
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') && !include_hidden {
            continue;
        }

        // Follows symlinks, so a link to a folder is listed as one; an entry that can't be read is left out...
        let is_folder = tokio::fs::metadata(entry.path())
            .await
            .is_ok_and(|metadata| metadata.is_dir());
        if is_folder {
            folders.push(Folder {
                path: display(&entry.path()),
                name,
            });
        }
    }

    Ok(listing_of(&resolved, folders))
}

fn listing_of(resolved: &Path, mut folders: Vec<Folder>) -> FolderListing {
    folders.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });

    FolderListing {
        path: display(resolved),
        parent: resolved.parent().map(display),
        folders,
    }
}

/// Resolves a path on an ssh Environment and lists the folders in it, in one remote command.
///
/// Run as `sh -c <script> sh <path> <mode>`. `~` and relative paths are taken from the remote home
/// folder; symlinks and `..` are resolved with `cd -P`. The remote login shell's rc files may print
/// first, so the answer starts after a marker, then is NUL-separated: the path, then one name per
/// folder inside it (none for `resolve`). A file name can't hold a NUL, so every name parses.
/// The path is the resolved one on success, the expanded one with exit codes 3, 4 and 5: a missing
/// path, a file, and an unreadable folder.
const REMOTE_SCRIPT: &str = r#"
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
    if [ -d "$name" ]; then printf '%s\000' "$name"; fi
done
exit 0
"#;
const REMOTE_MARKER: &str = "\0tri-code-folders\0";
const EXIT_MISSING: i32 = 3;
const EXIT_NOT_A_FOLDER: i32 = 4;
const EXIT_UNREADABLE: i32 = 5;

#[derive(Clone, Copy)]
enum RemoteMode {
    Resolve,
    List { include_hidden: bool },
}

async fn remote(
    environment: &Environment,
    destination: &str,
    path: Option<&str>,
    mode: RemoteMode,
) -> Result<FolderListing, FolderError> {
    let wanted = path.unwrap_or("~");
    let mode_argument = match mode {
        RemoteMode::Resolve => "resolve",
        RemoteMode::List { include_hidden: true } => "hidden",
        RemoteMode::List { include_hidden: false } => "visible",
    };
    // ssh gives up on its own after ConnectTimeout; this also bounds a host that answers and then hangs...
    let connect_timeout = Duration::from(laravel::config().section::<Ssh>().connect_timeout);
    let timeout = connect_timeout + Duration::from_secs(10);

    let result = commands::run(
        environment,
        &["sh", "-c", REMOTE_SCRIPT, "sh", wanted, mode_argument],
        timeout,
    )
    .await
    .map_err(|error| FolderError::Unreachable(commands::error_message(destination, &error)))?;

    let output = result.output();
    let mut fields = output
        .find(REMOTE_MARKER)
        .map(|start| output[start + REMOTE_MARKER.len()..].split('\0'));
    let remote_path = fields
        .as_mut()
        .and_then(Iterator::next)
        .map_or_else(|| wanted.to_owned(), str::to_owned);

    match (result.exit_code(), fields) {
        (Some(0), Some(names)) => {
            let resolved = PathBuf::from(remote_path);
            let folders = names
                .filter(|name| !name.is_empty())
                .map(|name| Folder {
                    path: display(&resolved.join(name)),
                    name: name.to_owned(),
                })
                .collect();

            Ok(listing_of(&resolved, folders))
        }
        (Some(EXIT_MISSING), _) => Err(FolderError::Missing(remote_path)),
        (Some(EXIT_NOT_A_FOLDER), _) => Err(FolderError::NotAFolder(remote_path)),
        (Some(EXIT_UNREADABLE), _) => Err(FolderError::Unreadable(remote_path)),
        _ => Err(FolderError::Unreachable(commands::failure_message(&result))),
    }
}

fn expand_home(path: &str) -> PathBuf {
    let home = std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"));

    match path.strip_prefix('~') {
        Some("") => home,
        Some(rest) if rest.starts_with('/') => home.join(rest.trim_start_matches('/')),
        // A relative path is taken from the home folder, where the picker starts...
        _ => home.join(path),
    }
}

fn describe(error: &std::io::Error, path: &Path) -> FolderError {
    match error.kind() {
        ErrorKind::NotFound => FolderError::Missing(display(path)),
        ErrorKind::NotADirectory => FolderError::NotAFolder(display(path)),
        _ => FolderError::Unreadable(display(path)),
    }
}

fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
