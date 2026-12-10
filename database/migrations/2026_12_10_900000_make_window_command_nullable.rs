use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("windows", |table| {
            // Only a terminal Window runs a Command; the Git Window has none (ADR 0002).
            table.string("command").nullable().change();
        })
        .await?;

    tx.query("UPDATE windows SET command = NULL WHERE kind <> 'terminal'")
        .statement()
        .await?;
    Ok(())
}
