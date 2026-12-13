# Agents reach the app on their own listener, through an MCP server laid out like Laravel's

Agents in a tri-code Terminal (Claude Code, pi) work the app through MCP: open, read, type into and close Windows, and notify the user. The old app served this from `src-tauri/src/agents/`; the rewrite ports it (requirement "Agents & MCP server"). Laravel for Rust 0.3 has no MCP support of its own. Decided with the user on 2026-12-13:

- **A second loopback listener, the Agent Listener**, on 7531 with spares to 7539, beside the app's random port. The old app keeps 7521, so both run at once. It serves the same router as the app, but its own guard answers only `POST /mcp`, at its exact `127.0.0.1:<port>` Host. The app's cookie guard is untouched: an agent has no cookie.
- **Window Tokens, not the cookie, admit an agent.** Each Window's Terminal starts with `TRICODE_TOKEN` (its Window Token) and `TRICODE_URL`; the `authenticate_window` middleware on `/mcp` maps the bearer token to its Window, and every tool sees only that Window's Project. Tokens are SQLite rows, one per Window for its life, because a Terminal outlives the app: a token kept in memory, as on `main`, would leave an agent locked out after a restart.
- **A new top-level `src/mcp/`**, borrowing PHP Laravel's MCP package layout (laravel.com/docs/12.x/mcp): `servers/agents.rs` holds the one `AgentServer`, `tools/<tool>.rs` one file per tool with a typed input, its spec and hints, and `handle`. The route is `src/routes/ai.rs`, registered with `routes` (no session, no CSRF), and the HTTP handler is the `mcp_messages` resource. The framework has no place for this, and these files would otherwise crowd `src/http/`.
- **Streamable HTTP with plain JSON answers and no MCP sessions**, as on `main`: every message stands alone, so an agent carries on across app restarts. A notification gets `202`, a failed tool call is a result with `isError`, not a protocol error.

## Consequences

- `/mcp` is also routed on the app's own port, where the cookie guard stops it before the token check; nothing else of the app is reachable on the Agent Listener.
- Tools are server-side handlers on models; nothing an agent asks goes through the page. What a tool changes reaches the page over the existing WebSocket channel.
- Feature tests call `/mcp` with real tokens and real JSON-RPC, through `app.post`.
