use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("plugin_data", |table| {
            table.id();
            table.foreign_id("plugin_id").references("plugins").cascade_on_delete();
            table.string("key").length(191);
            table.text("value");
            table.timestamps();
            table.unique(["plugin_id", "key"]);
        })
        .await
}
