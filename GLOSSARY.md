# tri-code

A desktop agent development environment: a sidebar of projects grouped by environment, and a canvas of windows where agents and shells run. Terms carried over from the old app keep its words; its full list is `CONTEXT.md` on `main`, ported here term by term as each feature is.

## Language

**Environment**:
Where projects run: `local`, or an ssh destination. The sidebar shows one collapsible section per Environment, and one can exist with no projects. Chosen from design/sidebar.html (variant A).
_Avoid_: Host group, machine, server

**Project**:
A folder on one Environment, opened in tri-code. The **open Project** is the one opened last; the Canvas shows its Windows.
_Avoid_: Workspace (one of a Project's four sets of Windows), repo

**Workspace**:
One of a Project's four sets of Windows, numbered 1 to 4 (0 to 3 in code). The Project keeps its **active workspace**, the one the Canvas shows; the others' Windows keep running out of sight. Each workspace has its own focused Window, so switching back lands where you were. Sending a Window to another workspace focuses it there, and the workspace it left focuses as if it had closed.
_Avoid_: Space, desktop

**Canvas**:
The area beside the sidebar where a project's Windows are tiled.
_Avoid_: Layout, desktop, grid

**Window**:
One tile on the Canvas: most have their own Terminal; a Git Window or an Editor Window has none (later also a browser or issues panel). A Project's Windows live on one of its four workspaces, in tiling order: the first is the main Window, the rest stack beside it. The **focused Window** is the one focused last on its workspace, outlined in `primary`; closing it focuses the nearest Window before it, else the first. The **focus keys** (⌘ arrows on a Mac, Alt+H/J/K/L elsewhere; not while typing in a text field) focus the Window beside it that way; with none that way, nothing happens. Closing a Window ends its Terminal.
_Avoid_: Pane, panel, tab

**Settings**:
The dialog from the sidebar's Settings (`Mod+,`): a page list and a page. Its Appearance page holds the Theme (Dark or Light) and the Gap between windows, which apply to every project.
_Avoid_: Preferences, options

**Appearance**:
How one Project looks, set from its sidebar menu's Appearance popover: its accent colour (its avatar's, and the app's primary colour while it is open), its **Backdrop** (a preset picture behind its Windows), the **Dim** over the Backdrop, the Windows' **Transparency** (optionally **Frosted**, blurring what shows through), and whether the sidebar and bars are transparent too. The options and their limits come from the server, as the `appearance` shared prop.
_Avoid_: Theme (the app-wide Dark or Light, in Settings), style, skin

**Interface font**:
The font for the app's text, set in Settings' Fonts. Empty is the default stack; a font that isn't installed stays named and shows the default until it is.
_Avoid_: UI font, system font

**Code font**:
The font for the terminals, set in Settings' Fonts. Empty is the terminal's own stack.
_Avoid_: Mono font, terminal font

**Git Window**:
A Window that takes its Project's checked-out branch from changes to a commit: it shows the branch and its upstream, the staged and unstaged changes, and stages, unstages and commits them, pulls and pushes, and opens and merges the branch's pull request through gh, running git in the Project's folder on its Environment, local or over ssh. One per Project: asking for another focuses the one there is. Chosen from design/git.html (variant B).
_Avoid_: Source control panel, VCS view.

**Editor Window**:
A Window, with no Terminal of its own, for reading and editing its Project's files on its Environment, local or over ssh: the file tree, a tab per open file, the path bar, the editor and a status bar. Markdown can show rendered, and images show as images. A file opens in the Editor Window used last; there may be several. It remembers its open files, not their unsaved edits. Chosen from design/editor.html (variant A).
_Avoid_: Files window, file viewer, IDE.

**Preview Tab**:
The Editor Window's italic tab for a file opened with one click or from Go to File; the next file opened that way replaces it. A double-click or an edit keeps it.
_Avoid_: Temporary tab.

**Stamp**:
A file's modification time and size when the Editor Window read it. A save carries it, so a file changed since (an agent wrote to it) is not overwritten without asking.
_Avoid_: Version, etag.

**Go to File**:
The file half of the Command Palette: it searches the Project's File Index and opens the pick in a Preview Tab.
_Avoid_: Quick open, file palette, Ctrl+P.

**File Index**:
A Project's files for Go to File, as paths relative to its folder: the files git tracks or doesn't ignore, or, outside a repo, a walk of the folder. Read each time the Command Palette opens.
_Avoid_: File list, file cache.

**Worktree**:
A Project that is another checkout of a repo Project, made with `git worktree add` in `<repo>.worktrees/<name>`: listed under its repo in the sidebar, wearing the repo's colour, icon and Backdrop, with Windows and Workspaces of its own. Git decides which exist: a scan adopts the checkouts it finds there and marks a row whose folder is gone *not found*. Labelled by its title (with ◆), else its branch less the repo's **branch prefix**, else its folder. **New worktree** (Alt+Shift+W) makes one: a new branch from HEAD or one the repo has, with ticked ignored files copied in and the repo's **Worktree Setup** script run once in a Window of its own, which closes when the script succeeds. **Finish** (a Worktree's right-click) removes its checkout and its row and Windows, deletes its branch only when merged, and lists the uncommitted changes it would throw away before it does. An agent makes one with the MCP tool **create_worktree**: the repo's saved prefix, setup and ticks are used, and the agent's Window moves to the new Worktree, which comes on screen only if the agent's Project was. claude is told to change folder itself; a pi is restarted there on a fork of its conversation once its turn ends.
_Avoid_: Clone, branch project, workspace (a Workspace is something else).

**Folder Copy**:
The Worktree of a folder that isn't a repo (ADR 0003 on main): the folder copied to `<folder>.worktrees/<name>` without what a build or install makes again (node_modules, target, .venv and the like), with each repo nested in it checked out there as a git worktree on the branch. A snapshot of every other file's hash sits beside it (`.<name>.copy.json`). Labelled by its repos' branch, with ≠ when they differ. **Finish** carries back what changed only in the copy, asks which side wins for each file changed in both (nothing is merged), removes the nested worktrees, then deletes the copy.
_Avoid_: Clone, snapshot (for the copy itself).

**Project Icon**:
The tile a Project is drawn as in the sidebar: a logo file from its folder, or its first letter. **Auto** is tri-code's pick (the first curated logo the folder has); a logo chosen in Appearance › Icon stays until Auto is chosen again.
_Avoid_: Avatar, logo (for the tile itself), image.

**Workspace File**:
A VS Code `.code-workspace` file in a Project's folder. The Open project dialog lists it as a row that opens the folder it is in; it is not a Project of its own, and it is not one of a Project's four workspaces.
_Avoid_: Workspace (on its own, which is one of the four window spaces), project file.

**Status line**:
The footer under the Canvas: the open Project's branch and what has changed in it, and tri-code's version. Its other items come with their modules.
_Avoid_: Status bar, footer.

**Command Palette**:
The box `Mod+K` opens (`Alt+X` off a Mac, as on main), near the top of the Canvas: it runs any command by name. Empty, it lists recent picks, then every command by group (New, Window, Go to window, Workspace, Switch project, App); typing fuzzy-matches the titles, then their hints, best first. Built fresh each time it opens, so it offers only what applies now. Go to File is its file half.
_Avoid_: Command menu, launcher, search.

**Peek**:
Hovering the collapsed sidebar floats the full list over the Canvas without moving the Windows; leaving folds it back, unless something opened from it (a menu, a dialog, a rename) is still open. Its toggle then reads Keep sidebar open. As main has it.
_Avoid_: Flyout, hover menu.

**Tab Strip**:
The toolbar group after the workspace buttons: the active workspace's Windows in tiling order, the focused one underlined, then `+`. A tab only focuses a Window that exists, bringing back a Minimised one (dimmed and italic); a middle-click closes it. Windows on other workspaces are not listed. As main has it.
_Avoid_: Tab bar, window list.

**Minimised Window**:
A Window taken off the Canvas with its – or `Mod+N` (`Alt+N` off a Mac). It keeps its place in tiling order; the tiler and the focus keys skip it. Its tab in the Tab Strip, or focusing it any other way, brings it back, and `Mod+Shift+N` brings back the one Minimised last. Stored as `minimized_at`. With every Window minimised, the Canvas says so.
_Avoid_: Hidden, closed.

**Maximised Window**:
A Window that fills the Canvas alone, with its ▢ or `Mod+F` (`Alt+F` off a Mac), and again to tile it back. It stays Maximised only while it is focused: focusing or opening another Window tiles it again. Stored as `is_maximized`.
_Avoid_: Fullscreen, zoomed, mono.

**Hold Hints**:
While the Hotkey Modifier (⌘ on a Mac, Alt elsewhere) is held alone for 120 ms, a control's icon turns into its key in the same box: the sidebar toggle, Open project, Settings, New worktree (on the open repo's icon and its row action), the step keys `[` and `]` on the Projects either side of the open one, the workspace numbers, the New Window `+`, and the focused Window's ×. Each Window a focus key lands on carries that key, large. The held modifier is left off the caps. A chord pressed inside the 120 ms runs as always and draws nothing; letting go hides them (`holdHints.ts`, `HoldFace.svelte`), as on main.
_Avoid_: Cheat sheet, overlay, tooltip.

**Terminal**:
A shell or agent running in a PTY, owned by the Terminal Host and named by its Terminal Key.
_Avoid_: Session, console, PTY (in UI text)

**Terminal Host**:
The background process that owns every Terminal, so Terminals outlive the app.
_Avoid_: Daemon, ptyd, PTY server

**Terminal Key**:
The name a Terminal is reached by. The same key always reaches the same Terminal until it exits. A Window's Terminal Key comes from the Window (`window-{id}`), so the server, not the page, decides which shell a Window reaches.
_Avoid_: Terminal id, session id

**Attach**:
Connecting a Window to a Terminal: its recent output is replayed, then its output streams. Closing the Window's connection **detaches**; the Terminal goes on.
_Avoid_: Open, connect, reconnect

**Command**:
What a new Window runs: the login shell, or a program such as `claude` or `pi` run in a login shell, which carries on as a shell when the program exits. Each has a name and a lucide icon; for now they are fixed in config.
_Avoid_: Agent (in UI text), preset, profile

**New Window Menu**:
The menu under the top bar's `+` that offers the Commands; choosing one opens a Window running it. The new-window keys (`Mod+T` or `Mod+Enter` on a Mac, `Alt+Enter` elsewhere) open the shell without it.
_Avoid_: Tab menu, launcher

**Open Project Dialog**:
The `Mod+O` dialog (⌘O on a Mac, Ctrl+O elsewhere) (or the sidebar's Open project) that adds a folder on an Environment as a Project, through its Folder Picker. Opening a folder that is already a Project adds nothing.
_Avoid_: Add project form, folder browser

**Folder Picker**:
The path field and folder list in the Open Project Dialog: it starts in the home folder, goes into and up out of folders, jumps to a typed path, and hides dot-folders unless asked.
_Avoid_: File dialog, directory browser

**Connection test**:
Running `true` on an ssh Environment to see whether it can be reached. Its result, the Environment's problem or none, is kept on the Environment and shown in its section; Retry runs it again. Local is never tested.
_Avoid_: Ping, health check

**Agent Tool**:
Something an agent in a tri-code Terminal can do in the app through tri-code's MCP server, in its own Window's Project only: open, read, type into, wait on and close Windows, and notify the user. Each is one file in `src/mcp/tools/`.
_Avoid_: MCP command, capability, permission.

**Agent Listener**:
The loopback port agents reach the app on (`POST /mcp` at 7531, or the next free one up to 7539; the old app keeps 7521). It answers nothing but `/mcp`, and only for a Window Token. Every Terminal is told its address as `TRICODE_URL`.
_Avoid_: Agent endpoint, MCP port, agent server.

**Agent Session**:
The conversation of the agent a Window runs, kept on the Window so a new process carries it on when the Terminal Host lost the old one (a reboot, or a host of another version, ADR 0005). claude reports its id through a `SessionStart` hook and is started with `--resume`; pi is given an id up front with `--session-id`.
_Avoid_: resume id, conversation id

**Agent Registration**:
The app's MCP server written into Claude Code's and pi's own configs as `tri-code-next` (the app's executable run with `--mcp`), from Settings' Agents page, so pi and a claude typed into a shell have the tools. The old app's `tri-code` entry is left as it is. A claude the app starts as a Window's Command doesn't need it: on Local it is given the server with `--mcp-config`.
_Avoid_: install, setup

**Window Token**:
The secret a Window's Terminal is started with, as `TRICODE_TOKEN`. An agent in that Terminal shows it to the Agent Listener, which then knows the agent's Window and so its Project. A Window keeps one token for its life, since its Terminal outlives the app; closing the Window ends it.
_Avoid_: Agent token, API key, session token.
