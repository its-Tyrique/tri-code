use laravel::prelude::*;

use crate::http::handlers::{
    agent_registrations, editor_files, editor_folders, editor_states, environment_checks, environment_folders,
    environments, git_commits, git_diffs, git_discards, git_fetches, git_operations, git_pull_request_forms,
    git_pull_request_merges, git_pull_request_openings, git_pull_requests, git_pulls, git_pushes, git_remotes,
    git_staged_files, git_status, open_project, project_logos, project_worktree_finishes, project_worktree_forms,
    project_worktree_scans, project_worktrees, projects, quits, settings, windows, workspace,
};

pub fn routes(route: &mut Router) {
    route.get("/", workspace::show);
    route.post("/environments", environments::store);
    route.patch("/environments/{environment}", environments::update);
    route.delete("/environments/{environment}", environments::destroy);
    route.put("/open-project", open_project::update);
    route.get("/environments/{environment}/folders", environment_folders::index);
    route.patch("/settings", settings::update);
    route.get("/agent-registrations", agent_registrations::index);
    route.post("/agent-registrations", agent_registrations::store);
    route.post("/projects", projects::store);
    route.patch("/projects/{project}", projects::update);
    route.delete("/projects/{project}", projects::destroy);
    route.post("/environments/{environment}/check", environment_checks::store);
    route.post("/projects/{project}/windows", windows::store);
    route.get("/windows/{window}/git", git_status::show);
    route.post("/windows/{window}/git/staged", git_staged_files::store);
    route.delete("/windows/{window}/git/staged", git_staged_files::destroy);
    route.post("/windows/{window}/git/commits", git_commits::store);
    route.get("/windows/{window}/git/diff", git_diffs::show);
    route.post("/windows/{window}/git/discards", git_discards::store);
    route.delete("/windows/{window}/git/discards", git_discards::destroy);
    route.get("/windows/{window}/git/remotes", git_remotes::index);
    route.post("/windows/{window}/git/pushes", git_pushes::store);
    route.post("/windows/{window}/git/pulls", git_pulls::store);
    route.post("/windows/{window}/git/fetches", git_fetches::store);
    route.patch("/windows/{window}/git/operation", git_operations::update);
    route.delete("/windows/{window}/git/operation", git_operations::destroy);
    route.get("/windows/{window}/git/pull-request", git_pull_requests::show);
    route.post("/windows/{window}/git/pull-request", git_pull_requests::store);
    route.post(
        "/windows/{window}/git/pull-request/opening",
        git_pull_request_openings::store,
    );
    route.post(
        "/windows/{window}/git/pull-request/merges",
        git_pull_request_merges::store,
    );
    route.get("/windows/{window}/git/pull-request/form", git_pull_request_forms::show);
    route.put(
        "/windows/{window}/git/pull-request/form",
        git_pull_request_forms::update,
    );
    route.get("/windows/{window}/folders", editor_folders::index);
    route.get("/windows/{window}/file", editor_files::show);
    route.put("/windows/{window}/file", editor_files::update);
    route.put("/windows/{window}/editor-state", editor_states::update);
    // Quitting with unsaved files: the page says whether it has any, then answers the quit it is asked about.
    route.put("/unsaved-files", quits::unsaved);
    route.post("/quit", quits::store);
    route.delete("/quit", quits::destroy);
    route.get("/projects/{project}/git", git_status::project);
    route.get("/projects/{project}/logos", project_logos::index);
    route.get("/projects/{project}/logo", project_logos::show);
    route.post("/projects/{project}/worktree-scans", project_worktree_scans::store);
    route.get("/projects/{project}/worktree-form", project_worktree_forms::show);
    route.post("/projects/{project}/worktrees", project_worktrees::store);
    route.get("/projects/{project}/finish", project_worktree_finishes::show);
    route.post("/projects/{project}/finish", project_worktree_finishes::store);
    route.patch("/windows/{window}", windows::update);
    route.delete("/windows/{window}", windows::destroy);

    route.fallback(async || laravel::abort(404));
}
