# The server owns Windows and tells the page over its own WebSocket

The Window act tools (`open_window`, `send`, `close_window`) change the Canvas from outside the page. On `main` the Rust side asked the webview to open a Window and waited for its reply, so an agent couldn't open one with no page open, and the reply raced a timeout. Decided with the user on 2026-12-13 (ticket "Window act tools"):

- **The server opens and closes Windows itself**, as `src/actions/windows.rs`, which the Canvas's own handlers use too. `open_window` also starts the Window's Terminal, at 80×24 until the page attaches and resizes it, so the agent can `send` and `read` before the user ever looks. An agent's Window doesn't take focus.
- **`send` types through a new Terminal Host request, `Write`**, not an attach: the host has one viewer per Terminal, and a second attach would take over the page's and resize it. Like `Snapshot`, it leaves `PROTOCOL` alone; a host from before it closes the connection, and the app says the host updates once every Terminal has ended.
- **Pages hear about changes over `GET /api/events`**, a WebSocket of the app's own behind the same cookie guard and Origin check as a Terminal's. The `PageEvents` service fans each event out to every page, as JSON tagged by `type`. On a `canvasChanged` event the page reloads its `windows`, `focusedWindowId` and `workspaceCounts` props. A change carries only the Project id, so the page asks for its props again rather than patching them. `close_window` first sends the Window it is about to close, so its Terminal ends without "[process exited]", as when the user closes it.
- **Not the framework's broadcasting.** Broadcasting and live props publish through a Reverb server: another process and port outside the desktop guard, and a queue worker. A desktop app with one user needs neither.

## Consequences

- Nothing is lost when no page is open: the next page reads the Windows from the database.
- A change that reaches a page twice, or a page that falls behind, only reloads props again.
- Other news for the page goes the same way: `notify` sends a `notice` event, which the page shows as a toast, and Agent resume will tell `PageEvents` too. A notice is the one event that can go unseen, so `notify` tells the agent when no page was open.
