use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("comments", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().references("users").null_on_delete();
            table.foreign_id("parent_id").nullable().references("comments").cascade_on_delete();
            table.string("author_name");
            table.string("author_email").nullable();
            table.string("author_url").nullable();
            table.text("body");
            table.string("status").length(16).default("pending");
            table.string("ip_address").length(45).nullable();
            table.timestamps();
            table.index(["post_id", "status", "created_at"]);
            table.index(["status", "created_at"]);
        })
        .await
}
