use app::http::handlers::admin::{categories, tags};
use app::models::{Category, Post, Tag, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn editors_manage_categories(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let author = User::factory().author().create().await?;

    app.post("/admin/categories")
        .acting_as(&author)
        .form([("name", "Nope")])
        .await
        .assert_forbidden();

    app.post("/admin/categories")
        .acting_as(&editor)
        .form([("name", "Rust Tips")])
        .await
        .assert_redirect();
    app.assert_database_has("categories", json!({ "name": "Rust Tips", "slug": "rust-tips" }))
        .await;

    app.post("/admin/categories")
        .acting_as(&editor)
        .from("/admin/categories")
        .form([("name", "Other"), ("slug", "rust-tips")])
        .await
        .assert_redirect_back_with_errors(&["slug"]);

    let category = Category::query()
        .filter(Category::slug.eq("rust-tips"))
        .first()
        .await?
        .expect("category");

    app.put(route!(categories::update, &category)?)
        .acting_as(&editor)
        .form([("name", "Rust Tricks"), ("description", "Clever bits")])
        .await
        .assert_redirect();
    app.assert_database_has(
        "categories",
        json!({ "id": category.id, "name": "Rust Tricks", "slug": "rust-tricks" }),
    )
    .await;

    app.get("/admin/categories")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Categories/Index")
        .equals("can_manage", false);

    // Renaming changed the slug, so the route key has to be re-read before deleting.
    let category = Category::find_or_fail(category.id).await?;
    app.delete(route!(categories::destroy, &category)?)
        .acting_as(&editor)
        .await
        .assert_redirect();
    app.assert_model_missing(&category).await;

    Ok(())
}

#[laravel::test]
async fn authors_create_tags_but_only_editors_change_them(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let author = User::factory().author().create().await?;
    let contributor = User::factory().contributor().create().await?;

    app.post("/admin/tags")
        .acting_as(&contributor)
        .form([("name", "Nope")])
        .await
        .assert_forbidden();
    app.post("/admin/tags")
        .acting_as(&author)
        .form([("name", "Async Rust")])
        .await
        .assert_redirect();
    app.assert_database_has("tags", json!({ "name": "Async Rust", "slug": "async-rust" }))
        .await;

    let tag = Tag::query()
        .filter(Tag::slug.eq("async-rust"))
        .first()
        .await?
        .expect("tag");

    app.put(route!(tags::update, &tag)?)
        .acting_as(&author)
        .form([("name", "Changed")])
        .await
        .assert_forbidden();
    app.put(route!(tags::update, &tag)?)
        .acting_as(&editor)
        .form([("name", "Changed")])
        .await
        .assert_redirect();
    app.assert_database_has("tags", json!({ "id": tag.id, "slug": "changed" }))
        .await;

    app.get("/admin/tags")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Tags/Index")
        .has_count("tags", 1);

    Ok(())
}

#[laravel::test]
async fn archives_list_only_published_posts(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    let category = create!(Category::factory() { name: "News", slug: "news" }).await?;
    let tag = create!(Tag::factory() { name: "Rust", slug: "rust" }).await?;
    let live = create!(Post::factory().published() { author: &author, title: "Live" }).await?;
    let draft = create!(Post::factory() { author: &author, title: "Draft" }).await?;

    for post in [&live, &draft] {
        post.categories().attach(&category).await?;
        post.tags().attach(&tag).await?;
    }

    app.get("/category/news")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Site/Blog")
        .has_count("posts.data", 1)
        .equals("posts.data.0.title", "Live")
        .equals("archive.kind", "category")
        .equals("archive.name", "News");

    app.get("/tag/rust")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("posts.data", 1)
        .equals("archive.kind", "tag");
    app.get("/category/missing").await.assert_not_found();

    Ok(())
}
