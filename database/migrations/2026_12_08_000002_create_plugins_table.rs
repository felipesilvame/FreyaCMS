use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("plugins", |table| {
            table.id();
            table.string("slug").length(64).unique();
            table.string("name").length(100);
            table.string("version").length(64);
            table.string("source").length(16);
            table.string("repository").nullable();
            table.boolean("enabled").default(false);
            table.json("manifest");
            table.json("approved_permissions");
            table.json("settings");
            table.string("previous_version").length(64).nullable();
            table.timestamps();
        })
        .await
}
