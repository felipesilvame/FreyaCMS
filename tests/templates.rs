use app::models::{ContentWidth, Post, PostStatus, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

fn frame() -> serde_json::Value {
    json!([
        { "id": "b1", "type": "heading", "level": 2, "text": "Banner" },
        { "id": "slot", "type": "content" },
        { "id": "b2", "type": "paragraph", "html": "Small print" },
    ])
}

async fn template(editor: &User) -> laravel::Result<Post> {
    create!(Post::factory().template() {
        author: editor,
        title: "Landing",
        blocks: frame(),
        show_navigation: false,
        show_title: false,
        content_width: ContentWidth::Wide,
    })
    .await
}

#[laravel::test]
async fn pages_and_posts_render_inside_their_template(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let landing = template(&editor).await?;

    create!(Post::factory().page().published() { author: &editor, slug: "about", template_id: landing.id }).await?;
    create!(Post::factory().published() { author: &editor, slug: "hello", template_id: landing.id }).await?;

    for url in ["/about", "/blog/hello"] {
        app.get(url)
            .await
            .assert_ok()
            .assert_inertia()
            .has_count("post.blocks", 3)
            .equals("post.blocks.0.id", "template-b1")
            .equals("post.blocks.1.id", "b1")
            .equals("post.blocks.2.html", "Small print")
            .equals("post.show_navigation", false)
            .equals("post.show_title", false)
            .equals("post.content_width", "wide");
    }

    Ok(())
}

#[laravel::test]
async fn templates_are_never_public(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let landing = create!(Post::factory().template().published() { author: &editor, slug: "landing" }).await?;

    app.get("/landing").await.assert_not_found();
    app.get("/sitemap.xml").await.assert_ok().assert_dont_see("/landing");
    app.get(format!("/admin/posts/{}/preview", landing.id))
        .acting_as(&editor)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_trashed_template_stops_applying(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let mut landing = template(&editor).await?;
    create!(Post::factory().page().published() { author: &editor, slug: "about", template_id: landing.id }).await?;

    update!(landing {
        status: PostStatus::Trash
    })
    .await?;

    app.get("/about")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("post.blocks", 1)
        .equals("post.show_title", true);

    Ok(())
}

#[laravel::test]
async fn editors_pick_a_template_from_the_pages_marked_as_one(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let landing = template(&editor).await?;
    let plain = create!(Post::factory().page() { author: &editor }).await?;

    let post = |template_id: u64| {
        json!({
            "title": "Hello",
            "blocks": [{ "id": "b1", "type": "paragraph", "html": "Hi" }, { "id": "stray", "type": "content" }],
            "status": "draft",
            "template_id": template_id,
        })
    };

    app.get("/admin/posts/create")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("templates", 1)
        .equals("templates.0.title", "Landing");

    app.post("/admin/posts")
        .acting_as(&editor)
        .json(post(plain.id))
        .await
        .assert_invalid(&["template_id"]);
    app.post("/admin/posts")
        .acting_as(&editor)
        .json(post(landing.id))
        .await
        .assert_redirect();

    let hello = Post::query()
        .filter(Post::slug.eq("hello"))
        .first()
        .await?
        .expect("post");
    assert_eq!(hello.template_id, Some(landing.id));
    assert_eq!(hello.blocks.as_array().map(Vec::len), Some(1));

    Ok(())
}

#[laravel::test]
async fn a_page_saved_as_a_template_keeps_its_content_block_and_no_parent(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let landing = template(&editor).await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(json!({
            "title": "Sidebar",
            "blocks": frame(),
            "status": "draft",
            "is_template": true,
            "template_id": landing.id,
        }))
        .await
        .assert_redirect();

    let sidebar = Post::query()
        .filter(Post::slug.eq("sidebar"))
        .first()
        .await?
        .expect("page");
    assert!(sidebar.is_template);
    assert_eq!(sidebar.template_id, None);
    assert_eq!(sidebar.blocks[1]["type"], "content");

    Ok(())
}
