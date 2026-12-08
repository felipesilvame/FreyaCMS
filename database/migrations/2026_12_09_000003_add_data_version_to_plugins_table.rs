use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("plugins", |table| {
            table.string("data_version").length(64).nullable().after("previous_version");
        })
        .await?;

    // Plugins already running have their data in place, so their next upgrade step starts from here...
    tx.query("UPDATE plugins SET data_version = version WHERE enabled = true")
        .statement()
        .await?;

    Ok(())
}
