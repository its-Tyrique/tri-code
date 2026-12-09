use laravel::prelude::*;

use crate::http::handlers::terminal_sockets;

pub fn routes(route: &mut Router) {
    route.get("/terminal", terminal_sockets::show);
}
