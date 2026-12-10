use app::models::Settings;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_new_install_has_the_dark_theme_and_a_12px_gap(_app: Application) -> laravel::Result<()> {
    let settings = Settings::current().await?;

    assert_eq!(settings.theme, "dark");
    assert_eq!(settings.gap, 12);
    Ok(())
}

#[laravel::test]
async fn a_chosen_theme_and_gap_are_saved(app: Application) -> laravel::Result<()> {
    app.patch("/settings")
        .from("/")
        .json(json!({ "theme": "light", "gap": 20 }))
        .await
        .assert_redirect_back_without_errors();

    let settings = Settings::current().await?;
    assert_eq!(settings.theme, "light");
    assert_eq!(settings.gap, 20);
    Ok(())
}

#[laravel::test]
async fn a_theme_that_is_not_offered_is_refused(app: Application) -> laravel::Result<()> {
    app.patch("/settings")
        .from("/")
        .json(json!({ "theme": "solarized" }))
        .await
        .assert_invalid(&["theme"]);

    assert_eq!(Settings::current().await?.theme, "dark");
    Ok(())
}

#[laravel::test]
async fn a_gap_above_64px_is_refused(app: Application) -> laravel::Result<()> {
    app.patch("/settings")
        .from("/")
        .json(json!({ "gap": 65 }))
        .await
        .assert_invalid(&["gap"]);

    assert_eq!(Settings::current().await?.gap, 12);
    Ok(())
}

#[laravel::test]
async fn the_workspace_page_carries_the_settings(app: Application) -> laravel::Result<()> {
    app.patch("/settings")
        .from("/")
        .json(json!({ "theme": "light", "gap": 20 }))
        .await
        .assert_redirect_back_without_errors();

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Workspace")
        .equals("settings.theme", "light")
        .equals("settings.gap", 20);
    Ok(())
}

#[laravel::test]
async fn the_fonts_default_to_the_app_stacks(_app: Application) -> laravel::Result<()> {
    let settings = Settings::current().await?;

    assert_eq!(settings.interface_font, None);
    assert_eq!(settings.code_font, None);
    Ok(())
}

#[laravel::test]
async fn a_chosen_font_is_saved_and_an_empty_one_goes_back_to_the_default(app: Application) -> laravel::Result<()> {
    app.patch("/settings")
        .from("/")
        .json(json!({ "interfaceFont": "Iosevka", "codeFont": "Fira Code" }))
        .await
        .assert_redirect_back_without_errors();

    let settings = Settings::current().await?;
    assert_eq!(settings.interface_font.as_deref(), Some("Iosevka"));
    assert_eq!(settings.code_font.as_deref(), Some("Fira Code"));

    app.patch("/settings")
        .from("/")
        .json(json!({ "codeFont": "" }))
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(Settings::current().await?.code_font, None);
    Ok(())
}

#[laravel::test]
async fn a_font_name_that_would_break_the_style_is_refused(app: Application) -> laravel::Result<()> {
    app.patch("/settings")
        .from("/")
        .json(json!({ "interfaceFont": "Evil\"; background: red" }))
        .await
        .assert_invalid(&["interfaceFont"]);

    assert_eq!(Settings::current().await?.interface_font, None);
    Ok(())
}

#[laravel::test]
async fn a_code_font_name_with_a_line_break_is_refused(app: Application) -> laravel::Result<()> {
    app.patch("/settings")
        .from("/")
        .json(json!({ "codeFont": "Fira\rCode" }))
        .await
        .assert_invalid(&["codeFont"]);

    assert_eq!(Settings::current().await?.code_font, None);
    Ok(())
}

#[laravel::test]
async fn the_sidebar_starts_open_and_its_collapse_is_saved(app: Application) -> laravel::Result<()> {
    assert!(!Settings::current().await?.sidebar_collapsed);

    app.patch("/settings")
        .from("/")
        .json(json!({ "sidebarCollapsed": true }))
        .await
        .assert_redirect_back_without_errors();

    assert!(Settings::current().await?.sidebar_collapsed);
    Ok(())
}

#[laravel::test]
async fn a_gap_of_exactly_64px_is_taken(app: Application) -> laravel::Result<()> {
    app.patch("/settings")
        .from("/")
        .json(json!({ "gap": 64 }))
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(Settings::current().await?.gap, 64);
    Ok(())
}
