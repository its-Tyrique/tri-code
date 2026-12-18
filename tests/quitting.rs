//! Quitting with unsaved files: the page says whether it has any, and answers the quit it is asked about.

use app::services::page_events::{PageEvent, PageEvents};
use app::services::quitting::Quitting;
use laravel::testing::prelude::*;

#[laravel::test]
async fn unsaved_files_hold_a_quit_until_the_page_answers(app: Application) {
    let quitting = app.resolve::<Quitting>().await;
    let page_events = app.resolve::<PageEvents>().await;
    let mut page = page_events.listen();

    app.put("/unsaved-files")
        .json(json!({ "hasUnsavedFiles": true }))
        .await
        .assert_no_content();
    assert!(!quitting.may_quit(&page_events), "the page asks first");
    assert_eq!(page.try_recv().ok(), Some(PageEvent::QuitRequested));

    app.delete("/quit").await.assert_no_content();
    assert!(
        !quitting.may_quit(&page_events),
        "a cancelled quit asks again next time"
    );

    app.post("/quit").await.assert_no_content();
    assert!(
        quitting.may_quit(&page_events),
        "once the page let it quit, nothing holds it"
    );
}

#[laravel::test]
async fn with_nothing_unsaved_a_quit_goes_ahead(app: Application) {
    let quitting = app.resolve::<Quitting>().await;
    let page_events = app.resolve::<PageEvents>().await;
    let _page = page_events.listen();

    app.put("/unsaved-files")
        .json(json!({ "hasUnsavedFiles": false }))
        .await
        .assert_no_content();
    assert!(quitting.may_quit(&page_events));
}
