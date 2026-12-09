use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("environments", |table| {
            table.id();
            table.string("name");
            // An ssh destination; Local has none.
            table.string("destination").nullable().unique();
            table.integer("position").default(0);
            table.boolean("collapsed").default(false);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("projects", |table| {
            table.id();
            table.foreign_id("environment_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("path");
            table.integer("position").default(0);
            table.timestamps();
            table.unique(["environment_id", "path"]);
        })
        .await?;

    // Local exists from the first launch, so there is always somewhere to add a Project.
    tx.query(
        "insert into environments (name, position, collapsed, created_at, updated_at) \
         values ('Local', 0, 0, current_timestamp, current_timestamp)",
    )
    .statement()
    .await?;

    Ok(())
}
