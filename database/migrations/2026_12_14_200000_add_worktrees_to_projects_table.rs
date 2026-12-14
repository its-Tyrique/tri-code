use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("projects", |table| {
            // A Worktree is a Project under its repo's: another checkout of it, on its own branch.
            table.foreign_id("parent_id").nullable().references("projects").cascade_on_delete();
            // The branch it was made for; git's own word is read again each time.
            table.string("branch").nullable();
            // A Folder Copy (ADR 0003) rather than a git worktree.
            table.boolean("copy").default(false);
            // The user's name for a Worktree, shown with ◆ in place of its branch.
            table.string("title").nullable();
            // On a repo's Project: what its next Worktree starts with.
            table.string("branch_prefix").nullable();
            table.text("setup").nullable();
            // The ignored files to copy into a new checkout, one pattern per line.
            table.text("copy_ignored").nullable();
        })
        .await
}
