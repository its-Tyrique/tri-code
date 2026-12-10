use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("settings", |table| {
            // Whether the sidebar is a rail of project chips rather than the full list.
            table.boolean("sidebar_collapsed").default(false);
        })
        .await
}
