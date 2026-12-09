use laravel::prelude::*;

use crate::http::handlers::{environment_folders, projects};
use crate::http::handlers::{environments, workspace};

pub fn routes(route: &mut Router) {
    route.get("/", workspace::show);
    route.patch("/environments/{environment}", environments::update);
    route.get("/environments/{environment}/folders", environment_folders::index);
    route.post("/projects", projects::store);

    route.fallback(async || laravel::abort(404));
}
