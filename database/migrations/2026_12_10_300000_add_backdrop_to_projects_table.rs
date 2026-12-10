use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("projects", |table| {
            // The Backdrop behind the Project's Windows: one of the presets, or `none` for the plain canvas.
            table.string("background").default("none");
            // How far the canvas colour covers the Backdrop, 0 to 85 percent.
            table.integer("dim").default(0);
        })
        .await
}
