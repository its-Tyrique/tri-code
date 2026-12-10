use laravel::prelude::*;

use crate::http::handlers::{
    environment_checks, environment_folders, environments, git_status, open_project, projects, settings, windows,
    workspace,
};

pub fn routes(route: &mut Router) {
    route.get("/", workspace::show);
    route.post("/environments", environments::store);
    route.patch("/environments/{environment}", environments::update);
    route.delete("/environments/{environment}", environments::destroy);
    route.put("/open-project", open_project::update);
    route.get("/environments/{environment}/folders", environment_folders::index);
    route.patch("/settings", settings::update);
    route.post("/projects", projects::store);
    route.patch("/projects/{project}", projects::update);
    route.delete("/projects/{project}", projects::destroy);
    route.post("/environments/{environment}/check", environment_checks::store);
    route.post("/projects/{project}/windows", windows::store);
    route.get("/windows/{window}/git", git_status::show);
    route.get("/projects/{project}/git", git_status::project);
    route.patch("/windows/{window}", windows::update);
    route.delete("/windows/{window}", windows::destroy);

    route.fallback(async || laravel::abort(404));
}
