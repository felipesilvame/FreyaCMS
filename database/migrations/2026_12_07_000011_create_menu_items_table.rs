use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("menu_items", |table| {
            table.id();
            table.foreign_id("menu_id").constrained().cascade_on_delete();
            table.foreign_id("parent_id").nullable().references("menu_items").cascade_on_delete();
            table.foreign_id("post_id").nullable().references("posts").cascade_on_delete();
            table.string("label");
            table.string("url").nullable();
            table.boolean("opens_in_new_tab").default(false);
            table.integer("sort_order").default(0);
            table.timestamps();
            table.index(["menu_id", "sort_order"]);
        })
        .await
}
