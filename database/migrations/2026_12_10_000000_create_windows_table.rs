use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("windows", |table| {
            table.id();
            table.foreign_id("project_id").constrained().cascade_on_delete();
            // One of the Project's four workspaces, 0 to 3.
            table.integer("workspace").default(0);
            // Tiling order within the Project.
            table.integer("position");
            table.string("command").default("shell");
            table.string("label").nullable();
            // A workspace's focused Window is the one on it focused last.
            table.timestamp("focused_at").nullable();
            table.timestamps();
            table.index(["project_id", "workspace", "position"]);
        })
        .await?;

    // The workspace the Canvas shows for the Project.
    tx.schema()
        .alter("projects", |table| {
            table.integer("workspace").default(0);
        })
        .await
}
