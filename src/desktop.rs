use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::header::{COOKIE, HOST, SET_COOKIE};
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Redirect, Response};
use tokio::net::TcpListener;

use crate::services::agent_listener::AgentListener;
use crate::services::app_window::AppWindow;

const BOOTSTRAP_PATH: &str = "/__desktop/bootstrap";
const COOKIE_NAME: &str = "tri_desktop";

/// The app served on a loopback port that only the window holding this launch's token may use.
pub struct Server {
    pub address: SocketAddr,
    token: String,
    /// How the window's own events, such as a file drop, reach the page.
    pub page_events: laravel::container::Inject<crate::services::page_events::PageEvents>,
    /// Whether the user may quit now, or the page must first ask about unsaved files.
    pub quitting: laravel::container::Inject<crate::services::quitting::Quitting>,
}

impl Server {
    pub fn bootstrap_url(&self) -> String {
        format!("http://{}{BOOTSTRAP_PATH}?token={}", self.address, self.token)
    }
}

/// The one console command the desktop binary runs, as `<desktop> migrate --force`: what it runs
/// on itself at launch. Any other arguments start the app.
pub const MIGRATE: [&str; 2] = ["migrate", "--force"];

/// Whether this launch is the desktop app migrating its own database.
pub fn is_migrate_request(arguments: &[String]) -> bool {
    arguments.len() == MIGRATE.len() && arguments.iter().zip(MIGRATE).all(|(given, wanted)| given == wanted)
}

/// Brings the database up to date before the app serves from it, so a migration added since the last
/// launch never meets code that needs its columns. It runs this executable's own `migrate`, as a
/// deployment runs the compiled binary's.
pub fn migrate_database() -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let output = std::process::Command::new(executable)
        .args(MIGRATE)
        .output()
        .map_err(|error| format!("could not run migrate: {error}"))?;
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if !output.status.success() {
        return Err(format!("the database could not be migrated:\n{said}"));
    }
    tracing::info!(output = %said.trim(), "migrated the database");
    Ok(())
}

pub async fn serve(app_window: AppWindow) -> laravel::Result<Server> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let token = random_token()?;
    // Without a port agents can't reach the app, but everything else still works...
    let agent_listener = match crate::services::agent_listener::bind().await {
        Ok(listener) => Some(listener),
        Err(error) => {
            tracing::warn!(%error, "no port for the agent listener");
            None
        }
    };
    let agent_url = match &agent_listener {
        Some(listener) => Some(format!("http://{}", listener.local_addr()?)),
        None => None,
    };

    let app = crate::configure()
        .with_services(move |app| {
            app.instance(AgentListener { url: agent_url.clone() });
            app.instance(app_window.clone());
        })
        .booted(async |app| {
            // Only the desktop app reaps: tests and commands must never reach the user's Terminal Host.
            let terminals = app.resolve::<crate::services::terminals::Terminals>().await?;
            match crate::services::terminals::reap_orphans(&terminals).await {
                Ok(ended) if !ended.is_empty() => tracing::info!(?ended, "ended Terminals with no Window"),
                Ok(_) => {}
                Err(error) => tracing::warn!(%error, "could not end Terminals with no Window"),
            }

            Ok(())
        })
        .create();
    app.boot().await?;
    let page_events = app.resolve::<crate::services::page_events::PageEvents>().await;
    let quitting = app.resolve::<crate::services::quitting::Quitting>().await;

    let guard = Arc::new(Guard {
        host: address.to_string(),
        token: token.clone(),
    });
    let router = app.into_router();
    if let Some(listener) = agent_listener {
        crate::services::agent_listener::serve(listener, router.clone())?;
    }
    let router = router.layer(middleware::from_fn_with_state(guard, check));

    tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, router).await {
            tracing::error!(%error, "the desktop server stopped");
        }
    });

    Ok(Server {
        address,
        token,
        page_events,
        quitting,
    })
}

struct Guard {
    host: String,
    token: String,
}

async fn check(State(guard): State<Arc<Guard>>, request: Request, next: Next) -> Response {
    // A Host check stops DNS rebinding: another site's name resolving to our port...
    if request.headers().get(HOST).and_then(|host| host.to_str().ok()) != Some(guard.host.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }

    if request.uri().path() == BOOTSTRAP_PATH {
        return bootstrap(&guard, &request);
    }

    if !has_cookie(&request, &guard.token) {
        return StatusCode::FORBIDDEN.into_response();
    }

    next.run(request).await
}

fn bootstrap(guard: &Guard, request: &Request) -> Response {
    let offered = request.uri().query().and_then(|query| query.strip_prefix("token="));
    if offered != Some(guard.token.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }

    let cookie = format!("{COOKIE_NAME}={}; Path=/; HttpOnly; SameSite=Strict", guard.token);
    let mut response = Redirect::to("/").into_response();
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        response.headers_mut().insert(SET_COOKIE, value);
    }

    response
}

fn has_cookie(request: &Request, token: &str) -> bool {
    request
        .headers()
        .get_all(COOKIE)
        .iter()
        .filter_map(|header| header.to_str().ok())
        .flat_map(|header| header.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .any(|(name, value)| name == COOKIE_NAME && value == token)
}

/// 32 random bytes as hex: the shape of every secret the app hands out.
pub fn random_token() -> laravel::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(std::io::Error::from)?;

    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod migrate_tests {
    use super::*;

    #[test]
    fn only_migrate_force_is_taken_as_a_command() {
        let arguments = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>();
        assert!(is_migrate_request(&arguments(&["migrate", "--force"])));
        assert!(!is_migrate_request(&arguments(&["migrate:fresh", "--force"])));
        assert!(!is_migrate_request(&arguments(&["migrate"])));
        assert!(!is_migrate_request(&arguments(&[])));
    }
}
