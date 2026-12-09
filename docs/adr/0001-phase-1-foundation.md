# Phase 1 foundation: server-owned state and a terminal host

tri-code is rewritten from Tauri + SolidJS to Laravel for Rust with Inertia + Svelte 5 in a Tauri window, for a conventional, reviewable structure. Decided with the user on 2026-12-09:

- **Environments and Projects are SQLite models**, served to pages as Inertia props, instead of the old `state.json`. The framework's migrations, models and feature tests then cover them.
- **The Canvas layout is server-owned**: stored in SQLite and changed through Inertia visits. Svelte runes hold only transient UI (focus, drag). One source of truth, at the cost of a round trip per layout change.
- **Terminals outlive the app from the start**: a Terminal Host process owns every PTY. Unlike the old app's ptyd, which multiplexed every terminal over one connection, each Attach is its own loopback TCP connection keyed by Terminal Key, so a Window's WebSocket relays to exactly one connection.
- **Our own Tauri wiring** (`src/desktop.rs`), not the community `laravel-rust-tauri` crate: the code is small and we prefer owning it to depending on it.

## Consequences

- Pages never use Tauri IPC; the loopback server is guarded by a per-launch token cookie and an exact Host check, and WebSockets check Origin.
- The `laravel` CLI refuses a project with two binaries (`src/bin/desktop.rs`), so app commands run as `cargo run -- <command>`.
- Not yet ported from ptyd: Windows support (running the host from a copied exe, killing process trees) and agent status reports (OSC 7501).
