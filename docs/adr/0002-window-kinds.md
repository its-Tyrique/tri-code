# Windows have kinds: a terminal, or the Git Window

A Window on the Canvas has so far always been a Terminal. The git port (PORTING.md item 3) needs a Window that shows a Project's branch rather than a shell, so a Window gets a **kind**.

Decided on 2026-12-10:

- **A Window has a `kind`**, stored on the `windows` row: `terminal` (the default, and everything so far) or `git`. A terminal Window keeps its Command and Terminal Key; a git Window has no Terminal and no Command, and is not attached to the Terminal Host.
- **The Git Window is one Window per Project**, as CONTEXT.md has it. It is opened from the New Window Menu, and a second one focuses the first rather than adding another.
- **Its content comes from the server, over HTTP**: a route per kind of read (`GET /windows/{window}/git`), not Inertia props, so a refresh doesn't rebuild the Canvas. Git runs on the Project's Environment, local or over ssh, through `services/execution.rs` (local first; ssh followed on 2026-12-10, #23).
- **Closing a git Window ends nothing**: there is no process to end.

## Consequences

- The Canvas renders a `WindowFrame` per Window, and the frame's body chooses by kind: the Terminal, or the git view. The title bar, close button and focus behave the same for both.
- Focus keys, workspaces and send-to-workspace work on git Windows unchanged, since they only look at Window rows.
- Anything that assumes a Window has a Terminal (the Terminal Host reap at startup, `terminal_key`) must check `kind` first. The kind is a `WindowKind` enum, and `terminal_key()` answers `None` for a git Window, so the terminal socket (404), close, remove and reap can't reach a Terminal it doesn't have; a git Window's `command` is NULL. Tests cover each.
