use laravel::prelude::*;

use crate::http::handlers::{environments, workspace};

pub fn routes(route: &mut Router) {
    route.get("/", workspace::show);
    route.patch("/environments/{environment}", environments::update);

    route.fallback(async || laravel::abort(404));
}
