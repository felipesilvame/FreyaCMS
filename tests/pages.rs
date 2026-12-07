use app::http::handlers::admin::pages;
use app::models::{Post, PostStatus, SiteSettings, User};
use laravel::model::create;
use laravel::testing::prelude::*;

fn page(title: &str, status: &str) -> serde_json::Value {
    json!({
        "title": title,
        "blocks": [{ "id": "b1", "type": "heading", "level": 2, "text": "About us" }],
        "status": status,
        "menu_order": 1,
    })
}

#[laravel::test]
async fn only_editors_manage_pages(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    let editor = User::factory().editor().create().await?;

    app.get("/admin/pages").acting_as(&author).await.assert_forbidden();
    app.post("/admin/pages")
        .acting_as(&author)
        .json(page("About", "published"))
        .await
        .assert_forbidden();

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(page("About", "published"))
        .await
        .assert_redirect();

    let about = Post::query()
        .filter(Post::slug.eq("about"))
        .first()
        .await?
        .expect("page");
    assert!(about.is_page());
    assert_eq!(about.status, PostStatus::Published);
    assert_eq!(about.menu_order, 1);

    app.get("/admin/pages")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Posts/Index")
        .equals("kind", "page")
        .has_count("posts.data", 1);

    Ok(())
}

#[laravel::test]
async fn pages_are_served_at_the_site_root(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    create!(Post::factory().page().published() { author: &editor, title: "About", slug: "about" }).await?;
    create!(Post::factory().page() { author: &editor, title: "Hidden", slug: "hidden" }).await?;

    app.get("/about")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Site/Post")
        .equals("post.title", "About");
    app.get("/hidden").await.assert_not_found();
    app.get("/blog/about").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_static_front_page_replaces_the_blog_listing(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let home = create!(Post::factory().page().published() { author: &editor, title: "Welcome Home" }).await?;

    app.get("/").await.assert_ok().assert_inertia().component("Site/Blog");

    let mut settings = SiteSettings::load().await?;
    settings.front_page_id = Some(home.id);
    settings.save().await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Site/Post")
        .equals("post.title", "Welcome Home");

    Ok(())
}

#[laravel::test]
async fn editing_a_page_through_the_posts_routes_is_not_found(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let about = create!(Post::factory().page() { author: &editor }).await?;

    app.get(format!("/admin/posts/{}/edit", about.id))
        .acting_as(&editor)
        .await
        .assert_not_found();
    app.get(route!(pages::edit, &about)?)
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("kind", "page");

    Ok(())
}
