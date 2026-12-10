use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("settings", |table| {
            // The font for the app's text, by its name; null for the default.
            table.string("interface_font").nullable();
            // The font for the terminals and code, by its name; null for the default.
            table.string("code_font").nullable();
        })
        .await
}
