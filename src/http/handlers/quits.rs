use laravel::prelude::*;

use crate::services::quitting::Quitting;

#[laravel::input]
#[validate(anyone)]
pub struct UnsavedFiles {
    /// Whether any Editor Window holds a file with unsaved edits.
    #[serde(rename = "hasUnsavedFiles")]
    pub has_unsaved_files: bool,
}

/// The page's word on whether quitting must ask about unsaved files first.
pub async fn unsaved(quitting: Inject<Quitting>, Valid(input): Valid<UnsavedFiles>) -> StatusCode {
    quitting.set_has_unsaved_files(input.has_unsaved_files);
    StatusCode::NO_CONTENT
}

/// The page asked about each unsaved file and the user went ahead: tri-code ends.
pub async fn store(quitting: Inject<Quitting>) -> StatusCode {
    quitting.quit();
    StatusCode::NO_CONTENT
}

/// The user cancelled the quit from the page's question.
pub async fn destroy(quitting: Inject<Quitting>) -> StatusCode {
    quitting.cancel();
    StatusCode::NO_CONTENT
}
