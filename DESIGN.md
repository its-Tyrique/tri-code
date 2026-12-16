# Design

How tri-code looks and moves. The look is the old app's (`main`, v0.2.2), written down so every screen of the rewrite matches it. Code review checks a screen against this file and the design it was chosen from, as `CODING_STANDARDS.md` checks the code.

## How a screen is designed

1. **Reuse first.** A screen built from the parts below needs no design step.
2. **References** for a screen with no precedent in the old app: real apps' screens from Mobbin, a few, named in the design file.
3. **Variants**: `design/<feature>.html` (gitignored) with variants A–D, drawn with the tokens below. The user picks one; record it on the glossary term as "Chosen from design/<feature>.html (variant X)".
4. **Check**: the built screen beside its variant, against this file. Anything this file doesn't cover is decided once and added here.

## Tokens

The tokens live in `resources/css/app.css`, under the usual semantic names (as in shadcn and superworker), with the old app's values. Components use only Tailwind classes made from them: `bg-background`, `text-muted-foreground`, `border-border`, `bg-primary`. A hex value in a component is a review finding. The dark theme is the default.

| Token | Dark | Light | Use |
|---|---|---|---|
| `background` / `foreground` | #0e0f12 / #d6d8de | #fbfbfc / #23262d | Windows, inputs, the terminal; body text |
| `canvas` | #0b0c0f | #e6e8ed | Behind the windows |
| `card`, `popover`, `sidebar` | #15171c | #f1f2f5 | Bars and sidebar; dialogs and menus |
| `primary` / `primary-foreground` | the open Project's colour, #7aa2f7 by default / #0e0f12 | the same mixed 76% with black / #fbfbfc | Primary action, focus ring, active tab, scrollbar thumb |
| `secondary` | #232733 | #dfe2ea | Selected rows, segmented choice, keycaps, toasts |
| `accent` (= `muted`) | #1c1f26 | #e6e8ee | Hovered rows and buttons |
| `muted-foreground` | #7d828f | #6b7080 | Labels, secondary text, idle icons |
| `border`, `input` | #24272f | #d9dce3 | Every border and divider |
| `ring` | `primary` | `primary` | Focus |
| `destructive` | #f7768e | #c4314b | Errors, unreachable, danger |
| `success` | #9ece6a | #3d7a1c | Reachable, done |
| `warning` | #e0af68 | #9a6400 | Blocked, needs attention |
| `violet` | #bb9af7 | #7c4dbd | Renames, agents |
| `aqua` | #34a7ac | #137395 | Hold Hints keycaps (DaFold's Aqua; its Teal in Light) |
| `scrim`, `shadow` | rgba(8,9,11,.6), rgba(0,0,0,.8) | rgba(30,34,44,.35), rgba(30,34,44,.22) | Behind dialogs; menus and dialogs |

Project colours: #7aa2f7, #f7768e, #9ece6a, #bb9af7, #7dcfff, #ff9e64, #f5a3d0, #73daca. The active Project row is `primary` at 16%.

## Type

- UI: `"Inter Variable", system-ui, "Segoe UI", sans-serif`, 13px / 1.4. Inter and JetBrains Mono are bundled (`@fontsource-variable`), so every machine has them. Text isn't selectable outside editors and terminals.
- Mono: `"JetBrains Mono", ui-monospace, "Cascadia Mono", Consolas, monospace` for paths, versions and the status line, at 11px.
- Sizes: 12 and 11 most, 11.5 and 10.5 next; 16 only for a page title. Weight 600 for headers and labels, 400 otherwise.
- Section labels: 11px, 600, uppercase, letter-spacing .06em, `muted`.
- Numbers that change use `tabular-nums`.

## Size and space

- Sidebar 220px, or a 48px rail collapsed: a chip per Project, its first letter on the Project's colour, the open one ringed in `foreground`. Mod+B toggles it (Alt+B elsewhere), and so does the header button; the choice is kept in the settings. Top bar 34px; status line 26px.
- Sidebar: padding 4px 6px 8px. Project row: padding 4px, gap 8, radius 6, a 28px tile (radius 7, 16px icon). Environment header 20px.
- Windows: the Gap apart (12px by default, 0 to 64 in Settings); radius 6, 1px `border`; focused, `primary` border plus a 1px `primary` ring. Title bar 28px, padding 0 4px 0 10px, its buttons 22px radius 4.
- Radii: 4 small buttons and inputs, 5–6 rows, 6 windows, 8 menus and popovers, 10 dialogs.
- Icons: lucide, 14px, stroke 2, `currentColor`; 16px in project tiles.

## The terminal

xterm.js with exactly these options; anything else changes how output looks.

- Font: `"JetBrains Mono Variable", "JetBrains Mono", Menlo, Consolas, monospace` (the bundled JetBrains Mono), 13px, line height 1, letter spacing 0.
- Cursor: block, not blinking. Scrollback 5000.
- Theme (dark): background #0e0f12, foreground and cursor #d6d8de, selection #3a3f4b; black #15171c, red #f7768e, green #9ece6a, yellow #e0af68, blue #7aa2f7, magenta #bb9af7, cyan #7dcfff, white #d6d8de, brightBlack #7d828f, brightWhite #d6d8de. The other bright colours are left to xterm's defaults, as the old app left them.
- Padding: 6px top, 8px left, none right or bottom, on `background`.
- WebGL while visible, the DOM renderer otherwise; links open with Cmd/Ctrl-click.

## Parts

Built ones come first: `ui/Modal.svelte` for every dialog, `ui/Button.svelte` (ghost, bordered, primary, danger), `inputClass` from `lib/ui.ts` for every field and select, `Shortcut.svelte` for keycaps, and lucide icons from `@lucide/svelte`.


- **Buttons**: no background or border at rest. Ghost: `muted-foreground`, hover `accent` + `foreground`. Bordered: 1px `border`, radius 4, padding 4px 12px, 12px. Primary: `primary` with `primary-foreground` text. Danger: `destructive` with white. Disabled at .5 opacity. Pressed scales to .97.
- **Inputs**: `background`, 1px `input`, radius 4, height 26px, padding 0 8px. Focus turns the border `primary`, no outline.
- **Focus** elsewhere: 1px `ring` outline, offset 1px (-1px on rows).
- **Dialogs**: a native `<dialog>` that is itself the `scrim`; the box `popover`, 1px `border`, radius 10, shadow `0 30px 80px -20px shadow`. Header padding 10px 14px, 600, a bottom line, a 24px close button. Body 12px 14px. Footer right-aligned, gap 8, padding 10px 14px, a top line. Escape and a click outside close it.
- **Menus**: `popover`, 1px `border`, radius 8, padding 4, min width 192, shadow `0 18px 50px -12px shadow`. Items 12.5px, padding 5px 8px, radius 5, `muted-foreground`, hover `accent` + `foreground`; shortcuts right-aligned as keycaps.
- **Shortcuts** are written once in code (`Mod+O`, `Alt+Enter`; Mod is ⌘ on a Mac, Ctrl elsewhere) and shown as the user's OS shows them: `⌘O` on a Mac, `Ctrl+O` on Windows and Linux. Pick them as VS Code does: Mod for the app's own commands, so they read as any Mac app's. Keycaps through `Shortcut.svelte`, running text through `shortcutLabel`; a shortcut typed out as text is a review finding.
- **Keycaps**: 17px high, radius 3, bold 10px mono, a 3px bottom edge, `secondary`.
- **Status dots**: 7px. Problems are written out under what they concern, in `warning`, with the fix beside them (Retry).
- **Toasts**: `svelte-sonner`, one `Toaster` on the Workspace page, bottom right, 14px in and 14px above the status line; it keeps sonner's stacking, swipe and pause-on-hover. An agent's notice is a custom toast (`components/AgentNotice.svelte`, variant A in `design/agent-notice.html`): a 360px `popover` card, 1px `border`, radius 8, a deep shadow. A 28px `violet`-tinted tile holds the Window's command icon; beside it the Window's title (semibold, 12px) and its Project in `muted-foreground` when that isn't the open one, and a dismiss button; the message below at 12.5px; then Show (`primary`, only when the Window is on the Canvas; focuses it) and Dismiss (ghost). A 2px `violet` bar along the bottom counts down its 8s and pauses with sonner's timer. While tri-code is in the background a notice is never a toast: on macOS it is a notification in Notification Centre, the Window's title over the message, and clicking it brings tri-code forward on that Window, opening its Project and workspace.
- **Tooltips**: the native `title`.
- **Scrollbars**: thumb `primary` 72% over `background`; the sidebar hides its scrollbar.

## Backdrop

What a Project's Windows sit on, drawn behind them on the Canvas (`components/Backdrop.svelte`, presets in `lib/backdrop.ts`). Taken from the old app's Appearance popover, the legacy look Waldo keeps; no variants were drawn for it.

- **Presets**: None (the plain canvas), Aurora, Blueprint, Rings and Dusk, each drawn from the Project's colour; Dusk uses the theme's `--dusk-a…d`.
- **Dim**: the canvas colour laid over the Backdrop, 0 to 85% in steps of 5. The default is 0.
- **Accent**: the Project's colour, from eight swatches or a custom colour.
- **The popover**: opened from a Project's right-click menu in the sidebar (Appearance…), or the palette among the row's hover actions; a press outside or Escape closes it. A menu-sized popover: 256px wide, radius 8, `popover`, with uppercase section labels.

Not yet: uploaded images, the Backdrop Effect, Transparency, and the Gap, which come with Settings.

## The project icon

The sidebar draws each Project as a 28px tile on its colour, rounded 7px. Its icon is a logo file from the Project's folder, filling the tile edge to edge as on main, or the first letter of its name (13px bold) when there is none. The rail's chip is the same tile.

In the Appearance panel, the **Icon** section comes first: an **Auto** tile (the first curated logo the folder has, such as `logo.svg`, `public/favicon.png` or `src-tauri/icons/icon.png`), then up to 12 logos the folder offers, likely ones first. The chosen one is outlined in `foreground`. A folder with no logos says so.

## The status line

The footer under the Canvas, 26px, on `sidebar` with a top `border`, in mono 11px `muted-foreground`. On the left, the open Project's branch chip: its branch name (`foreground`; `warning` once files have changed, `destructive` on a detached HEAD), then "n changed" or "clean". On the right, tri-code's version. A Project with no git says why in `destructive`, as the chip's title.

Not yet, with their modules: the timer, the agent signal counts, the notifications and remote control buttons, the update and feedback buttons, the flash message, and the hold-key hints.

## The Open project folder list

A folder that is a git repository (it holds a `.git`) carries a small `git` badge at the right of its row: mono 10px, `primary` text in a 1px `primary` box, so it shows without a hover. A folder that is already in the sidebar says "open" in `muted-foreground`, so it is not added twice.

Above the folders, each `.code-workspace` file in the folder is a row with a `primary` braces icon, its name, "opens <folder>" and a `workspace` badge in the same box as `git`. Clicking it opens the folder it is in as a Project (the file is not a Project of its own). The row's title says which folder that is.

## The Git Window

Chosen from `design/git.html` (main's variant B, redrawn). Its title is "Git".

- **Top bar**, 34px: the branch in mono 11px; `→` and its upstream in a bordered mono chip; `↑n` to push in `muted-foreground` and `↓n` to pull in `warning`, both `tabular-nums`; "n changed"; Refresh at the right.
- **Flow**, at the top bar's right: Pull › Push as steps (an arrow, the word, a count pill), radius 4, padding 3px 9px; the next one to take is `primary` with `primary-foreground`, the others `muted-foreground`. Pull's chevron opens a menu: Rebase, Merge or Fast-forward only, and Autostash, kept on this machine. A branch with no upstream reads "no upstream yet", and Push opens the Push drawer. PR comes third: "PR", or "#n" with a dot for its checks (`success`, `warning` while running, `destructive` if one failed) once the branch has an open pull request, and then Merge (`GitMerge`), lit once the PR isn't a draft, has no conflicts and every check passed or was skipped; it's lit for a pushed branch other than main or master with none open, and off until gh has answered (its title says why gh couldn't be asked).
- **Drawers** cover the right pane from the right: 380px, `popover`, a line on the left and a shadow `-18px 0 50px -12px shadow`; a 32px header with the title and a close button, the body 12px padded, a footer of Cancel and the primary action. The Push drawer lists the remotes as radio rows (name in mono, URL in `muted-foreground`), then says the pick becomes the upstream; its button counts the commits it pushes. The PR drawer is 420px. With no open pull request it shows `owner/repo ← branch` in mono, then Title (the last commit's subject), Body, Base (the repo's default branch) and Draft, and Create PR; with gh having no default repo it first asks "Which repo gets the PR?" with the remotes' GitHub repos as radio rows, and Use this repo saves the pick with `gh repo set-default`. With one open it shows `#n title`, "open · into base", and Checks as rows with a 8px dot and the outcome at the right, "running · read every 15s" while pending; Under Checks, Merge with: Merge commit, Squash or Rebase as radio rows, the Project's last one marked "last used here" and picked to start, then Delete the branch (on to start). The footer is Open on GitHub (ghost) and Merge (primary, off for a draft or a conflicting PR, which say so). A merged PR closes the drawer and the flow is done.
- **Stopped pull**: under the top bar a banner in `warning` on `warning` at 10%: "A rebase stopped on a conflict in n files. Resolve, stage, then continue." with Abort (ghost) and Continue (primary, off while conflicts remain). Conflicts come first in the lists, marked `!` in `destructive`, each with Stage as resolved.
- **Left pane**, 200–300px, a line on its right: the commit box over the lists. The box is a 54px textarea (an input, `primary` on focus), then a hint of the commit shortcut in `muted-foreground` and the primary Commit button with the staged count in a pill. Commit stays off until something is staged and the message isn't empty. git's refusal shows under it in `destructive`, in git's own words.
- **Lists**: Staged, then Changes, each a section label with its count and Unstage all or Stage all at the right. A row is the side's letter (mono 11px bold: M `warning`, A and U `success`, D `destructive`, R `violet`), then the path in mono 11px, its folder in `muted-foreground`; hovering shows its action (− or +) at the right. A file changed on both sides is in both lists. The selected row is `secondary`. Empty reads "Nothing has changed."
- **Discard**: a Changes row's hover shows Discard (`Undo2`, `destructive` on hover) before Stage. It asks first in a dialog, "Discard the changes to <name>?", with Cancel and Discard (danger). After it, a bar at the Window's bottom right (`secondary`, radius 6, a menu's shadow) reads "Discarded <name>" with Undo in `primary` and a dismiss; Undo puts back the latest discard, and earlier ones after it, while the Window is open.
- **Right pane**: the selected file's diff (`components/DiffPane.svelte`). A 32px header: the path in mono 11px, its name semibold; `+n` in `success` and `−n` in `destructive`; the side (● staged, ○ not staged, ○ untracked) in `muted-foreground`; a segmented Unified / Split choice, kept on this machine. The body is mono 11px on 18px lines: each hunk's `@@` line on `card` between borders; old and new line numbers 40px wide in `muted-foreground`; added lines `success` at 10%, removed `destructive` at 10%. Split puts before on the left and after on the right, each removed run beside the added run after it; an empty half is `accent` at 40%. A binary file reads "Binary file: no diff to show."; past 5,000 lines a note says how many there were. No syntax colour. Nothing picked reads "Select a file to see its diff."
- **Fresh**: git is read on open, when the app comes to the front, after each action, and every 10s while the app is on screen. The pull request is read through gh on open, on focus, after a push and when the branch changes, and every 15s only while a check runs.

## The Editor Window

Chosen from `design/editor.html` (variant A, main's layout redrawn). Its title is "Editor".

- **Tree pane**, 220px, on `card` with a line on its right; the toggle at the tab strip's left hides it. A 28px header: the Project's name as a section label, then New File, Refresh and Collapse all as 22px icon buttons. Rows are 24px, 12.5px, indented 12px a level: a chevron, the file icon, the name (folders 600). File icons are main's Atom set (`lib/fileIcons.ts`), 16px: a file by its kind in its kind's colour, a folder by its name (`src`, `docs`, `tests`… tinted with a badge; others grey), hollow while open. Git status colours the name and puts the letter at the right in mono 10.5px 600 (M `warning`, A and U `success`, D `destructive`, R `violet`); a folder with changes inside gets a `•`. Gitignored names are `muted-foreground`, their icon at half opacity. A conflict's letter is `!` in `destructive`. The shown file's row is `primary` at 16% with a 2px `primary` bar on its left; hover is `accent`. New File and Rename edit in place: a 20px field with a `primary` border, and a refusal (a file with unsaved edits) in `destructive` under it.
- **Tab strip**, 30px, on `card` with a bottom line: per file its icon, name (12px) and a close button (18px). The active tab is on `background` with a 2px `primary` line along its top; the others `muted-foreground`. A Preview Tab's name is italic. An unsaved file's close button is a `●` in `foreground` until hovered.
- **Path bar**, 26px, a bottom line, 11.5px `muted-foreground`: the folders with `›` between, the name in `foreground`. At its right: for Markdown, a segmented Source / Preview choice; Save, in `primary` and 600 while the file is unsaved.
- **Editor**: CodeMirror in the Code font at 13px on 19px lines, on `background`. Line numbers in `muted-foreground` at 70%, a fold gutter, the current line `primary` at 7%. Syntax colours from the tokens: keywords `violet`, strings `success`, functions `primary`, types and constants `aqua`, numbers #ff9e64 (a Project colour), comments `muted-foreground` italic.
- **Status bar**, 22px, on `card` with a top line, mono 11px `muted-foreground`, gap 14: Ln and Col, the indent, the encoding, `modified` in `warning` while unsaved; the language at the right.
- **Preview**: Markdown in the theme's colours, not on white: 13px on 1.55 lines; h1 20px, h2 16px over a line; code in mono 12px on `card` with a `border`; links `primary`, underlined. Padding grows with the pane's width.
- **Notes** fill the body, centred, 12.5px `muted-foreground`: "Binary file" or "Too large to open" over the name and size in mono; with nothing open, "No file open" and Go to File's keycap. A 5–20 MB file opens read-only under a banner: "Read-only." in `warning`, then why, on `warning` at 10% with a `warning` line at 35%.
- **Dialogs** (`Modal.svelte`): "<name> changed on disk" (Cancel, Overwrite as danger); "Save changes to <name>?" (Don't save and Cancel as ghost, Save as primary); "Delete <name>?", saying it goes to the Trash, or for good over ssh (Cancel, Delete as danger).
- **Go to File**: the Command Palette's rows, a Files group first: the icon, the name with the matched letters in `primary` 700, the folder in mono 11px `muted-foreground`.

## Worktrees

Drawn from main's worktrees design (variant A, the stack rail), which is gitignored and not in this checkout: `design/worktrees.html` is the reference to check against, and it is not yet recorded as chosen on the glossary's Worktree term. Built from the parts above; the only new ones are listed here.

- **Sidebar**: a Worktree is a row under its repo's row, indented, with the repo's own folder first. Its row is the Project row (28px tile, 16px icon), but the tile is the repo's colour at 60% and the label is `muted-foreground`; the open checkout is `primary` at 16% as any open Project. Its label is the user's title with `◆` in `violet`, else the nested repos' branch (`≠` in `warning` when they differ), else the folder name. A checkout gone from disk shows its label in `warning` with "not found" beside it.
- **Collapsed rail**: a small tile per checkout stacked under the repo's chip (20px, radius 5). Its text is the issue number or the branch's first letters, in mono 10px.
- **New worktree dialog**: a `Modal.svelte` dialog, 640px, two columns. Left: Name (an `inputClass` field with the branch prefix shown in `muted-foreground` in front of it), Setup (a mono textarea with the three placeholders named under it), and Copy ignored files (chips with a search field; ticked chips are `secondary`, unticked are bordered). Right: "What Create will do", the steps as a numbered list in `muted-foreground`, each step's paths in mono. Footer: Cancel (ghost) and Create (primary).
- **Finish**: the sidebar's × opens a `Modal.svelte` dialog, "Finish <label>?". A git-repo Worktree lists its uncommitted changes in `warning`, and a branch that git doesn't call merged is named as kept. A Folder Copy adds a conflict list: each conflicting file with two segmented choices, "Copy's" and "Folder's", the default unset, so Finish stays disabled until every conflict has a choice. Footer: Cancel (ghost) and Finish (danger).
- **Folder Copy badge**: the copy's row carries a `copy` badge in the `workspace` badge's style, and its folder row reads `base` in `muted-foreground`.
- **Agents**: an agent's `create_worktree` shows the same toast as any agent notice, with the Window's new location in its message.

## Settings

The Settings dialog (`components/SettingsDialog.svelte`), opened from the sidebar's Settings or `Mod+,`. The old app's dialog: a 880px box on `popover`, a page list of 216px on the left, the page on the right, its sections as uppercase labels over their controls. The pages are Appearance and Agents.

- **Theme**: Dark (the default) or Light, from two segmented choices. Light is `:root[data-theme='light']` in `app.css`.
- **Gap between windows**: a whole px from 0 to 64, default 12.
- **Fonts**: an Interface font for the app's text and a Code font for the terminals, each a font name. Empty (the default) is the stacks in Type and The terminal; a name goes first in its stack, and a font that isn't installed shows the default until it is. A name can't hold quotes, brackets, semicolons, backslashes or line breaks, since it is written into a CSS string.

- **Agents**: the MCP server's Agent Registration. A bordered list with a row each for Claude Code and pi, its state at the right after a 7px dot: Registered (`success`), Not registered or Runs another copy (`warning`), Not installed (muted). Under it Register (`primary`, disabled when nothing needs it) and the server's name, `tri-code-next`, in mono. A failure shows the agent's own words in `destructive`.

Not yet: the other pages, and the Look's Style (density, corners, window look), which come with the rest of the Appearance page.

## Motion

- 100ms for hover and press, 150ms for menus and toggles, 220ms for dialogs and tiling. Ease out `cubic-bezier(.2,.8,.2,1)`.
- Menus fade and grow from .96; dialogs rise 6px from .97. New windows only fade, so the terminal's fit isn't disturbed.
- Reduced motion keeps the fades and drops the movement.

## Not yet

The old app's other themes, density, corner and window styles, text size and custom fonts come with Settings. Until then the values above are the only ones.

## Sidebar row actions

As on main, a Project's row shows its own actions at its right end while it is hovered or holds focus, over a strip of `accent` so a branch label under them is covered rather than squeezed. Each is a 20px icon button, `muted-foreground`, turning `foreground` on `background` at 60% when hovered. A repo's row has New worktree (its title names the shortcut), Appearance and Remove; a Worktree's row has Finish (×). The right-click menu keeps them all.


## Hold Hints

Holding the Hotkey Modifier alone draws each control's key in place of its icon, with the `Shortcut` keycaps in `aqua` (DaFold's brand Aqua #34a7ac; its Teal #137395 in Light), tinted 15% behind and 60% on the border (`HoldFace.svelte`), so no control grows or moves. The held modifier is left off. A Window the focus keys reach carries its key at the large size (32px caps), centred over it. A new control that has a hotkey wraps its icon in `HoldFace`.
