//! tri-code's own window on the desktop, as the server sees it: whether the user is looking at it, and
//! how to reach them when they aren't. Only the desktop binary has one; tests and commands don't.

use std::sync::Arc;

use tokio::sync::oneshot;

/// What the desktop binary does with its window for the server.
pub trait Shell: Send + Sync {
    /// Whether tri-code's window has the keyboard: the user is looking at it.
    fn is_in_front(&self) -> bool;

    /// Shows a notification from the OS. The receiver hears once when the user clicks it, and is
    /// dropped unheard when they dismiss it or it can't be shown.
    fn notify(&self, title: &str, message: &str) -> oneshot::Receiver<()>;

    /// Unminimises tri-code's window and brings it in front of other apps.
    fn bring_forward(&self);
}

/// The window the server reaches the user through. `None` without one, as in tests and commands, and on
/// systems where the binary shows no notifications of its own: there every notice is a toast.
#[derive(Clone)]
pub struct AppWindow {
    shell: Option<Arc<dyn Shell>>,
}

impl AppWindow {
    pub fn none() -> Self {
        Self { shell: None }
    }

    pub fn new(shell: Arc<dyn Shell>) -> Self {
        Self { shell: Some(shell) }
    }

    /// The shell, when tri-code is in the background and a notice should be a notification from the OS.
    pub fn in_background(&self) -> Option<Arc<dyn Shell>> {
        self.shell.clone().filter(|shell| !shell.is_in_front())
    }
}
