use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("menus", |table| {
            table.id();
            table.string("name");
            table.string("location").length(32).nullable().unique();
            table.timestamps();
        })
        .await
}
