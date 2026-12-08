use app::http::handlers::admin::pages;
use app::models::{ContentWidth, Post, PostStatus, SiteSettings, User};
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

#[laravel::test]
async fn pages_choose_their_layout_and_arrange_blocks_in_columns(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    let mut landing = page("Landing", "published");
    landing["show_header"] = json!(false);
    landing["show_navigation"] = json!(false);
    landing["show_title"] = json!(false);
    landing["content_width"] = json!("wide");
    landing["blocks"] = json!([{
        "id": "c1",
        "type": "columns",
        "columns": [
            { "id": "left", "blocks": [{ "id": "h", "type": "heading", "level": 2, "text": "Hello" }] },
            { "id": "right", "blocks": [{ "id": "p", "type": "paragraph", "html": "Side<script>x()</script>" }] },
        ],
    }]);

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(landing)
        .await
        .assert_redirect();

    let page = Post::query()
        .filter(Post::slug.eq("landing"))
        .first()
        .await?
        .expect("page");
    assert!(!page.show_header);
    assert!(!page.show_navigation);
    assert!(page.show_footer);
    assert!(!page.show_title);
    assert_eq!(page.content_width, ContentWidth::Wide);
    assert_eq!(page.blocks[0]["columns"][1]["blocks"][0]["html"], "Side");
    assert_eq!(page.excerpt.as_deref(), Some("Hello Side"));

    app.get("/landing")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Site/Post")
        .equals("post.show_header", false)
        .equals("post.content_width", "wide")
        .has_count("post.blocks.0.columns", 2);

    Ok(())
}

#[laravel::test]
async fn pages_show_every_part_of_the_layout_unless_told_otherwise(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(page("Plain", "draft"))
        .await
        .assert_redirect();

    let page = Post::query()
        .filter(Post::slug.eq("plain"))
        .first()
        .await?
        .expect("page");
    assert!(page.show_header && page.show_navigation && page.show_footer && page.show_title);
    assert_eq!(page.content_width, ContentWidth::Normal);

    Ok(())
}

#[laravel::test]
async fn columns_cannot_nest_or_exceed_three(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let column = json!({ "id": "c", "blocks": [] });

    let mut four = page("Four", "draft");
    four["blocks"] = json!([{ "id": "c1", "type": "columns", "columns": [column, column, column, column] }]);

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(four)
        .await
        .assert_unprocessable()
        .assert_invalid(&["blocks"]);

    let mut nested = page("Nested", "draft");
    nested["blocks"] = json!([{
        "id": "c1",
        "type": "columns",
        "columns": [{ "id": "a", "blocks": [{ "id": "c2", "type": "columns", "columns": [column] }] }],
    }]);

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(nested)
        .await
        .assert_unprocessable()
        .assert_invalid(&["blocks"]);

    assert_eq!(Post::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn blocks_left_empty_in_the_editor_still_save(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    let mut draft = page("Draft", "draft");
    draft["blocks"] = json!([{
        "id": "c1",
        "type": "columns",
        "columns": [
            { "id": "a", "blocks": [{ "id": "p", "type": "paragraph", "html": "" }] },
            { "id": "b", "blocks": [{ "id": "l", "type": "list", "ordered": false, "items": [""] }] },
        ],
    }]);

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(draft)
        .await
        .assert_redirect();

    let page = Post::query()
        .filter(Post::slug.eq("draft"))
        .first()
        .await?
        .expect("page");
    assert_eq!(page.blocks[0]["columns"][0]["blocks"][0]["html"], "");
    assert_eq!(page.blocks[0]["columns"][1]["blocks"][0]["items"][0], "");

    Ok(())
}
