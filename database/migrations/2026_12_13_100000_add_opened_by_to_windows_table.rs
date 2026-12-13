use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("windows", |table| {
            // Who opened the Window: `user`, or `agent` through open_window. An agent may close only an agent's.
            table.string("opened_by").default("user");
        })
        .await
}
