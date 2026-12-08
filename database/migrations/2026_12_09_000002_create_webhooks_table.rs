use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("webhooks", |table| {
            table.id();
            table.string("name").length(100);
            table.string("url").length(500);
            table.string("secret").length(100);
            table.json("events");
            table.boolean("enabled").default(true);
            table.integer("last_status").nullable();
            table.timestamp("last_delivered_at").nullable();
            table.integer("failures").default(0);
            table.timestamps();
        })
        .await
}
