use tauri::menu::{Menu, PredefinedMenuItem, Submenu};
use tauri::{WebviewUrl, WebviewWindowBuilder};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    if let Some(info_file) = app::services::terminal_host::requested() {
        app::services::terminal_host::run(&info_file);
        return;
    }
    if app::mcp::bridge::hook_requested() {
        app::mcp::bridge::run_session_hook();
        return;
    }
    if app::mcp::bridge::requested() {
        app::mcp::bridge::run();
        return;
    }

    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.menu(mac_menu);

    builder
        .setup(|app| {
            let server = tauri::async_runtime::block_on(app::desktop::serve()).map_err(|error| error.to_string())?;
            let url = server.bootstrap_url().parse()?;

            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("tri-code")
                .inner_size(1280.0, 800.0)
                .build()?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("tri-code failed to start");
}

/// The macOS menu bar: About, Quit and the Edit items that copy and paste in the webview. It
/// replaces Tauri's default, whose Close Window (⌘W) would take that key from closing a Window.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn mac_menu(app: &tauri::AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    Menu::with_items(
        app,
        &[
            &Submenu::with_items(
                app,
                &app.package_info().name,
                true,
                &[
                    &PredefinedMenuItem::about(app, None, None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::quit(app, None)?,
                ],
            )?,
            &Submenu::with_items(
                app,
                "Edit",
                true,
                &[
                    &PredefinedMenuItem::undo(app, None)?,
                    &PredefinedMenuItem::redo(app, None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::cut(app, None)?,
                    &PredefinedMenuItem::copy(app, None)?,
                    &PredefinedMenuItem::paste(app, None)?,
                    &PredefinedMenuItem::select_all(app, None)?,
                ],
            )?,
        ],
    )
}
