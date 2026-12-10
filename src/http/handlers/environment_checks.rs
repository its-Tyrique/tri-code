use laravel::prelude::*;

use crate::models::Environment;
use crate::services::execution;

/// Retry: runs the Environment's connection test again.
pub async fn store(mut environment: Environment) -> laravel::Result<Redirect> {
    execution::check_connection(&mut environment).await?;

    Ok(Redirect::back())
}
