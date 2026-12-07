use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("category_post", |table| {
            table.id();
            table.foreign_id("category_id").constrained().cascade_on_delete();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.unique(["category_id", "post_id"]);
        })
        .await
}
