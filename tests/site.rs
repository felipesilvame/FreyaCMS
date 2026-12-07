use app::models::{Post, SiteSettings, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_blog_lists_only_live_posts_newest_first(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    create!(Post::factory().published() { author: &author, title: "Older", published_at: laravel::now().minus(2.days()) }).await?;
    create!(Post::factory().published() { author: &author, title: "Newer", published_at: laravel::now().minus(1.day()) }).await?;
    create!(Post::factory() { author: &author, title: "Draft" }).await?;
    create!(Post::factory().scheduled() { author: &author, title: "Scheduled" }).await?;
    create!(Post::factory().trashed() { author: &author, title: "Trashed" }).await?;
    create!(Post::factory().page().published() { author: &author, title: "A Page" }).await?;

    app.get("/blog")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Site/Blog")
        .has_count("posts.data", 2)
        .equals("posts.data.0.title", "Newer")
        .equals("posts.data.1.title", "Older")
        .has("site")
        .has("menus");

    app.get("/blog?q=old")
        .await
        .assert_inertia()
        .has_count("posts.data", 1)
        .equals("filters.q", "old");

    Ok(())
}

#[laravel::test]
async fn posts_render_with_seo_metadata(app: Application) -> laravel::Result<()> {
    let mut settings = SiteSettings::load().await?;
    settings.site_title = "Rusty Blog".to_owned();
    settings.save().await?;

    let author = User::factory().author().create().await?;
    let post = create!(Post::factory().published() {
        author: &author,
        title: "Hello World",
        slug: "hello-world",
        meta_description: "The very first post.",
    })
    .await?;

    app.get("/blog/hello-world")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Site/Post")
        .equals("post.id", post.id)
        .equals("post.author.name", &author.name)
        .equals("preview", false);

    app.get("/blog/hello-world")
        .await
        .assert_head()
        .title("Hello World · Rusty Blog")
        .meta("description", "The very first post.")
        .meta("og:type", "article")
        .schema("Article")
        .has("canonical");

    app.get("/blog/not-here").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_feed_and_sitemap_list_public_content(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    create!(Post::factory().published() { author: &author, title: "Feed Me & More", slug: "feed-me" }).await?;
    create!(Post::factory().page().published() { author: &author, title: "About", slug: "about" }).await?;
    create!(Post::factory() { author: &author, title: "Hidden Draft", slug: "hidden-draft" }).await?;

    app.get("/feed")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "application/rss+xml")
        .assert_see("Feed Me &amp; More")
        .assert_see("/blog/feed-me")
        .assert_dont_see("Hidden Draft");

    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "application/xml")
        .assert_see("/blog/feed-me")
        .assert_see("/about")
        .assert_dont_see("hidden-draft");

    Ok(())
}

#[laravel::test]
async fn the_dashboard_greets_every_role(app: Application) -> laravel::Result<()> {
    let subscriber = User::factory().create().await?;
    let editor = User::factory().editor().create().await?;
    Post::factory().count(2).for_(Post::author, &editor).create().await?;

    app.get("/admin")
        .acting_as(&subscriber)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Dashboard")
        .equals("auth.can.posts", false);
    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("stats.posts", 2)
        .equals("auth.can.posts", true)
        .equals("auth.can.users", false)
        .has_count("recent_posts", 2);

    Ok(())
}
