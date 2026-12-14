# tri-code

A desktop agent development environment: a Laravel for Rust application with an Inertia + Svelte 5 + TypeScript + Tailwind frontend, shown in a Tauri window. It is a rewrite of the Tauri + SolidJS app on `main`, which stays the reference for porting a feature (`CONTEXT.md`, `docs/adr/`, `src-tauri/src/`, `src/modules/` there).

The desktop binary (`src/bin/desktop.rs`) serves the app on a random loopback port and opens a window on it. `src/desktop.rs` guards that port: requests need the per-launch token cookie and the exact `127.0.0.1:<port>` Host. Pages talk to the app over HTTP and WebSockets, not Tauri IPC.

## Every task

- **Look it up, don't guess it.** The Laravel for Rust API comes from the installed crate's docs, found by the `writing-laravel-rust-apps` skill; the app's own state from the commands under [Looking things up](#looking-things-up).
- **Write to [CODING_STANDARDS.md](CODING_STANDARDS.md).** It is the rule set the `code-review` skill applies to every diff; read it before writing code.
- **Draw to [DESIGN.md](DESIGN.md)** before touching anything that shows: its tokens and parts, and its design step for a new screen.
- **Speak the [glossary](GLOSSARY.md).** Code, tests and UI text use its terms. A decision that is hard to reverse goes in `docs/adr/` (the `domain-modeling` skill writes both).
- **Done means seen working.** All gates green (below), plus a test that exercises the change. A visible change also needs eyes on the window: launch it with `bun run desktop` and ask the user to check what you can't see.

## Project layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (including `HandleInertiaRequests`).
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` — SQL migrations.
- `src/desktop.rs` — The loopback server and its token guard; `src/bin/desktop.rs` — the Tauri entry point.
- `src/services/` — Long-lived services. `terminal_host` is the background process that owns every PTY, so terminals outlive the app (the app's own executable run with `--terminal-host`); `terminals` is the app's client for it, attaching to a terminal by key; `execution` runs a program, or starts a Window's shell, on an Environment, locally or over ssh, and is the only place that knows how ssh is reached.
- `resources/js/pages/` — Inertia Svelte page components; `resources/js/components/` — shared Svelte components.
- `tauri.conf.json`, `capabilities/`, `icons/` — Tauri configuration.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).
- [docs/module-template.md](docs/module-template.md) — How one feature is laid out across migration, model, handler, route, Svelte page and tests. Write a new module to it.

## Commands

The package manager is bun (`bun install`, `bun.lock`); a `package-lock.json` doesn't belong here.

- Run the desktop app: `bun run desktop` (run `bun run dev:vite` beside it for hot reload, or `bun run build` once). Its logs go to that command's stderr.
- App commands: `cargo run -q -- <command>`. The `laravel` CLI refuses this project because it has two binaries.
- Gates, all green before a change is done:
  - `cargo fmt`, `cargo clippy --all-targets`, `cargo test` (filter by name: `cargo test terminal`)
  - `bun run check` (`vp` for `.ts`, then ESLint and Prettier for `.svelte`, which `vp` skips; fix with `bun run check:fix`, and keep `.prettierrc.json` in step with `fmt` in `vite.config.ts`)
  - `bun run types:check` (`tsc`, then `svelte-check`)
  - `bun run build`
  - `bun test resources/js` (`bun run test`): unit tests for the pure `.ts` modules, beside them as `*.test.ts`

## Looking things up

What Laravel Boost gives a PHP app, this app gets from the framework's own tools:

- Framework docs for the installed version: the `writing-laravel-rust-apps` skill.
- Routes: `cargo run -q -- route:list`. Migrations: `cargo run -q -- migrate:status`; the desktop app runs pending ones at launch (it runs itself as `desktop migrate --force`), and `cargo run -q -- migrate` runs them by hand.
- Database: `sqlite3 storage/app/database.sqlite` (`.schema` for the tables).
- The running terminal host: `storage/app/terminal-host.json` holds its port; `pgrep -fl terminal-host` finds it.

## Skills

The Laravel skills live in `.agents/skills/` and are linked into `.claude/skills/`. `inertia-frontend` shows React; write the same pages in Svelte 5 (`@inertiajs/svelte`, runes).

Feature work follows the flow: `grilling` → `to-spec` → `to-tickets` → `implement` → `code-review`. Specs and tickets go to the issue tracker as [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md) describes.
