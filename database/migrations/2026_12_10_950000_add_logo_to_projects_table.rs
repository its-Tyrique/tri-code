use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("projects", |table| {
            // The logo the sidebar shows, a file in the Project's folder; null is the Auto icon.
            table.string("logo").nullable();
        })
        .await
}
