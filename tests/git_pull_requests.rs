use app::models::{Environment, MergeMethod, Project, Window, WindowKind};
use laravel::model::create;
use laravel::process::{self, FakeResult, Invocation, ProcessFake};
use laravel::testing::prelude::*;

const MARKER: &str = "\0tri-code-git\0";

/// One faked call: gh's or git's arguments after the folder, what it prints, and its exit code.
struct Reply {
    gh: bool,
    arguments: &'static str,
    output: &'static str,
    exit: i32,
}

const fn gh(arguments: &'static str, output: &'static str) -> Reply {
    Reply {
        gh: true,
        arguments,
        output,
        exit: 0,
    }
}

const fn git(arguments: &'static str, output: &'static str) -> Reply {
    Reply {
        gh: false,
        arguments,
        output,
        exit: 0,
    }
}

/// Fakes every `sh` the app runs: each git or gh call answers from `replies`, or fails.
fn fake(replies: Vec<Reply>) -> ProcessFake {
    process::fake()
        .with("sh *", move |invocation: &Invocation| -> FakeResult {
            let (is_gh, rest) = call(invocation);
            match replies
                .iter()
                .find(|reply| reply.gh == is_gh && reply.arguments == rest)
            {
                Some(reply) if reply.exit == 0 => process::result().output(format!("{MARKER}{}", reply.output)),
                Some(reply) => process::result().error_output(reply.output).exit_code(reply.exit),
                None => process::result()
                    .error_output(format!("not faked: {rest}"))
                    .exit_code(2),
            }
        })
        .with("open *", "")
}

/// Whether the call is gh's, and its arguments after the folder.
fn call(invocation: &Invocation) -> (bool, String) {
    let arguments: Vec<String> = invocation
        .arguments()
        .iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let is_gh = arguments.get(1).is_some_and(|script| script.contains("exec gh"));
    (is_gh, arguments.get(4..).unwrap_or_default().join(" "))
}

async fn git_window(app: &Application) -> laravel::Result<Window> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    let project = create!(Project {
        environment: &local,
        name: "repo",
        path: "/code/repo".to_owned(),
        opened_at: laravel::now(),
    })
    .await?;
    app.post(format!("/projects/{}/windows", project.id))
        .from("/")
        .json(json!({ "kind": "git" }))
        .await
        .assert_redirect_back_without_errors();
    Ok(Window::query()
        .filter(Window::kind.eq(WindowKind::Git))
        .first()
        .await?
        .expect("the Git Window"))
}

const VIEW: &str = "pr view --json number,title,state,url,isDraft,baseRefName,mergeable,statusCheckRollup";
const PULL_REQUEST: &str = r#"{"number":52,"title":"Stage","state":"OPEN","url":"https://github.com/its-Tyrique/tri-code/pull/52","isDraft":false,"baseRefName":"laravel-rust","mergeable":"MERGEABLE","statusCheckRollup":[{"name":"test","status":"IN_PROGRESS","conclusion":""}]}"#;
const REMOTES: &str = "fork\tgit@github.com:its-Tyrique/tri-code.git (fetch)\nfork\tgit@github.com:its-Tyrique/tri-code.git (push)\norigin\thttps://github.com/WaldoJoubert-GH/tri-code (fetch)\norigin\thttps://github.com/WaldoJoubert-GH/tri-code (push)\n";

#[laravel::test]
async fn a_branch_with_no_pull_request_has_none(app: Application) -> laravel::Result<()> {
    let _processes = fake(vec![Reply {
        gh: true,
        arguments: VIEW,
        output: "no pull requests found for branch \"feature\"\n",
        exit: 1,
    }]);
    let window = git_window(&app).await?;

    app.get(format!("/windows/{}/git/pull-request", window.id))
        .await
        .assert_ok()
        .assert_json_path("pullRequest", serde_json::Value::Null);
    Ok(())
}

#[laravel::test]
async fn the_pull_request_shows_with_its_checks(app: Application) -> laravel::Result<()> {
    let _processes = fake(vec![gh(VIEW, PULL_REQUEST)]);
    let window = git_window(&app).await?;

    app.get(format!("/windows/{}/git/pull-request", window.id))
        .await
        .assert_ok()
        .assert_json_path("pullRequest.number", 52)
        .assert_json_path("pullRequest.state", "open")
        .assert_json_path("pullRequest.base", "laravel-rust")
        .assert_json_path("pullRequest.checks.0.outcome", "pending")
        .assert_json_path("mergeMethod", "merge");
    Ok(())
}

#[laravel::test]
async fn the_form_names_the_repo_the_title_and_the_base(app: Application) -> laravel::Result<()> {
    let _processes = fake(vec![
        gh("repo set-default --view", "its-Tyrique/tri-code\n"),
        gh(
            "repo view its-Tyrique/tri-code --json defaultBranchRef --jq .defaultBranchRef.name",
            "main\n",
        ),
        git("remote -v", REMOTES),
        git("rev-list --count HEAD --not --remotes", "0\n"),
        git("log -1 --format=%s", "Git Window: stage and commit\n"),
    ]);
    let window = git_window(&app).await?;

    app.get(format!("/windows/{}/git/pull-request/form", window.id))
        .await
        .assert_ok()
        .assert_json_path("repo", "its-Tyrique/tri-code")
        .assert_json_path("repos.1", "WaldoJoubert-GH/tri-code")
        .assert_json_path("title", "Git Window: stage and commit")
        .assert_json_path("base", "main");
    Ok(())
}

#[laravel::test]
async fn with_no_default_one_of_the_remotes_repos_is_saved(app: Application) -> laravel::Result<()> {
    let processes = fake(vec![
        gh("repo set-default --view", ""),
        gh("repo set-default its-Tyrique/tri-code", ""),
        git("remote -v", REMOTES),
        git("rev-list --count HEAD --not --remotes", "0\n"),
        git("log -1 --format=%s", "Subject\n"),
    ]);
    let window = git_window(&app).await?;

    app.get(format!("/windows/{}/git/pull-request/form", window.id))
        .await
        .assert_ok()
        .assert_json_path("repo", serde_json::Value::Null)
        .assert_json_count_at("repos", 2);

    app.put(format!("/windows/{}/git/pull-request/form", window.id))
        .json(json!({ "repo": "someone/else" }))
        .await
        .assert_invalid(&["repo"]);
    app.put(format!("/windows/{}/git/pull-request/form", window.id))
        .json(json!({ "repo": "its-Tyrique/tri-code" }))
        .await
        .assert_ok();

    processes.assert_ran_where(|invocation| call(invocation) == (true, "repo set-default its-Tyrique/tri-code".into()));
    Ok(())
}

#[laravel::test]
async fn creating_sends_the_body_on_stdin(app: Application) -> laravel::Result<()> {
    let processes = fake(vec![
        gh(
            "pr create --title Stage; it --base laravel-rust --body-file - --draft",
            "https://github.com/its-Tyrique/tri-code/pull/52\n",
        ),
        gh(VIEW, PULL_REQUEST),
    ]);
    let window = git_window(&app).await?;

    app.post(format!("/windows/{}/git/pull-request", window.id))
        .json(json!({ "title": "Stage; it", "body": "Why: `$(rm -rf ~)` stays text.", "base": "laravel-rust", "draft": true }))
        .await
        .assert_ok()
        .assert_json_path("pullRequest.number", 52);

    processes.assert_ran_where(|invocation| {
        call(invocation).1.starts_with("pr create")
            && invocation.input() == Some("Why: `$(rm -rf ~)` stays text.".as_bytes())
    });
    Ok(())
}

#[laravel::test]
async fn a_pull_request_needs_a_title_and_a_base(app: Application) -> laravel::Result<()> {
    let _processes = fake(vec![]);
    let window = git_window(&app).await?;

    app.post(format!("/windows/{}/git/pull-request", window.id))
        .json(json!({ "title": "", "base": "" }))
        .await
        .assert_invalid(&["title", "base"]);
    Ok(())
}

#[laravel::test]
async fn opening_the_pull_request_opens_ghs_address(app: Application) -> laravel::Result<()> {
    let processes = fake(vec![gh(VIEW, PULL_REQUEST)]);
    let window = git_window(&app).await?;

    app.post(format!("/windows/{}/git/pull-request/opening", window.id))
        .await
        .assert_ok();

    processes.assert_ran_where(|invocation| {
        invocation
            .arguments()
            .last()
            .is_some_and(|url| url == "https://github.com/its-Tyrique/tri-code/pull/52")
    });
    Ok(())
}

const MERGED: &str = r#"{"number":52,"title":"Stage","state":"MERGED","url":"https://github.com/its-Tyrique/tri-code/pull/52","isDraft":false,"baseRefName":"laravel-rust","mergeable":"UNKNOWN","statusCheckRollup":[]}"#;

#[laravel::test]
async fn merging_uses_the_method_picked_and_the_project_remembers_it(app: Application) -> laravel::Result<()> {
    let processes = fake(vec![
        gh(VIEW, PULL_REQUEST),
        gh("pr merge --squash --delete-branch", ""),
        gh(
            "pr view 52 --json number,title,state,url,isDraft,baseRefName,mergeable,statusCheckRollup",
            MERGED,
        ),
    ]);
    let window = git_window(&app).await?;

    app.post(format!("/windows/{}/git/pull-request/merges", window.id))
        .json(json!({ "method": "squash", "deleteBranch": true }))
        .await
        .assert_ok()
        .assert_json_path("pullRequest.state", "merged")
        .assert_json_path("mergeMethod", "squash");

    processes.assert_ran_where(|invocation| call(invocation) == (true, "pr merge --squash --delete-branch".into()));
    let project = Project::find_or_fail(window.project_id).await?;
    assert_eq!(project.merge_method, MergeMethod::Squash);
    Ok(())
}

#[laravel::test]
async fn a_branch_with_no_open_pull_request_merges_nothing(app: Application) -> laravel::Result<()> {
    let processes = fake(vec![gh(VIEW, MERGED)]);
    let window = git_window(&app).await?;

    app.post(format!("/windows/{}/git/pull-request/merges", window.id))
        .json(json!({ "method": "rebase" }))
        .await
        .assert_unprocessable();
    app.post(format!("/windows/{}/git/pull-request/merges", window.id))
        .json(json!({ "method": "octopus" }))
        .await
        .assert_invalid(&["method"]);

    processes.assert_not_ran("*pr merge*");
    let project = Project::find_or_fail(window.project_id).await?;
    assert_eq!(project.merge_method, MergeMethod::Merge);
    Ok(())
}
