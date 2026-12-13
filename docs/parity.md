# Feature parity with the live app

How far the rewrite is from doing everything the live app on `main` does, so `tri-code-next` can take
the live app's place. A one-off baseline taken on 2026-12-13; the live app keeps moving, so take it
again when a big feature lands there.

**Parity = points done ÷ points in all.** Each feature of the live app is sized in points (1, 2, 3, 5,
8), the same scale as the Divblox tickets, and marked done or missing. A requirement's tickets replace
its rows here once it is written up in Divblox: from then on its points come from there.

## Baseline: 67 of 311 points, 22%

| Area | Divblox requirement | Done | In all | |
| --- | --- | ---: | ---: | ---: |
| Foundation | none yet (built before the requirements) | 40 | 75 | 53% |
| Agents & MCP server | Agents & MCP server | 22 | 43 | 51% |
| Command palette & hotkeys | Command palette & hotkeys | 2 | 16 | 13% |
| Git | Git | 3 | 16 | 19% |
| Editor & Files | Editor & Files | 0 | 26 | 0% |
| Worktrees | Worktrees | 0 | 19 | 0% |
| Issues | Issues | 0 | 35 | 0% |
| Browser windows | Browser windows | 0 | 25 | 0% |
| Workflows | Workflows | 0 | 21 | 0% |
| Extras | Extras | 0 | 35 | 0% |
| **All** | | **67** | **311** | **22%** |

The features come from the live app's glossary (`main:CONTEXT.md`), its agent tools
(`main:mcp/README.md`) and its Settings pages. The sizes are a first pass, by comparison with the
tickets done so far, not an estimate anyone has argued over.

## Timeline

The rewrite started on 2026-12-09 and has done about 67 points in its first five days, to 13 December:
about 12 points a day of full-time work. At that pace the 244 points left take about 20
working days, so parity lands around **2027-01-13**, after the public holidays of 16 and 25 December and
1 January. Fewer days a week on it moves it out in proportion: at half the pace, mid-February.

The order follows the priorities in Divblox: the Daily driver (Agents & MCP server, Git, Worktrees) by
24 December, then the rest. Divblox's Planning and Overview carries it as a task per area and the
"Feature parity" key date.

## Features

`✓` done, `·` missing. Partly done features are split into the part done and the part missing.

### Foundation

| Feature | Points | |
| --- | ---: | :-: |
| Environments: Local and ssh, sections, rename, reorder, connection check | 5 | ✓ |
| Open Project: the Open tab and its Folder Picker | 3 | ✓ |
| Projects in the sidebar: open, reorder, remove | 3 | ✓ |
| Project Icon: logo found, uploaded image, icon, letter | 2 | ✓ |
| Terminal Windows on the Terminal Host, outliving the app | 8 | ✓ |
| Canvas tiling: main and stack, gap, focus keys | 5 | ✓ |
| Four workspaces: go to and send to | 3 | ✓ |
| New Window Menu and Commands from config | 3 | ✓ |
| Look: Theme light and dark, Interface and Code fonts | 2 | ✓ |
| Backdrop, Transparency, frosted bars | 3 | ✓ |
| Settings dialog | 2 | ✓ |
| Status line | 1 | ✓ |
| Environment ssh options (key file, port, `-o`) and moving an Environment | 3 | · |
| PIN Lock | 3 | · |
| Open Project: New folder and Clone tabs | 3 | · |
| Commands Window: edit Commands, their Scope and Agent switch | 3 | · |
| Window Name and Workspace Name | 2 | · |
| Tab Strip and Minimised Windows | 3 | · |
| Theme catalogue, Follow system with Day and Night Themes | 3 | · |
| Backdrop Effect: Dither and Halftone | 3 | · |
| Settings Search | 2 | · |
| Tour and Sample Project | 5 | · |
| Configuration Export | 2 | · |
| `tri` command | 3 | · |

### Agents & MCP server

| Feature | Points | |
| --- | ---: | :-: |
| The requirement's tickets in Divblox, done | 22 | ✓ |
| The requirement's tickets in Divblox, left: Agent registration, Agent resume, Native notifications | 11 | · |
| Agent tools the page runs: `run_command`, `open_file`, `browser_screenshot`, the Issues tools, and their switches in Settings | 5 | · |
| Agent Signals, Alerts and the Signal Sound | 5 | · |

### Command palette & hotkeys

| Feature | Points | |
| --- | ---: | :-: |
| Fixed hotkeys for the Canvas, workspaces and dialogs | 2 | ✓ |
| Command Palette: every Command by name, recent picks | 5 | · |
| Keymap: rebinding in Settings, the Hotkey Modifier | 5 | · |
| Hold Hints | 3 | · |
| Keycaps everywhere | 1 | · |

### Git

| Feature | Points | |
| --- | ---: | :-: |
| Git Window: status of the Project's repo | 3 | ✓ |
| Stage, commit, branch, push and pull | 5 | · |
| Review | 3 | · |
| Draft Command and Context Chip | 2 | · |
| Folder of Repos | 3 | · |

### Editor & Files

| Feature | Points | |
| --- | ---: | :-: |
| Editor Window: file tree, a tab per file, CodeMirror, status bar | 8 | · |
| Go to File and the File Index | 3 | · |
| Preview Tab | 1 | · |
| Stamp: no overwriting a file an agent changed | 1 | · |
| Diff mode and gutter marks | 3 | · |
| Linked Folders | 3 | · |
| Grammar Catalog | 5 | · |
| Markdown, HTML, SVG and media shown rendered | 2 | · |

### Worktrees

| Feature | Points | |
| --- | ---: | :-: |
| Worktree: make, open and remove one | 5 | · |
| The repo's setup script, run in its own Window | 2 | · |
| Folder Copy | 2 | · |
| Sandboxed Worktree | 5 | · |
| Leftovers | 2 | · |
| `create_worktree`: an agent makes one and moves there | 3 | · |

### Issues

| Feature | Points | |
| --- | ---: | :-: |
| Dev Directory: reading and writing `.dev/` | 3 | · |
| Issue Sources and their config | 2 | · |
| GitHub Issues | 3 | · |
| Local Issues | 2 | · |
| Plane Issues: States, Labels, Assignees, Comments | 8 | · |
| Issues Panel: list and drill-down | 5 | · |
| Timeline | 5 | · |
| State Dropdown and State Pill | 2 | · |
| Time Entries, the Running Entry and In Progress Chips | 3 | · |
| Sentry Issues | 2 | · |

### Browser windows

| Feature | Points | |
| --- | ---: | :-: |
| Page: a browser Window | 8 | · |
| Browser Profiles and Page Profiles | 5 | · |
| Debug Menu and Remote Debugging | 3 | · |
| Select element | 2 | · |
| Downloads | 2 | · |
| Favourites and History | 3 | · |
| Browser keys | 2 | · |

### Workflows

| Feature | Points | |
| --- | ---: | :-: |
| Workflow editor and its Nodes | 8 | · |
| Workflow Templates | 2 | · |
| Triggers | 3 | · |
| Runs and Try | 3 | · |
| Variables | 2 | · |
| Worktree Node | 2 | · |
| `workflow_return` | 1 | · |

### Extras

| Feature | Points | |
| --- | ---: | :-: |
| Database Window: Connections, Saved Queries, Query Results | 8 | · |
| Spreadsheet Files | 2 | · |
| Docker Window | 3 | · |
| Monitor Window | 2 | · |
| News Window and Feeds | 2 | · |
| Calculator Window and its Tape | 1 | · |
| Stack and Port Chips | 3 | · |
| Remote Tunnel | 3 | · |
| Remote Control, Paired Phone and Phone Push | 8 | · |
| Feedback | 1 | · |
| Web App Commands | 2 | · |
