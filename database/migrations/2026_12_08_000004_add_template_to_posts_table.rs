use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("posts", |table| {
            table.boolean("is_template").default(false).after("content_width");
            table
                .foreign_id("template_id")
                .nullable()
                .after("is_template")
                .references("posts")
                .null_on_delete();
        })
        .await
}
