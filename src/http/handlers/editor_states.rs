use laravel::model::update;
use laravel::prelude::*;

use super::editor_folders::project_folder;
use crate::models::{EditorState, Window};

#[laravel::input]
#[validate(anyone)]
pub struct UpdateEditorState {
    /// The open files, in tab order, relative to the Project's folder.
    #[serde(rename = "openPaths")]
    pub open_paths: Vec<String>,
    /// The file shown, one of `open_paths`.
    #[serde(rename = "activePath")]
    pub active_path: Option<String>,
    /// The file in the Preview Tab, which the next single click replaces.
    #[serde(rename = "previewPath")]
    pub preview_path: Option<String>,
    /// The tree's open folders.
    #[serde(rename = "expandedFolders")]
    pub expanded_folders: Vec<String>,
}

/// Keeps what an Editor Window has open, so it comes back after a restart. The page saves it as it
/// changes, with a plain request rather than a visit: a tab click shouldn't reload the Canvas.
pub async fn update(mut window: Window, Valid(input): Valid<UpdateEditorState>) -> laravel::Result<Json<EditorState>> {
    project_folder(&window).await?;
    let editor_state = EditorState::new(
        input.open_paths,
        input.active_path,
        input.preview_path,
        input.expanded_folders,
    );
    update!(window {
        editor_state: Some(editor_state.clone())
    })
    .await?;
    Ok(Json(editor_state))
}
