use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("categories", |table| {
            table.id();
            table.foreign_id("parent_id").nullable().references("categories").null_on_delete();
            table.string("name");
            table.string("slug").unique();
            table.text("description").nullable();
            table.timestamps();
        })
        .await
}
