use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("projects", |table| {
            // How much of the Backdrop shows through the Windows, 0 to 85 percent.
            table.integer("transparency").default(0);
            // Whether the Windows blur what is behind them.
            table.boolean("frosted").default(false);
            // Whether the sidebar and bars are transparent too, at the same value.
            table.boolean("transparent_bars").default(false);
        })
        .await
}
