use laravel::prelude::*;

use crate::http::handlers::{environment_folders, environments, open_project, projects, workspace};

pub fn routes(route: &mut Router) {
    route.get("/", workspace::show);
    route.patch("/environments/{environment}", environments::update);
    route.put("/open-project", open_project::update);
    route.get("/environments/{environment}/folders", environment_folders::index);
    route.post("/projects", projects::store);

    route.fallback(async || laravel::abort(404));
}
