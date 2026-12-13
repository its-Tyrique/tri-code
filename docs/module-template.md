# Module template

A feature is a **module**: one concept from `GLOSSARY.md` (a Project, a Window, an Environment), laid out the same way in every layer. Phase 2 ports the old app one module at a time by copying this shape. The worked example is **Windows**, the most recent module; read its files beside this list.

Work the layers in this order, so each one can be gated before the next is written.

## 1. Migration

`database/migrations/<YYYY_MM_DD_HHMMSS>_create_<table>_table.rs`: `migrate(tx)` with `tx.schema().create(...)` for a new table, or `alter` for an existing one. Migrations are picked up by the `migrations!` macro in `src/app.rs`.

- Foreign keys: `table.foreign_id("project_id").constrained().cascade_on_delete()`.
- Index the columns the module's queries filter and order by.
- A comment says why a column exists when its meaning isn't in its name.
- Tables and columns are snake_case, tables plural.

Example: `database/migrations/2026_12_10_000000_create_windows_table.rs`.

## 2. Model

`src/models/<concept>.rs`: a `#[model]` struct named for the concept, with `#[serde(rename_all = "camelCase")]` so the page receives camelCase props. Re-export it from `src/models/mod.rs`.

- Relations are `#[belongs_to]` fields.
- Queries the module needs are associated functions on the model (`Window::on_workspace`), not handler code.
- Pure rules about the concept (which Window gets focus next) are methods here too, so a test can call them without HTTP.
- A factory is added when tests need to build the model often; `UserFactory` in `src/models/user.rs` is the shape.

Example: `src/models/window.rs`.

## 3. Handler

`src/http/handlers/<resources>.rs`: a resource with the standard actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`), only the ones the module needs. Register the module in `src/http/handlers/mod.rs`.

- Input structs are `#[laravel::input]` with `#[validate(...)]`, and `#[laravel::input(fills = Model)]` for a PATCH. A custom rule is a `ValidationRule` next to the input that uses it (`KnownCommand`).
- Visits answer with `Redirect::back()`, so the page keeps its state.
- Services come in through `Inject<T>` (`Terminals`); the handler never builds one.
- A verb that doesn't fit a resource becomes its own sub-resource module, as `environment_checks` (Retry) and `open_project` do. Don't add a custom verb to an existing handler.

Example: `src/http/handlers/windows.rs`.

## 4. Route

One line per action in `src/routes/web.rs`, with the resource's parameter as `{window}` so the handler receives the model.

```rust
route.post("/projects/{project}/windows", windows::store);
route.patch("/windows/{window}", windows::update);
route.delete("/windows/{window}", windows::destroy);
```

## 5. Page and components

- A whole page is `resources/js/pages/<Name>.svelte`, with props typed in the page. Its props come from `inertia::render` in the handler that serves it.
- A piece shared by pages is `resources/js/components/<Name>.svelte`.
- Each change is a visit: `router.post`, `router.patch` or `router.delete` in `resources/js/lib/<concept>.ts`, with `preserveState` and `preserveScroll` (see `lib/windows.ts`). Each function there is named for the user's action.
- Pure logic the page depends on (neighbour lookup, tiling) lives in `resources/js/lib/*.ts` with a `*.test.ts` beside it.
- Types shared by pages go in `resources/js/types/`.
- Runes hold only what a reload may lose: focus, hover, a drag in progress. Never copy a prop into a store.

Example: `resources/js/lib/windows.ts`, `resources/js/pages/Workspace.svelte`.

## 6. Glossary

A new concept's name goes into `GLOSSARY.md` in the same change, with its `_Avoid_` words. Code, routes, props, tests and UI text then use that one word.

## 7. Tests

`tests/<concept>.rs`: HTTP feature tests through `app.get`, `app.post`, `app.patch` and `app.delete`, with `.from("/")` on writes and `.assert_redirect_back()` on visits. Helpers the tests share go in `tests/support/mod.rs`.

- A subsystem the module reaches (the Terminal Host) is swapped for a fake or a served stand-in with `app.swap(...)` in a helper, so no test starts a real process it doesn't own. A test of a process we own runs the real one (`tests/terminal_host.rs`).
- Name each test as a sentence about behaviour: `a_terminal_outlives_its_app_and_comes_back_with_its_output`.
- A behaviour change comes with a test that fails without it.

Example: `tests/windows.rs`.

## 8. Gates, and the window

The gates in `AGENTS.md` (fmt, clippy, cargo test, `bun run check`, `bun run types:check`, `bun run build`, `bun test resources/js`) must be green. A module that shows on screen also needs the design step in `DESIGN.md` and a look in the window with `bun run desktop`. Done means seen working.

## Agent Tools

An Agent Tool (`GLOSSARY.md`) is not a page, so it skips layers 3 to 5. ADR 0003 explains the layout.

- **Tool:** `src/mcp/tools/<tool>.rs`, named for the tool (`list_windows.rs`). It holds:
  - an `Input` struct, `#[derive(Deserialize)]`, parsed with `tools::input`, so bad arguments come back to the agent as a failed result;
  - `spec()`: the tool's name, description, `inputSchema`, and `annotations` with `readOnlyHint` or `destructiveHint`;
  - `handle(caller: &Window, input: Input)`, which acts only within `caller`'s Project and answers the text the agent reads.
- **Register** it in `src/mcp/tools/mod.rs`: its spec in `specs()`, its name in `call`'s match.
- **State** an agent needs kept (who opened a Window, a session id to resume) is a model, as in layers 1 and 2.
- **Tests:** `tests/mcp.rs` style. Take a `WindowToken::for_window`, then `app.post("/mcp").token(&token).json(...)` with a `tools/call`. Cover the tool's answer, and a Window of another Project it must not reach.
