use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("role").length(32).default("subscriber").after("email");
            table.text("bio").nullable().after("role");
        })
        .await
}
