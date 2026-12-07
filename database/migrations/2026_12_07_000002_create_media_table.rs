use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("media", |table| {
            table.id();
            table.foreign_id("user_id").nullable().references("users").null_on_delete();
            table.string("disk").length(32).default("public");
            table.string("path");
            table.string("file_name");
            table.string("mime_type").length(127);
            table.string("kind").length(16);
            table.big_integer("size").unsigned();
            table.integer("width").unsigned().nullable();
            table.integer("height").unsigned().nullable();
            table.string("title").nullable();
            table.string("alt").nullable();
            table.text("caption").nullable();
            table.timestamps();
            table.index(["kind", "created_at"]);
        })
        .await
}
