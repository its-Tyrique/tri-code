use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("windows", |table| {
            // The pi session its next launch forks into `agent_session`, once: set when create_worktree
            // moves a pi to a new Worktree, cleared as that launch is built.
            table.string("agent_fork").nullable();
        })
        .await
}
