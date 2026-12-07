use app::http::handlers::admin::menus;
use app::models::{Menu, MenuItem, MenuLocation, Post, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn administrators_build_menus_with_nested_items(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let editor = User::factory().editor().create().await?;
    let about = create!(Post::factory().page().published() { author: &admin, title: "About", slug: "about" }).await?;

    app.get("/admin/menus").acting_as(&editor).await.assert_forbidden();

    app.post("/admin/menus")
        .acting_as(&admin)
        .form([("name", "Main"), ("location", "primary")])
        .await
        .assert_redirect();
    let menu = Menu::query().first().await?.expect("menu");
    assert_eq!(menu.location, Some(MenuLocation::Primary));

    app.put(route!(menus::update, &menu)?)
        .acting_as(&admin)
        .json(json!({
            "name": "Main menu",
            "location": "primary",
            "items": [
                { "key": "a", "label": "Home", "url": "/" },
                { "key": "b", "label": "About", "post_id": about.id },
                { "key": "c", "parent_key": "b", "label": "Team", "url": "/about#team", "opens_in_new_tab": true },
                { "key": "d", "label": "External", "url": "https://example.com" }
            ]
        }))
        .await
        .assert_redirect();

    let items = MenuItem::query()
        .filter(MenuItem::menu_id.eq(menu.id))
        .order_by(MenuItem::sort_order)
        .get()
        .await?;
    assert_eq!(items.len(), 4);
    assert_eq!(items[1].post_id, Some(about.id));
    assert_eq!(items[2].parent_id, Some(items[1].id));
    assert!(items[2].opens_in_new_tab);

    app.get("/")
        .await
        .assert_inertia()
        .has_count("menus.primary", 3)
        .equals("menus.primary.1.url", "/about")
        .equals("menus.primary.1.children.0.label", "Team");

    app.get("/admin/menus")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Menus/Index")
        .has_count("menus", 1);

    Ok(())
}

#[laravel::test]
async fn a_location_holds_one_menu_at_a_time(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let first = Menu::factory().at(MenuLocation::Mobile).create().await?;

    app.post("/admin/menus")
        .acting_as(&admin)
        .form([("name", "Second"), ("location", "mobile")])
        .await
        .assert_redirect();

    assert_eq!(Menu::find_or_fail(first.id).await?.location, None);
    assert_eq!(
        Menu::query()
            .filter(Menu::location.eq(MenuLocation::Mobile))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn menu_items_need_a_link_or_a_page(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let menu = Menu::factory().create().await?;

    app.put(route!(menus::update, &menu)?)
        .acting_as(&admin)
        .json(json!({ "name": "Main", "items": [{ "key": "a", "label": "Broken", "url": "javascript:alert(1)" }] }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["items.0.url"]);

    app.delete(route!(menus::destroy, &menu)?)
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.assert_model_missing(&menu).await;

    Ok(())
}
