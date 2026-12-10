# Porting checklist

The old app (Tauri + SolidJS, v0.2.2) is `main`. Its terms are in `CONTEXT.md` there, and its code in `src/modules/<name>/` (UI and logic) and `src-tauri/src/<name>/` (Rust). Read `docs/module-template.md` before starting a module.

Work one module per iteration, in the order below. Each one: design step first (`DESIGN.md`, variants in the gitignored `design/`, the user picks), then the layers from the template, then all gates green, then a look in the window. A module is done when the user has seen it working.

Sizes are lines of old code (`src/modules` + `src-tauri/src`, roughly). Dependencies are modules that must land first.

## Already in the rewrite (phase 1)

- [x] Environments: local and ssh, connection test, rename, remove (`environments`, #2–#8, #14)
- [x] Projects: sidebar, Open Project Dialog with Folder Picker, Project colours, rename, remove (#3, #5, #8)
- [x] Terminal Host, Attach, Terminal Key per Window (`terminal`, partly; #13)
- [x] Canvas with Windows, focus keys, close, four workspaces (#9–#12)
- [x] New Window Menu with the shell, claude and pi Commands (#14)

Not ported yet from `terminal`: Windows support (ConPTY, killing process trees). See ADR 0001.

## To port

Ordered so each module's dependencies come earlier.

1. [~] **appearance** (545): partly done. In: the per-project Appearance popover (accent, the five Backdrop presets, Dim; sidebar right-click, Appearance…), and the Settings dialog with Theme (Dark or Light) and the Gap. Still to do: uploaded images, Backdrop Effect, Transparency, the rest of Look (fonts, style), and Settings Search, plus the other Settings pages.
Status line: the branch chip and the version are in (DESIGN.md › The status line). The other items wait for their modules: the timer (issues), signals (agents), notifications and remote control (signals, phone), the update and feedback buttons, the flash message and the hold-key hints.

2. [ ] **welcome, tour** (1100): first-run welcome and the Tour with its Sample Project. Needs Projects and appearance.
3. [~] **git** (2626): partly done. The read-only Git Window is in (branch and changed files, local or over ssh; #19, #23). To do: stage, commit and push (#20), Folder of Repos (#21), then the PR and Draft parts of the old Git Window. Needs Projects.
4. [ ] **worktrees** (1300): Worktree, Folder Copy, Leftover, Favourite. Needs git.
5. [ ] **editor** (1967): Editor Window, Go to File, Preview Tab, Grammar Catalog, File Index. Needs Windows.
6. [ ] **issues** (2942): Issues Panel, Issue Source (GitHub and Local Issue), Issues File, State, Label, Comment. Needs Projects.
7. [ ] **agents** (1375): Agent Tool, Agent Signal, the agent status reports (OSC 7501, not yet ported). Needs terminal.
8. [ ] **signals** (556): Alert, Signal Sound. Needs agents.
9. [ ] **phone** (598): Remote Control, Paired Phone, Phone Push. Needs signals.
10. [ ] **sandbox** (1143): Sandboxed Worktree, Sandbox template, agent sign-in. Needs worktrees and agents.
11. [ ] **browser** (3462): Web App, Page, Browser Profile, Page Profiles, Debug Menu, Remote Debugging, Download. Needs Windows; the largest and most platform-bound, so it comes after the core.
12. [ ] **db** (2695): database Windows for each engine. Needs Windows.
13. [ ] **docker** (1622): Needs Projects.
14. [ ] **monitor** (962), **usage** (193), **calc** (663), **media** (452), **news** (1423), **workflows** (3417), **linked-folders** (149), **leftovers** (349): smaller or independent. Order them as the user wants them.

## Cross-cutting, to place when first needed

- **Command Palette, Keymap, Hotkey Modifier, Hold Hints, Keycap** (partly in `shortcuts.ts`). Every module registers commands, so the palette must exist before most of the list is useful. Decide whether it comes before item 1.
- **tri Command** and **Agent Tool** (`mcp/`): the MCP server that lets agents work the app. Comes with agents.
- **Configuration Export**: needs the settings that exist by then.

## Open questions

- Is Windows support for the Terminal Host in scope for this rewrite, or after it?
- Does appearance (item 1) come before the Command Palette, or after?
- Which of the three old features (`news`, `workflows`, `media`) does the user actually use? Those can be dropped rather than ported.
