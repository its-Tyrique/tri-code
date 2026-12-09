use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The open Project is the one opened last, so removing it leaves none open.
    tx.schema()
        .alter("projects", |table| {
            table.timestamp("opened_at").nullable();
        })
        .await
}
