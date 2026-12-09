use tauri::{WebviewUrl, WebviewWindowBuilder};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    if let Some(info_file) = app::services::terminal_host::requested() {
        app::services::terminal_host::run(&info_file);
        return;
    }

    tauri::Builder::default()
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
