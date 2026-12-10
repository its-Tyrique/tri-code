use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{Field, RuleError, Sometimes, ValidationRule};

use crate::models::Settings;
use crate::models::settings::THEMES;

#[laravel::input(fills = Settings)]
#[validate(anyone)]
pub struct UpdateSettings {
    #[validate(KnownTheme)]
    pub theme: Sometimes<String>,
    /// The largest gap is 64px (`GAP_MAX`).
    #[validate(min_value(0), max_value(64))]
    pub gap: Sometimes<i64>,
}

/// One of the Themes, so the app never stores a theme the page has no colours for.
pub struct KnownTheme;

impl ValidationRule for KnownTheme {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(id) if THEMES.contains(&id) => Ok(()),
            _ => Err(field.reject("The :attribute must be one of the Themes.")),
        }
    }
}

/// Changes the Theme or the Gap, from the Settings dialog.
pub async fn update(Valid(input): Valid<UpdateSettings>) -> laravel::Result<Redirect> {
    let mut settings = Settings::current().await?;
    update!(settings { ..input }).await?;
    Ok(Redirect::back())
}
