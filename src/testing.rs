use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}

/// A Terminal Host served in this process, and a client that finds it through its own info file, so
/// a test never launches, or reaches, the host the app runs with.
pub fn terminal_host() -> crate::services::terminals::Terminals {
    let info = crate::services::terminal_host::serve().expect("the host starts");
    let folder = std::env::temp_dir().join(format!("tri-code-host-{}-{}", std::process::id(), info.port));
    std::fs::create_dir_all(&folder).expect("the info folder is made");
    let info_file = folder.join("terminal-host.json");
    std::fs::write(&info_file, serde_json::to_vec(&info).expect("the info serializes")).expect("the info is written");

    // Never launched: the host is already there.
    crate::services::terminals::Terminals::new(info_file, std::path::PathBuf::from("/nonexistent"))
}
