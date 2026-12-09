use laravel::prelude::*;

use crate::http::handlers::terminal_sockets;

pub fn routes(route: &mut Router) {
    route.get("/projects/{project}/terminal", terminal_sockets::show);
}
