//! The desktop binary migrates its own database at launch by running itself as `migrate --force`.

use std::process::Command;

/// Runs the desktop binary's migrate on `database`: whether it succeeded, and all it said (the
/// console reports on stderr).
fn migrate(database: &std::path::Path) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_desktop"))
        .args(app::desktop::MIGRATE)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("DATABASE_URL", format!("sqlite://{}?mode=rwc", database.display()))
        .output()
        .unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.success(), said)
}

#[test]
fn the_desktop_binary_runs_pending_migrations_once_and_then_has_none() {
    let folder = std::env::temp_dir().join(format!("tri-code-desktop-migrate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let database = folder.join("database.sqlite");

    let (is_migrated, said) = migrate(&database);
    assert!(is_migrated, "{said}");
    assert!(said.contains("add_agent_fork_to_windows_table"), "{said}");

    let (is_migrated, said) = migrate(&database);
    assert!(is_migrated, "{said}");
    assert!(said.contains("No pending migrations"), "{said}");
}
