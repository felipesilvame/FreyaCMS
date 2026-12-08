use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("posts", |table| {
            table.boolean("show_header").default(true).after("blocks");
            table.boolean("show_navigation").default(true).after("show_header");
            table.boolean("show_footer").default(true).after("show_navigation");
            table.boolean("show_title").default(true).after("show_footer");
            table.string("content_width").length(16).default("normal").after("show_title");
        })
        .await
}
