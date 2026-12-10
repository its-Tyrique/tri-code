use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{Field, Rule, RuleError, Rules, Sometimes, ValidatesRequest, ValidationRule};

use crate::models::Settings;
use crate::models::settings::{GAP_MAX, THEMES};

#[laravel::input(fills = Settings)]
pub struct UpdateSettings {
    #[validate(KnownTheme)]
    pub theme: Sometimes<String>,
    /// Up to `GAP_MAX`, added in `rules`.
    #[validate(min_value(0))]
    pub gap: Sometimes<i64>,
    /// A font's name, or empty (null) for the default.
    #[validate(max_length(80), FontName)]
    #[serde(rename = "interfaceFont")]
    pub interface_font: Sometimes<Option<String>>,
    #[validate(max_length(80), FontName)]
    #[serde(rename = "codeFont")]
    pub code_font: Sometimes<Option<String>>,
    /// Sent as `sidebarCollapsed` by the page.
    #[serde(rename = "sidebarCollapsed")]
    pub sidebar_collapsed: Sometimes<bool>,
}

impl ValidatesRequest for UpdateSettings {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    // `#[validate]` takes only literals, so the limit the page is also given is added here.
    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules.field("gap", [Rule::max_value(GAP_MAX)]))
    }
}

/// A font's name: quotes, brackets and semicolons would break the CSS it's written into.
pub struct FontName;

impl ValidationRule for FontName {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let breaks_css = |char: char| "\"';{}\\<>\n\r\x0c".contains(char);
        match field.value.and_then(|value| value.as_str()) {
            Some(name) if name.contains(breaks_css) => Err(field.reject("The :attribute is not a font name.")),
            _ => Ok(()),
        }
    }
}

/// One of the Themes, so the app never stores a theme the page has no colours for.
pub struct KnownTheme;

impl ValidationRule for KnownTheme {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(id) if THEMES.iter().any(|theme| theme.id == id) => Ok(()),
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
