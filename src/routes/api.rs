use laravel::prelude::*;

use crate::http::handlers::{page_event_sockets, terminal_sockets};

pub fn routes(route: &mut Router) {
    route.get("/windows/{window}/terminal", terminal_sockets::show);
    route.get("/events", page_event_sockets::show);
}
