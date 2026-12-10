mod environment;
pub mod project;
pub mod settings;
mod user;
mod window;

pub use environment::Environment;

/// One of a fixed set of options the page offers: the id that is stored, and its name in the UI.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Choice {
    pub id: &'static str,
    pub name: &'static str,
}

impl Choice {
    const fn new(id: &'static str, name: &'static str) -> Self {
        Self { id, name }
    }
}
pub use project::Project;
pub use settings::Settings;
pub use user::{User, UserFactory};
pub use window::{Window, WindowKind};
