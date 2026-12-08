use app::models::{Category, Post, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}

#[laravel::test]
async fn the_api_lists_published_posts_and_nothing_else(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    let rust = create!(Category::factory() { name: "Rust", slug: "rust" }).await?;
    let post =
        create!(Post::factory().published() { author: &author, title: "Borrowing explained", slug: "borrowing" })
            .await?;
    post.categories().attach(&rust).await?;
    create!(Post::factory().published() { author: &author, title: "Older news", published_at: laravel::now().minus(3.days()) }).await?;
    create!(Post::factory() { author: &author, title: "Draft" }).await?;
    create!(Post::factory().scheduled() { author: &author, title: "Scheduled" }).await?;
    create!(Post::factory().page().published() { author: &author, title: "About", slug: "about" }).await?;
    create!(Post::factory().template().published() { author: &author, title: "A template", slug: "a-template" })
        .await?;

    app.get("/api/v1/posts")
        .await
        .assert_ok()
        .assert_json_path("total", 2)
        .assert_json_path("data.0.title", "Borrowing explained")
        .assert_json_path("data.0.author", author.name.as_str())
        .assert_json_path("data.0.categories.0.slug", "rust")
        .assert_json_path("data.1.title", "Older news")
        .assert_json_missing_path("data.0.blocks");
    app.get("/api/v1/posts?category=rust")
        .await
        .assert_json_path("total", 1);
    app.get("/api/v1/posts?q=older&per_page=1")
        .await
        .assert_json_path("total", 1)
        .assert_json_path("data.0.title", "Older news");
    // A page size out of range falls back to the usual one.
    app.get("/api/v1/posts?per_page=500")
        .await
        .assert_json_path("per_page", 10);

    app.get("/api/v1/posts/borrowing")
        .await
        .assert_ok()
        .assert_json_path("slug", "borrowing")
        .assert_json_path("blocks.0.type", "paragraph");
    app.get("/api/v1/posts/about").await.assert_not_found();
    app.get("/api/v1/posts/draft").await.assert_not_found();

    app.get("/api/v1/pages")
        .await
        .assert_ok()
        .assert_json_count(1)
        .assert_json_path("0.title", "About");
    app.get("/api/v1/pages/about")
        .await
        .assert_ok()
        .assert_json_path("kind", "page");
    app.get("/api/v1/pages/a-template").await.assert_not_found();

    app.get("/api/v1/categories")
        .await
        .assert_ok()
        .assert_json_path("0.slug", "rust");
    app.get("/api/v1/tags").await.assert_ok().assert_json_count(0);
    app.get("/api/v1/menus").await.assert_ok();
    app.get("/api/v1/site")
        .await
        .assert_ok()
        .assert_json_structure(["title", "url", "theme"]);

    // The API only reads.
    app.post("/api/v1/posts")
        .json(json!({ "title": "Nope" }))
        .await
        .assert_status(405);
    app.get("/api/v1/users").await.assert_not_found();

    Ok(())
}
