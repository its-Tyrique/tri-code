# A Terminal Host of another version is replaced, and its agents resume

The Terminal Host owns every PTY so Terminals outlive the app. When a new build changes the messages between the app and the host, it bumps `terminal_host::PROTOCOL`, and the host left running from the last build can no longer serve it. Until now the old host refused the new app, and every Window showed an error until the host exited, which it only does once it has no Terminals. Decided with the user on 2026-12-14 (ticket "Agent resume"), as the old app on `main` does:

- **The app stops a host of another version and starts a new one.** The host's info file says its `protocol` and `pid`. On connecting, an app that finds another protocol sends `Shutdown` (the host ends every Terminal and exits), and ends the process by its id if it is still there after two seconds. `Shutdown` and `Info` carry no protocol and keep their shape in every version, so any later host can be stopped this way.
- **Agents carry on in the new host.** A claude Window is started with `--resume <its session>`, which its `SessionStart` hook reported to `POST /sessions`. A pi Window always starts with `--session-id <its id>`. Session ids are checked on the way in and again before they reach a command line.

## Consequences

- A plain shell loses its scrollback and anything running in it, such as a dev server, when a build bumps the protocol. Agents lose nothing but their process.
- Not chosen: running both hosts side by side. The old host's Windows would still be unreachable, since the app can't speak its protocol, and the app would track two hosts.
- A host from before `Shutdown` and `pid` (protocol 1) reads as protocol 1, so it is replaced only once the protocol is bumped. If it still runs then, it can't be told to stop, and it lingers until its Terminals end.
