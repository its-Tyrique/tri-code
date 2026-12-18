use std::process::ExitCode;

use app::services::app_window::AppWindow;
use app::services::page_events::PageEvent;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, DragDropEvent, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    if let Some(info_file) = app::services::terminal_host::requested() {
        app::services::terminal_host::run(&info_file);
        return ExitCode::SUCCESS;
    }
    if app::mcp::bridge::hook_requested() {
        app::mcp::bridge::run_session_hook();
        return ExitCode::SUCCESS;
    }
    if app::mcp::bridge::requested() {
        app::mcp::bridge::run();
        return ExitCode::SUCCESS;
    }

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if app::desktop::is_migrate_request(&arguments) {
        return app::configure().run();
    }

    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.menu(mac_menu).on_menu_event(|app, event| {
        if event.id() == QUIT {
            quit_if_nothing_unsaved(app);
        }
    });

    builder
        .setup(|app| {
            app::desktop::migrate_database()?;
            let server = tauri::async_runtime::block_on(app::desktop::serve(app_window(app.handle())))
                .map_err(|error| error.to_string())?;
            let url = server.bootstrap_url().parse()?;

            let window = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::External(url))
                .title("tri-code")
                .inner_size(1280.0, 800.0)
                .build()?;
            let exit = app.handle().clone();
            server.quitting.set_exit(move || exit.exit(0));
            app.manage(QuitGuard {
                quitting: server.quitting.clone(),
                page_events: server.page_events.clone(),
            });

            let page_events = server.page_events.clone();
            let scale = window.clone();
            let handle = app.handle().clone();
            window.on_window_event(move |event| match event {
                WindowEvent::DragDrop(DragDropEvent::Drop { paths, position }) => {
                    let at = position.to_logical::<f64>(scale.scale_factor().unwrap_or(1.0));
                    page_events.tell(PageEvent::FilesDropped {
                        x: at.x,
                        y: at.y,
                        paths: paths.iter().map(|path| path.to_string_lossy().into_owned()).collect(),
                    });
                }
                // Closing tri-code's only window quits it, so unsaved files are asked about first.
                WindowEvent::CloseRequested { api, .. } if !may_quit(&handle) => api.prevent_close(),
                _ => {}
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("tri-code failed to start");
    ExitCode::SUCCESS
}

const WINDOW: &str = "main";

/// The menu's Quit, our own rather than macOS's: that one ends the app at once, with no chance to
/// ask about unsaved files.
#[cfg(target_os = "macos")]
const QUIT: &str = "quit";

/// What deciding a quit needs, kept on the Tauri app for its event handlers.
struct QuitGuard {
    quitting: laravel::container::Inject<app::services::quitting::Quitting>,
    page_events: laravel::container::Inject<app::services::page_events::PageEvents>,
}

/// Whether tri-code may quit now. With unsaved files in an Editor Window it may not: the page is
/// asked about them, brought in front to ask, and quits or cancels itself.
fn may_quit(app: &AppHandle) -> bool {
    let Some(guard) = app.try_state::<QuitGuard>() else {
        return true;
    };
    if guard.quitting.may_quit(&guard.page_events) {
        return true;
    }
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    false
}

#[cfg(target_os = "macos")]
fn quit_if_nothing_unsaved(app: &AppHandle) {
    if may_quit(app) {
        app.exit(0);
    }
}

/// On macOS, agent notices reach the user through Notification Centre while tri-code is in the
/// background. Elsewhere they stay toasts.
fn app_window(app: &AppHandle) -> AppWindow {
    #[cfg(target_os = "macos")]
    {
        // An unbundled dev build has no bundle of its own to post as, so it posts as Terminal, as Tauri's plugin does...
        let bundle = if tauri::is_dev() {
            "com.apple.Terminal"
        } else {
            &app.config().identifier
        };
        if let Err(error) = mac_notification_sys::set_application(bundle) {
            tracing::warn!(%error, "notifications will post as another app");
        }
        AppWindow::new(std::sync::Arc::new(mac_shell::MacShell { app: app.clone() }))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        AppWindow::none()
    }
}

#[cfg(target_os = "macos")]
mod mac_shell {
    use app::services::app_window::Shell;
    use mac_notification_sys::{Notification, NotificationResponse};
    use tauri::{AppHandle, Manager};
    use tokio::sync::oneshot;

    use super::WINDOW;

    pub struct MacShell {
        pub app: AppHandle,
    }

    impl Shell for MacShell {
        fn is_in_front(&self) -> bool {
            self.app
                .get_webview_window(WINDOW)
                .and_then(|window| window.is_focused().ok())
                .unwrap_or(false)
        }

        fn notify(&self, title: &str, message: &str) -> oneshot::Receiver<()> {
            let (clicked, heard) = oneshot::channel();
            let (title, message) = (title.to_owned(), message.to_owned());
            // Waiting for the click blocks until the user clicks or dismisses it...
            std::thread::spawn(move || {
                match Notification::new()
                    .title(&title)
                    .message(&message)
                    .wait_for_click(true)
                    .send()
                {
                    Ok(NotificationResponse::Click) => {
                        let _ = clicked.send(());
                    }
                    Ok(_) => {}
                    Err(error) => tracing::warn!(%error, "could not show a notification"),
                }
            });
            heard
        }

        fn bring_forward(&self) {
            if let Some(window) = self.app.get_webview_window(WINDOW) {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }
    }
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
                    &MenuItem::with_id(
                        app,
                        QUIT,
                        format!("Quit {}", app.package_info().name),
                        true,
                        Some("CmdOrCtrl+Q"),
                    )?,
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
            // macOS sends Fn+F and ⌃⌘F to the Enter Full Screen item: without it they do nothing...
            &Submenu::with_items(
                app,
                "Window",
                true,
                &[
                    &PredefinedMenuItem::minimize(app, None)?,
                    &PredefinedMenuItem::maximize(app, None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::fullscreen(app, None)?,
                ],
            )?,
        ],
    )
}
