use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("window_tokens", |table| {
            table.id();
            // One token per Window, kept for the Window's life: its Terminal outlives the app, and so must the token it was started with.
            table.foreign_id("window_id").constrained().cascade_on_delete();
            table.unique(["window_id"]);
            table.string("token").unique();
            table.timestamps();
        })
        .await
}
