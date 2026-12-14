use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("windows", |table| {
            // The conversation of the agent its Terminal runs, so a new process carries it on. Checked
            // again (`AgentSession::parse`) before it reaches a command line.
            table.string("agent_session").nullable();
        })
        .await
}
