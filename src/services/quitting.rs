//! Quitting tri-code with unsaved files in an Editor Window: the desktop binary holds the quit while
//! the page asks "Save changes to <name>?" about each, then the page quits or cancels.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use laravel::container::singleton;

use super::page_events::{PageEvent, PageEvents};

/// What the server knows of the page's unsaved files, and whether it is asking about them now.
#[derive(Default)]
pub struct Quitting {
    /// The page says an Editor Window holds a file with unsaved edits.
    has_unsaved_files: AtomicBool,
    /// The page was asked and hasn't answered yet.
    is_asking: AtomicBool,
    /// How the desktop binary ends tri-code; none in tests and commands.
    exit: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

#[singleton]
async fn quitting() -> laravel::Result<Quitting> {
    Ok(Quitting::default())
}

impl Quitting {
    /// The page's word on whether any Editor Window has unsaved edits.
    pub fn set_has_unsaved_files(&self, has_unsaved_files: bool) {
        self.has_unsaved_files.store(has_unsaved_files, Ordering::SeqCst);
    }

    /// The user asked to quit: whether tri-code may go now. With unsaved files it may not: the page
    /// is told to ask about them, and quits or cancels when the user has answered. A second quit
    /// while the page is asking goes ahead, so a page that never answers can't keep tri-code open,
    /// and so does one with no page listening.
    pub fn may_quit(&self, page_events: &PageEvents) -> bool {
        if !self.has_unsaved_files.load(Ordering::SeqCst) || self.is_asking.swap(true, Ordering::SeqCst) {
            return true;
        }
        if page_events.tell(PageEvent::QuitRequested) == 0 {
            return true;
        }
        false
    }

    /// The desktop binary's way to end tri-code, for `quit`.
    pub fn set_exit(&self, exit: impl Fn() + Send + Sync + 'static) {
        let _ = self.exit.set(Box::new(exit));
    }

    /// The page dealt with its unsaved files: tri-code ends.
    pub fn quit(&self) {
        self.has_unsaved_files.store(false, Ordering::SeqCst);
        if let Some(exit) = self.exit.get() {
            exit();
        }
    }

    /// The user cancelled the quit: the next one asks again.
    pub fn cancel(&self) {
        self.is_asking.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_unsaved_quits_at_once() {
        let events = PageEvents::new();
        let _page = events.listen();
        assert!(Quitting::default().may_quit(&events));
    }

    #[test]
    fn unsaved_files_ask_the_page_first_and_a_second_quit_goes_ahead() {
        let events = PageEvents::new();
        let mut page = events.listen();
        let quitting = Quitting::default();
        quitting.set_has_unsaved_files(true);

        assert!(!quitting.may_quit(&events));
        assert_eq!(page.try_recv().ok(), Some(PageEvent::QuitRequested));
        assert!(
            quitting.may_quit(&events),
            "a page that doesn't answer can't keep tri-code open"
        );
    }

    #[test]
    fn a_cancelled_quit_asks_again_next_time() {
        let events = PageEvents::new();
        let _page = events.listen();
        let quitting = Quitting::default();
        quitting.set_has_unsaved_files(true);

        assert!(!quitting.may_quit(&events));
        quitting.cancel();
        assert!(!quitting.may_quit(&events));
    }

    #[test]
    fn with_no_page_to_ask_tri_code_quits() {
        let quitting = Quitting::default();
        quitting.set_has_unsaved_files(true);
        assert!(quitting.may_quit(&PageEvents::new()));
    }
}
