use std::path::{Path, PathBuf};

use laravel::http::File;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Environment, Project};
use crate::services::logos;

/// The logos a Project's folder offers, and the Auto icon tri-code would pick.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogoList {
    /// The Auto icon's file, when the folder has a curated logo.
    pub auto: Option<String>,
    /// Every logo the folder offers, the likely ones first.
    pub logos: Vec<String>,
}

#[laravel::query]
pub struct LogoFilter {
    /// A logo to serve instead of the Project's own choice, for the picker's previews.
    pub file: Option<String>,
}

/// The logos the Appearance panel offers for the Project's icon. Found on local folders for now.
pub async fn index(project: Project) -> laravel::Result<Json<LogoList>> {
    let root = local_root(&project).await?;
    Ok(Json(LogoList {
        auto: logos::auto(&root),
        logos: logos::candidates(&root),
    }))
}

/// The Project's logo, its chosen file or the Auto icon. Only a logo the folder really has is served; anything
/// else is a 404, which the sidebar answers with the first letter.
pub async fn show(project: Project, Query(filter): Query<LogoFilter>) -> laravel::Result<File> {
    let root = local_root(&project).await?;
    let file = match filter.file.or(project.logo.clone()) {
        Some(file) => file,
        None => logos::auto(&root).ok_or_else(|| laravel::abort(404))?,
    };
    let path = logos::resolve(&root, &file).ok_or_else(|| laravel::abort(404))?;
    Ok(File::new(path))
}

/// The Project's folder, when it is on this computer: a logo over ssh is not read yet.
async fn local_root(project: &Project) -> laravel::Result<PathBuf> {
    let environment = Environment::find_or_fail(project.environment_id).await?;
    if environment.destination.is_some() {
        return Err(laravel::abort_with(501, "Logos are found in local folders for now."));
    }
    Ok(Path::new(&project.path).to_path_buf())
}
