use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("settings", |table| {
            table.id();
            // The Theme: `dark` or `light`.
            table.string("theme").default("dark");
            // The px between Windows on the Canvas, 0 to 64.
            table.integer("gap").default(12);
            table.timestamps();
        })
        .await?;

    // One row, made at the first launch: the app edits it rather than adding rows.
    tx.query(
        "insert into settings (theme, gap, created_at, updated_at) \
         values ('dark', 12, current_timestamp, current_timestamp)",
    )
    .statement()
    .await?;

    Ok(())
}
