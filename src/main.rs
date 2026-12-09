use std::process::ExitCode;

// mimalloc handles a server's many small, short-lived allocations across threads faster than the system allocator...
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    if let Some(info_file) = app::services::terminal_host::requested() {
        app::services::terminal_host::run(&info_file);
        return ExitCode::SUCCESS;
    }

    app::configure().run()
}
