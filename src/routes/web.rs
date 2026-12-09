use laravel::prelude::*;

use crate::http::handlers::{environments, open_project, workspace};

pub fn routes(route: &mut Router) {
    route.get("/", workspace::show);
    route.patch("/environments/{environment}", environments::update);
    route.put("/open-project", open_project::update);

    route.fallback(async || laravel::abort(404));
}
