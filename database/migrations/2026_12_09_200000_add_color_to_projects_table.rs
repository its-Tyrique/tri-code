use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A Project's own colour: its avatar, and the app's primary colour while it is open.
    tx.schema()
        .alter("projects", |table| {
            table.string("color").default("#7aa2f7");
        })
        .await
}
