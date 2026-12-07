use app::http::handlers::admin::posts;
use app::models::{Category, Post, PostRevision, PostStatus, Tag, User};
use laravel::model::create;
use laravel::testing::prelude::*;

fn draft(title: &str) -> serde_json::Value {
    json!({
        "title": title,
        "blocks": [{ "id": "b1", "type": "paragraph", "html": "Hello <script>alert(1)</script><b>world</b>" }],
        "status": "draft",
        "comments_enabled": true,
    })
}

#[laravel::test]
async fn subscribers_cannot_open_the_posts_screen(app: Application) -> laravel::Result<()> {
    let subscriber = User::factory().create().await?;

    app.get("/admin/posts").acting_as(&subscriber).await.assert_forbidden();
    app.post("/admin/posts")
        .acting_as(&subscriber)
        .json(draft("Nope"))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn authors_create_drafts_with_sanitized_blocks(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;

    app.post("/admin/posts")
        .acting_as(&author)
        .json(draft("My First Post"))
        .await
        .assert_redirect();

    let post = Post::query()
        .filter(Post::title.eq("My First Post"))
        .first()
        .await?
        .expect("post");
    assert_eq!(post.status, PostStatus::Draft);
    assert_eq!(post.slug, "my-first-post");
    assert_eq!(post.author_id, author.id);
    let html = post.blocks[0]["html"].as_str().unwrap();
    assert!(!html.contains("script"), "scripts must be stripped: {html}");
    assert!(html.contains("<b>world</b>"));
    assert_eq!(post.excerpt.as_deref(), Some("Hello world"));

    Ok(())
}

#[laravel::test]
async fn slugs_get_a_suffix_when_taken(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    create!(Post::factory() { author: &author, title: "Same Title", slug: "same-title" }).await?;

    app.post("/admin/posts")
        .acting_as(&author)
        .json(draft("Same Title"))
        .await
        .assert_redirect();

    app.assert_database_has("posts", json!({ "title": "Same Title", "slug": "same-title-2" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn authors_publish_right_away_but_contributors_wait_for_review(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    let contributor = User::factory().contributor().create().await?;

    let mut input = draft("Author Post");
    input["status"] = json!("published");
    app.post("/admin/posts")
        .acting_as(&author)
        .json(input)
        .await
        .assert_redirect();

    let mut input = draft("Contributor Post");
    input["status"] = json!("published");
    app.post("/admin/posts")
        .acting_as(&contributor)
        .json(input)
        .await
        .assert_redirect();

    let published = Post::query()
        .filter(Post::title.eq("Author Post"))
        .first()
        .await?
        .expect("post");
    assert_eq!(published.status, PostStatus::Published);
    assert!(published.published_at.is_some());

    let pending = Post::query()
        .filter(Post::title.eq("Contributor Post"))
        .first()
        .await?
        .expect("post");
    assert_eq!(pending.status, PostStatus::Pending);

    Ok(())
}

#[laravel::test]
async fn a_future_publish_date_schedules_the_post(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    // Whole seconds, so the value survives the database's microsecond precision unchanged.
    let later = laravel::time::Timestamp::from_second(laravel::now().plus(2.days()).timestamp().as_second())?;

    let mut input = draft("Scheduled Post");
    input["status"] = json!("published");
    input["published_at"] = json!(later.to_string());
    app.post("/admin/posts")
        .acting_as(&author)
        .json(input)
        .await
        .assert_redirect();

    let post = Post::query()
        .filter(Post::title.eq("Scheduled Post"))
        .first()
        .await?
        .expect("post");
    assert_eq!(post.status, PostStatus::Scheduled);
    assert_eq!(post.published_at, Some(later));

    Ok(())
}

#[laravel::test]
async fn categories_and_tags_are_attached_on_save(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    let category = Category::factory().create().await?;
    let existing = create!(Tag::factory() { name: "Rust", slug: "rust" }).await?;

    let mut input = draft("Tagged");
    input["category_ids"] = json!([category.id]);
    input["tags"] = json!(["Rust", "Brand New"]);
    app.post("/admin/posts")
        .acting_as(&author)
        .json(input)
        .await
        .assert_redirect();

    let post = Post::query()
        .filter(Post::title.eq("Tagged"))
        .with((Post::categories, Post::tags))
        .first()
        .await?
        .expect("post");

    assert_eq!(post.categories.len(), 1);
    assert_eq!(post.categories[0].id, category.id);
    let mut tags: Vec<&str> = post.tags.iter().map(|tag| tag.slug.as_str()).collect();
    tags.sort();
    assert_eq!(tags, ["brand-new", "rust"]);
    assert!(post.tags.iter().any(|tag| tag.id == existing.id));

    Ok(())
}

#[laravel::test]
async fn invalid_posts_are_rejected(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;

    app.post("/admin/posts")
        .acting_as(&author)
        .json(json!({ "title": "", "blocks": [], "status": "draft" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["title"]);

    app.post("/admin/posts")
        .acting_as(&author)
        .json(json!({ "title": "Bad blocks", "blocks": [{ "type": "nope" }], "status": "draft" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["blocks"]);

    Ok(())
}

#[laravel::test]
async fn updating_keeps_a_revision_of_the_previous_content(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    let post = create!(Post::factory() { author: &author, title: "Before" }).await?;

    app.put(route!(posts::update, &post)?)
        .acting_as(&author)
        .json(draft("After"))
        .await
        .assert_redirect_to(route!(posts::edit, &post)?);

    let post = Post::find_or_fail(post.id).await?;
    assert_eq!(post.title, "After");

    let revisions = PostRevision::query()
        .filter(PostRevision::post_id.eq(post.id))
        .get()
        .await?;
    assert_eq!(revisions.len(), 1);
    assert_eq!(revisions[0].title, "Before");
    assert_eq!(revisions[0].user_id, Some(author.id));

    Ok(())
}

#[laravel::test]
async fn authors_cannot_edit_other_peoples_posts_but_editors_can(app: Application) -> laravel::Result<()> {
    let owner = User::factory().author().create().await?;
    let other = User::factory().author().create().await?;
    let editor = User::factory().editor().create().await?;
    let post = create!(Post::factory() { author: &owner }).await?;

    app.get(route!(posts::edit, &post)?)
        .acting_as(&other)
        .await
        .assert_forbidden();
    app.put(route!(posts::update, &post)?)
        .acting_as(&other)
        .json(draft("Hijack"))
        .await
        .assert_forbidden();
    app.get(route!(posts::edit, &post)?)
        .acting_as(&editor)
        .await
        .assert_ok();
    app.get(route!(posts::edit, &post)?)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Posts/Edit")
        .has("post")
        .has("categories");

    Ok(())
}

#[laravel::test]
async fn contributors_cannot_edit_their_own_live_posts(app: Application) -> laravel::Result<()> {
    let contributor = User::factory().contributor().create().await?;
    let live = create!(Post::factory().published() { author: &contributor }).await?;
    let pending = create!(Post::factory().pending() { author: &contributor }).await?;

    app.put(route!(posts::update, &live)?)
        .acting_as(&contributor)
        .json(draft("x"))
        .await
        .assert_forbidden();
    app.put(route!(posts::update, &pending)?)
        .acting_as(&contributor)
        .json(draft("y"))
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn the_list_shows_authors_only_their_own_posts(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    let editor = User::factory().editor().create().await?;
    Post::factory().count(2).for_(Post::author, &author).create().await?;
    Post::factory().count(3).for_(Post::author, &editor).create().await?;

    app.get("/admin/posts")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Posts/Index")
        .has_count("posts.data", 2)
        .equals("counts.all", 2);

    app.get("/admin/posts")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("posts.data", 5);
    app.get("/admin/posts?status=trash")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("posts.data", 0);

    Ok(())
}

#[laravel::test]
async fn posts_move_to_the_trash_and_back(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    let post = create!(Post::factory().published() { author: &author }).await?;

    app.post(route!(posts::trash::store, &post)?)
        .acting_as(&author)
        .await
        .assert_redirect();
    assert_eq!(Post::find_or_fail(post.id).await?.status, PostStatus::Trash);

    app.delete(route!(posts::trash::destroy, &post)?)
        .acting_as(&author)
        .await
        .assert_redirect();
    assert_eq!(Post::find_or_fail(post.id).await?.status, PostStatus::Draft);

    app.delete(route!(posts::destroy, &post)?)
        .acting_as(&author)
        .await
        .assert_redirect_to(route!(posts::index)?);
    app.assert_model_missing(&post).await;

    Ok(())
}

#[laravel::test]
async fn publishing_and_unpublishing_flip_the_status(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    let contributor = User::factory().contributor().create().await?;
    let post = create!(Post::factory() { author: &author }).await?;
    let submitted = create!(Post::factory().pending() { author: &contributor }).await?;

    app.post(route!(posts::publication::store, &post)?)
        .acting_as(&author)
        .await
        .assert_redirect();
    let post = Post::find_or_fail(post.id).await?;
    assert_eq!(post.status, PostStatus::Published);
    assert!(post.published_at.is_some());

    app.delete(route!(posts::publication::destroy, &post)?)
        .acting_as(&author)
        .await
        .assert_redirect();
    let post = Post::find_or_fail(post.id).await?;
    assert_eq!(post.status, PostStatus::Draft);
    assert!(post.published_at.is_none());

    app.post(route!(posts::publication::store, &submitted)?)
        .acting_as(&contributor)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn drafts_can_be_previewed_by_their_author(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    let other = User::factory().author().create().await?;
    let post = create!(Post::factory() { author: &author, title: "Secret Draft" }).await?;

    app.get(route!(posts::preview::show, &post)?)
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Site/Post")
        .equals("preview", true)
        .equals("post.title", "Secret Draft");

    app.get(route!(posts::preview::show, &post)?)
        .acting_as(&other)
        .await
        .assert_forbidden();
    app.get(format!("/blog/{}", post.slug)).await.assert_not_found();

    Ok(())
}
