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
