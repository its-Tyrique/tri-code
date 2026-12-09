# Coding standards

Rules a **review** applies, to every file in the diff. Write code to them; the `code-review` skill judges it by them afterwards.

Style belongs to the tools, so review attention goes to judgement.

## Tools first

These gates own formatting, lint and types. A finding one of them would catch goes back as "run the gate", never as a review comment. A change is ready only when all of them are green:

- Rust: `cargo fmt`, `cargo clippy --all-targets` (no warnings), `cargo test`.
- `.ts`: Vite Plus (`bun run check`), which also runs ESLint and Prettier on `.svelte`, since `vp` skips Svelte.
- Types: `bun run types:check` (`tsc`, then `svelte-check`).
- Unit tests: `bun test resources/js` for the pure `.ts` modules.

## Structure

### The framework's shape, not our own

Laravel for Rust has a place for handlers, models, migrations, config, events and console commands (see `AGENTS.md`'s layout). New code goes in that place. A new top-level folder, or a pattern the framework docs don't show, needs a reason in the review, and usually an ADR.

The API comes from the installed crate's docs (the `writing-laravel-rust-apps` skill finds them), never from memory of PHP Laravel or another Rust framework. A call the docs don't show is a finding.

### Handlers are resources

A handler module is a resource with the standard actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). A verb that doesn't fit becomes its own sub-resource module, as `terminal_sockets` is beside a future `terminals` resource. A custom verb function added to an existing handler is a finding.

### Shallow and direct

Plain functions and the container. A repository, trait or wrapper with one implementation and no test fake is speculative structure; inline it. A service belongs in the container only when it holds configuration, a client or shared state (`Terminals` holds the host's address and a launch lock).

### A module owns one domain concept

Named by the glossary, holding that concept's model, factory and policy together. A file that grows a second concept splits along the concept, not by layer.

## State

### The server owns the state

Projects, environments and the canvas layout live in SQLite and reach Svelte as Inertia props; a change goes back through an Inertia visit. Svelte runes hold only what is gone on reload anyway: focus, hover, a drag in progress. A store that keeps its own copy of a prop is two sources of truth, and a finding.

### Pages speak HTTP

The window talks to the app over HTTP and WebSockets, never Tauri IPC (`invoke`). Anything the desktop shell must do goes through a route like everything else, behind the desktop guard.

### Terminals live in the host

A PTY is opened only by `terminal_host`; the app reaches one through `Terminals::attach` by its key. Closing a socket detaches. Ending a terminal is an explicit kill.

## Naming

### One concept, one word: the glossary's

Where `GLOSSARY.md` names a concept, that name is used in code, routes, props, tests and UI text. A locally nicer synonym is how two vocabularies start. A new term goes into the glossary in the same change; say so in review.

### A name carries meaning

Descriptive enough that the reader needs no surrounding code: `project_count`, not `count2` or `data`. Number matches contents: `project` is one, `projects` is a collection.

### Booleans read as a question

`is_attached`, `has_token`, `started`. Svelte follows the same rule in camelCase: `isOpen`.

### Each language's own case

Rust is snake_case with PascalCase types. TypeScript is camelCase with PascalCase components (`Terminal.svelte`). Inertia prop keys are camelCase, so Svelte reads them without renaming. SQL tables and columns are snake_case and plural tables (`projects`).

## Comments and errors

### Comments say why

A comment earns its place by stating a reason the code can't: a constraint, a security property, a platform quirk. ("Browsers don't apply CORS to WebSockets, so...") A comment that narrates the next line is a finding.

### Errors are values

Fallible code returns `laravel::Result` or `io::Result` and uses `?`. `unwrap` and `expect` are for tests and for startup that cannot continue. An ignored `Result` (`let _ =`) is fine only where losing it is the intent, such as writing to a socket that may already be closed.

## Tests

### Behaviour through the front door

HTTP feature tests (`app.get`, `app.post`) with subsystem fakes, and direct tests for a service's public API (as `tests/terminal_host.rs` does). Test names state the behaviour as a sentence: `a_terminal_outlives_its_app_and_comes_back_with_its_output`. A change in behaviour comes with a test that fails without it.

### Real processes stay real

A test of the terminal host runs a real PTY and a real shell. A mock of something we own and can run fast is a finding.

## Desktop security

The loopback port is reachable by every local process and every website's JavaScript. Every route sits behind the desktop guard (token cookie and exact Host), and every WebSocket checks Origin before upgrading. The terminal host takes its token from a file only this user can read. A change that weakens one of these needs an ADR.

## Review checklist

- [ ] All gates green: fmt, clippy, tests, `bun run check`, `bun run types:check`
- [ ] Framework API matches the installed docs; new code sits where the framework puts it
- [ ] Handlers are resources; no custom verbs on an existing handler
- [ ] No speculative layers: one implementation means no trait or wrapper
- [ ] Server-owned state: no Svelte store duplicating a prop; no Tauri IPC
- [ ] Vocabulary matches `GLOSSARY.md`; new terms added to it
- [ ] Names descriptive; booleans read as questions; number matches contents
- [ ] Comments state a why, never narrate
- [ ] Fallible code returns a `Result`; no `unwrap` outside tests and startup
- [ ] Changed behaviour has a test that fails without the change
- [ ] Desktop guard, Origin check and host token untouched, or an ADR says why
