use laravel::prelude::*;

use crate::models::Project;
use crate::services::worktrees::{self, Scan};

/// Reads which checkouts the repo has: new ones in `<repo>.worktrees/` become Worktree rows, and
/// each row says its branch or that its folder is gone. A Worktree has no Worktrees of its own.
pub async fn store(project: Project) -> laravel::Result<Json<Scan>> {
    if project.parent_id.is_some() {
        return Err(laravel::abort(404));
    }
    Ok(Json(worktrees::scan(&project).await?))
}
