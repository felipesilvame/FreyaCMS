use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("post_revisions", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().references("users").null_on_delete();
            table.string("title");
            table.text("excerpt").nullable();
            table.json("blocks");
            table.timestamps();
            table.index(["post_id", "created_at"]);
        })
        .await
}
