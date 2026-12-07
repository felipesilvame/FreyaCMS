use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("posts", |table| {
            table.id();
            table.foreign_id("author_id").references("users").cascade_on_delete();
            table.foreign_id("featured_media_id").nullable().references("media").null_on_delete();
            table.string("kind").length(16).default("post");
            table.string("status").length(16).default("draft");
            table.string("title");
            table.string("slug");
            table.text("excerpt").nullable();
            table.json("blocks");
            table.string("meta_title").nullable();
            table.text("meta_description").nullable();
            table.boolean("comments_enabled").default(true);
            table.integer("menu_order").default(0);
            table.timestamp("published_at").nullable();
            table.timestamps();
            table.unique(["kind", "slug"]);
            table.index(["kind", "status", "published_at"]);
        })
        .await
}
