use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("projects", |table| {
            // How the Git Window merges a pull request: the last way used, `merge` to start.
            table.string("merge_method").default("merge");
        })
        .await
}
