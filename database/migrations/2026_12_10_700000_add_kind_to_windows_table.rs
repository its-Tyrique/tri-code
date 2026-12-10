use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("windows", |table| {
            // What the Window shows: `terminal` (a shell or Command) or `git` (the Git Window). See ADR 0002.
            table.string("kind").default("terminal");
        })
        .await
}
