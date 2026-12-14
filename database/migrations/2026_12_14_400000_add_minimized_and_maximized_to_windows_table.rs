use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("windows", |table| {
            // Off the Canvas since then, keeping its place in tiling order; focusing it brings it back.
            table.timestamp("minimized_at").nullable();
            // Fills its workspace's Canvas while it is the focused Window there.
            table.boolean("is_maximized").default(false);
        })
        .await
}
