//! The Commands a new Window can run. Fixed for now; the old app's Commands Window, which edits
//! them, comes later, and then they move to the database.

use serde::Serialize;

/// What a Window runs: a login shell, or a program typed into one.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Command {
    pub id: &'static str,
    pub name: &'static str,
    /// The command line; empty is the login shell alone.
    pub command: &'static str,
    /// A lucide icon name, as `@lucide/svelte` exports it.
    pub icon: &'static str,
}

/// The old app's defaults, in menu order.
pub const COMMANDS: [Command; 3] = [
    Command {
        id: "shell",
        name: "shell",
        command: "",
        icon: "SquareTerminal",
    },
    Command {
        id: "claude",
        name: "claude",
        command: "claude",
        icon: "Asterisk",
    },
    Command {
        id: "pi",
        name: "pi",
        command: "pi",
        icon: "Pi",
    },
];

/// The login shell: a Window's Command when none is chosen, or when its own is gone from config.
pub const SHELL: &Command = &COMMANDS[0];

/// The Command of a new Worktree's setup window: its repo's setup script, run once in the checkout.
/// Not in the menu; its window closes when the script succeeds.
pub const SETUP: &str = "setup";

/// The Command with this id, if there is one.
pub fn find(id: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| command.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_is_a_login_shell_and_ids_are_unique() {
        assert_eq!(find("shell").map(|shell| shell.command), Some(""));
        assert_eq!(SHELL.id, "shell");
        assert!(find("emacs").is_none());
        for (index, command) in COMMANDS.iter().enumerate() {
            assert!(COMMANDS[index + 1..].iter().all(|other| other.id != command.id));
        }
    }
}
