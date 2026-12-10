//! Reads a folder's git state by running git in it. Local folders only, for now.

use std::io;
use std::path::PathBuf;

use serde::Serialize;

/// A folder's branch and its changed files, as `git status` reports them.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GitStatus {
    /// The current branch; `HEAD (detached)` when there is none.
    pub branch: String,
    pub changes: Vec<Change>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Change {
    /// The two letters git prints: the index, then the working tree. `??` for an untracked file.
    pub code: String,
    pub path: String,
}

/// Parses `git status --porcelain=v1 -b`. The first line is the branch; each line after is a change.
pub fn parse(output: &str) -> GitStatus {
    let mut branch = String::from("HEAD (detached)");
    let mut changes = Vec::new();

    for line in output.lines() {
        if let Some(head) = line.strip_prefix("## ") {
            // `main...origin/main [ahead 1]`, `No commits yet on main`, or `HEAD (no branch)`.
            branch = if let Some(name) = head.strip_prefix("No commits yet on ") {
                name.to_owned()
            } else if head.starts_with("HEAD (no branch)") {
                "HEAD (detached)".to_owned()
            } else {
                head.split("...").next().unwrap_or(head).to_owned()
            };
        } else if let (Some(code), Some(path)) = (line.get(..2), line.get(3..)) {
            changes.push(Change {
                code: code.to_owned(),
                path: path.to_owned(),
            });
        }
    }

    GitStatus { branch, changes }
}

/// The folder's status. An error is git's own message, such as the folder not being a repository.
pub async fn status(folder: PathBuf) -> Result<GitStatus, String> {
    let output = tokio::task::spawn_blocking(move || {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&folder)
            .args(["status", "--porcelain=v1", "-b"])
            .output()
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(io_message)?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(parse(&String::from_utf8_lossy(&output.stdout)))
}

fn io_message(error: io::Error) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_branch_is_read_from_the_first_line() {
        let status = parse("## main...origin/main [ahead 1]\n");

        assert_eq!(status.branch, "main");
        assert!(status.changes.is_empty());
    }

    #[test]
    fn a_repository_with_no_commits_names_its_branch() {
        assert_eq!(parse("## No commits yet on main\n").branch, "main");
    }

    #[test]
    fn a_detached_head_is_named_as_such() {
        assert_eq!(parse("## HEAD (no branch)\n").branch, "HEAD (detached)");
    }

    #[test]
    fn each_changed_file_keeps_its_two_letter_code() {
        let status = parse("## main\n M src/lib.rs\nA  new.rs\n?? notes.md\n");

        assert_eq!(
            status.changes,
            vec![
                Change {
                    code: " M".into(),
                    path: "src/lib.rs".into()
                },
                Change {
                    code: "A ".into(),
                    path: "new.rs".into()
                },
                Change {
                    code: "??".into(),
                    path: "notes.md".into()
                },
            ]
        );
    }
}
