use laravel::model::model;
use laravel::time::Timestamp;

/// The Themes the app offers. The Theme is the page's `data-theme`, and dark is the default.
pub const THEMES: [&str; 2] = ["dark", "light"];

/// The largest gap between Windows, in px.
pub const GAP_MAX: i64 = 64;

/// The app's settings: a single row, made by the first launch's migration.
#[model]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub id: u64,
    #[default]
    pub theme: String,
    /// The px between Windows on the Canvas, 0 to 64.
    #[default]
    pub gap: i64,
    /// The font for the app's text, by name; `None` for the default.
    pub interface_font: Option<String>,
    /// The font for the terminals and code, by name; `None` for the default.
    pub code_font: Option<String>,
    /// Whether the sidebar is a rail of project chips rather than the full list.
    #[default]
    pub sidebar_collapsed: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Settings {
    /// The app's settings. The first launch's migration makes the one row, so it is always there.
    pub async fn current() -> laravel::Result<Settings> {
        Settings::find_or_fail(1).await
    }
}
