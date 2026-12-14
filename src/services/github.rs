//! A branch's pull request on GitHub, through `gh` on the Project's Environment.
//!
//! gh runs from the login shell's PATH, as a Terminal finds it: the app's own PATH may not hold it.

use serde::{Deserialize, Serialize};

use crate::models::{Environment, MergeMethod};
use crate::services::git;

/// The branch's pull request, as the Git Window shows it.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    pub number: u64,
    pub title: String,
    /// `open`, `merged` or `closed`.
    pub state: String,
    pub url: String,
    pub is_draft: bool,
    pub base: String,
    /// `mergeable`, `conflicting` or `unknown` while GitHub works it out.
    pub mergeable: String,
    pub checks: Vec<Check>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Check {
    pub name: String,
    pub outcome: Outcome,
}

#[derive(Debug, Serialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Pending,
    Passed,
    Failed,
    Skipped,
}

/// What the Open a pull request drawer starts from.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestForm {
    /// gh's default repo, `owner/repo`, where the PR goes; none until one is picked.
    pub repo: Option<String>,
    /// The remotes' GitHub repos, to pick from when there is no default.
    pub repos: Vec<String>,
    /// The last commit's subject.
    pub title: String,
    /// The repo's default branch, the base to start from.
    pub base: Option<String>,
}

const FIELDS: &str = "number,title,state,url,isDraft,baseRefName,mergeable,statusCheckRollup";

/// The current branch's pull request, open or the last one; none when it never had one.
pub async fn view(environment: &Environment, folder: &str) -> Result<Option<PullRequest>, String> {
    match gh(environment, folder, &["pr", "view", "--json", FIELDS], None, 30).await {
        Ok(json) => parse_view(&json).map(Some),
        Err(message) if message.contains("no pull requests found") => Ok(None),
        Err(message) => Err(message),
    }
}

/// What the create drawer needs: the repo the PR goes to (or the choices), a title and a base.
pub async fn form(environment: &Environment, folder: &str) -> Result<PullRequestForm, String> {
    let repo = default_repo(environment, folder).await;
    let remotes = git::remotes(environment, folder).await?;
    let mut repos: Vec<String> = remotes
        .remotes
        .iter()
        .filter_map(|remote| repo_of(&remote.url))
        .collect();
    repos.dedup();
    let title = git::last_subject(environment, folder).await.unwrap_or_default();
    let base = match &repo {
        Some(repo) => default_branch(environment, folder, repo).await,
        None => None,
    };

    Ok(PullRequestForm {
        repo,
        repos,
        title,
        base,
    })
}

/// Makes `repo` gh's default for this folder, where its PRs go from now on.
pub async fn set_default(environment: &Environment, folder: &str, repo: &str) -> Result<(), String> {
    gh(environment, folder, &["repo", "set-default", repo], None, 30)
        .await
        .map(|_| ())
}

/// Opens the branch's pull request; the body goes to gh on stdin.
pub async fn create(
    environment: &Environment,
    folder: &str,
    title: &str,
    body: &str,
    base: &str,
    draft: bool,
) -> Result<(), String> {
    let mut arguments = vec!["pr", "create", "--title", title, "--base", base, "--body-file", "-"];
    if draft {
        arguments.push("--draft");
    }
    gh(environment, folder, &arguments, Some(body), 60).await.map(|_| ())
}

/// Merges the current branch's pull request, deleting the branch after when asked (gh then
/// switches to the base); answers with the pull request as merged.
pub async fn merge(
    environment: &Environment,
    folder: &str,
    method: MergeMethod,
    delete_branch: bool,
) -> Result<PullRequest, String> {
    let Some(open) = view(environment, folder)
        .await?
        .filter(|pull_request| pull_request.state == "open")
    else {
        return Err("This branch has no open pull request.".to_owned());
    };

    let mut arguments = vec!["pr", "merge", method.flag()];
    if delete_branch {
        arguments.push("--delete-branch");
    }
    gh(environment, folder, &arguments, None, 120).await?;

    let number = open.number.to_string();
    let json = gh(
        environment,
        folder,
        &["pr", "view", &number, "--json", FIELDS],
        None,
        30,
    )
    .await?;
    parse_view(&json)
}

async fn default_repo(environment: &Environment, folder: &str) -> Option<String> {
    let answer = gh(environment, folder, &["repo", "set-default", "--view"], None, 30)
        .await
        .ok()?;
    let repo = answer.trim();
    let is_repo = repo.split('/').count() == 2 && !repo.contains(char::is_whitespace);
    is_repo.then(|| repo.to_owned())
}

async fn default_branch(environment: &Environment, folder: &str, repo: &str) -> Option<String> {
    let arguments = [
        "repo",
        "view",
        repo,
        "--json",
        "defaultBranchRef",
        "--jq",
        ".defaultBranchRef.name",
    ];
    let branch = gh(environment, folder, &arguments, None, 30).await.ok()?;
    Some(branch.trim().to_owned()).filter(|branch| !branch.is_empty())
}

/// `owner/repo` from a GitHub remote's URL, over ssh or https; none for any other host.
pub fn repo_of(url: &str) -> Option<String> {
    let (_, path) = url.split_once("github.com")?;
    let path = path.trim_start_matches([':', '/']).trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    let is_plain = |part: &str| !part.is_empty() && !part.contains(['/', ' ']);
    (is_plain(owner) && is_plain(name)).then(|| format!("{owner}/{name}"))
}

/// Parses `gh pr view --json ...`.
pub fn parse_view(json: &str) -> Result<PullRequest, String> {
    let raw: RawPullRequest = serde_json::from_str(json).map_err(|error| format!("gh answered oddly: {error}"))?;

    Ok(PullRequest {
        number: raw.number,
        title: raw.title,
        state: raw.state.to_lowercase(),
        url: raw.url,
        is_draft: raw.is_draft,
        base: raw.base_ref_name,
        mergeable: raw.mergeable.to_lowercase(),
        checks: raw.status_check_rollup.into_iter().map(RawCheck::into_check).collect(),
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPullRequest {
    number: u64,
    title: String,
    state: String,
    url: String,
    #[serde(default)]
    is_draft: bool,
    base_ref_name: String,
    #[serde(default)]
    mergeable: String,
    #[serde(default)]
    status_check_rollup: Vec<RawCheck>,
}

/// A check run (Actions) has a status and, once completed, a conclusion; a status context has a state.
#[derive(Deserialize)]
struct RawCheck {
    name: Option<String>,
    context: Option<String>,
    status: Option<String>,
    conclusion: Option<String>,
    state: Option<String>,
}

impl RawCheck {
    fn into_check(self) -> Check {
        let result = match (&self.status, &self.conclusion, &self.state) {
            (Some(status), _, _) if status != "COMPLETED" => "PENDING",
            (_, Some(conclusion), _) => conclusion.as_str(),
            (_, _, Some(state)) => state.as_str(),
            _ => "PENDING",
        };
        let outcome = match result {
            "SUCCESS" => Outcome::Passed,
            "PENDING" | "EXPECTED" | "" => Outcome::Pending,
            "NEUTRAL" | "SKIPPED" => Outcome::Skipped,
            _ => Outcome::Failed,
        };
        Check {
            name: self.name.or(self.context).unwrap_or_default(),
            outcome,
        }
    }
}

/// Runs `gh <arguments>` in `folder` with the login shell's PATH, never prompting, and gives what
/// it printed after the marker.
async fn gh(
    environment: &Environment,
    folder: &str,
    arguments: &[&str],
    input: Option<&str>,
    seconds: u64,
) -> Result<String, String> {
    let mut command = vec!["sh", "-c", SCRIPT, "sh", folder];
    command.extend_from_slice(arguments);
    git::run(environment, &command, input, seconds, false).await
}

const SCRIPT: &str = r#"cd "$1" || exit 1
shift
login_path=$("${SHELL:-/bin/sh}" -l -c env 2>/dev/null </dev/null | sed -n 's/^PATH=//p' | head -n 1)
[ -n "$login_path" ] && PATH=$login_path
export PATH GH_PROMPT_DISABLED=1 GIT_TERMINAL_PROMPT=0 NO_COLOR=1
printf '\000tri-code-git\000' && exec gh "$@""#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remotes_github_repo_is_read_from_ssh_and_https_urls() {
        assert_eq!(
            repo_of("git@github.com:its-Tyrique/tri-code.git").as_deref(),
            Some("its-Tyrique/tri-code")
        );
        assert_eq!(
            repo_of("https://github.com/Waldo/tri-code").as_deref(),
            Some("Waldo/tri-code")
        );
        assert_eq!(repo_of("ssh://git@github.com/a/b.git/").as_deref(), Some("a/b"));
        assert_eq!(repo_of("git@gitlab.com:a/b.git"), None);
    }

    #[test]
    fn a_pull_request_reads_its_checks() {
        let pull_request = parse_view(
            r#"{"number":52,"title":"Stage","state":"OPEN","url":"https://github.com/a/b/pull/52","isDraft":false,
            "baseRefName":"laravel-rust","mergeable":"MERGEABLE","statusCheckRollup":[
              {"__typename":"CheckRun","name":"test","status":"COMPLETED","conclusion":"SUCCESS"},
              {"__typename":"CheckRun","name":"lint","status":"IN_PROGRESS","conclusion":""},
              {"__typename":"StatusContext","context":"ci/old","state":"FAILURE"},
              {"__typename":"CheckRun","name":"docs","status":"COMPLETED","conclusion":"SKIPPED"}]}"#,
        )
        .unwrap();

        assert_eq!(
            (pull_request.state.as_str(), pull_request.mergeable.as_str()),
            ("open", "mergeable")
        );
        let outcomes: Vec<_> = pull_request
            .checks
            .iter()
            .map(|check| (check.name.as_str(), check.outcome))
            .collect();
        assert_eq!(
            outcomes,
            [
                ("test", Outcome::Passed),
                ("lint", Outcome::Pending),
                ("ci/old", Outcome::Failed),
                ("docs", Outcome::Skipped),
            ]
        );
    }
}
