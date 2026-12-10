/// One of a fixed set of options the page offers for a model's column, such as a Backdrop or a
/// Theme: the id that is stored, and its name in the UI.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Choice {
    pub id: &'static str,
    pub name: &'static str,
}

impl Choice {
    pub(super) const fn new(id: &'static str, name: &'static str) -> Self {
        Self { id, name }
    }

    /// Whether `id` is one of `choices`.
    pub fn offers(choices: &[Choice], id: &str) -> bool {
        choices.iter().any(|choice| choice.id == id)
    }
}
