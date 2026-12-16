use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("windows", |table| {
            // An Editor Window's open files, the one shown and the folders open in its tree, so a restart
            // brings them back. Unsaved edits are never kept here. Null for other kinds.
            table.json("editor_state").nullable();
        })
        .await
}
