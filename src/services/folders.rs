//! The folders in a path on an Environment, for the Open Project Dialog's Folder Picker.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::models::Environment;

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
    #[error("Folders on {0} can't be browsed yet.")]
    Unsupported(String),
}

/// Resolves `path` on the Environment, or its home folder when there is none.
pub async fn resolve(environment: &Environment, path: Option<&str>) -> Result<PathBuf, FolderError> {
    if let Some(destination) = &environment.destination {
        return Err(FolderError::Unsupported(destination.clone()));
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
    folders.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });

    Ok(FolderListing {
        path: display(&resolved),
        parent: resolved.parent().map(display),
        folders,
    })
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
