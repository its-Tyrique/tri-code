use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("environments", |table| {
            // Why the last connection test failed; null when it passed or never ran.
            table.text("problem").nullable();
            table.timestamp("checked_at").nullable();
        })
        .await
}
