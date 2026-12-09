use laravel::prelude::*;

use crate::http::handlers::{environment_checks, environments, workspace};

pub fn routes(route: &mut Router) {
    route.get("/", workspace::show);
    route.post("/environments", environments::store);
    route.patch("/environments/{environment}", environments::update);
    route.post("/environments/{environment}/check", environment_checks::store);

    route.fallback(async || laravel::abort(404));
}
