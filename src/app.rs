use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use laravel::http::middleware::{ConvertEmptyStringsToNull, TrimStrings};

use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::routes;
use crate::services::agent_listener::AgentListener;
use crate::services::app_window::AppWindow;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_services(|app| {
            app.instance(AgentListener::none());
            app.instance(AppWindow::none());
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .routes(routes::ai::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            // A file's contents saved from the Editor Window are kept to the byte: a trailing newline
            // trimmed, or an emptied file turned into null, would change the file.
            middleware.replace(TrimStrings::except([SAVED_CONTENTS]));
            middleware.replace(ConvertEmptyStringsToNull::except([SAVED_CONTENTS]));
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

/// The one input field the default middleware leave as sent: an Editor Window save's file contents.
pub const SAVED_CONTENTS: &str = "contents";

pub fn create() -> Application {
    configure().create()
}
