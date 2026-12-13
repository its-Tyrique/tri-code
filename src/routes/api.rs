use laravel::prelude::*;

use crate::http::handlers::{canvas_sockets, terminal_sockets};

pub fn routes(route: &mut Router) {
    route.get("/windows/{window}/terminal", terminal_sockets::show);
    route.get("/canvas", canvas_sockets::show);
}
