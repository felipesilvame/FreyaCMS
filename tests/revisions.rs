use app::actions::posts as workflow;
use app::http::handlers::admin::posts;
use app::models::{Post, PostRevision, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn revisions_are_listed_and_restored(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    let post = create!(Post::factory() { author: &author, title: "Version one" }).await?;

    app.put(route!(posts::update, &post)?)
        .acting_as(&author)
        .json(json!({ "title": "Version two", "blocks": [{ "id": "b1", "type": "paragraph", "html": "two" }], "status": "draft" }))
        .await
        .assert_redirect();

    let revision = PostRevision::query()
        .filter(PostRevision::post_id.eq(post.id))
        .first()
        .await?
        .expect("revision");
    assert_eq!(revision.title, "Version one");

    app.get(route!(posts::revisions::index, &post)?)
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Posts/Revisions")
        .has_count("revisions", 1)
        .equals("can_restore", true);

    app.put(route!(posts::revisions::update, &post, &revision)?)
        .acting_as(&author)
        .await
        .assert_redirect_to(route!(posts::edit, &post)?);

    let post = Post::find_or_fail(post.id).await?;
    assert_eq!(post.title, "Version one");
    assert_eq!(
        PostRevision::query()
            .filter(PostRevision::post_id.eq(post.id))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn revisions_of_another_post_cannot_be_restored(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let post = create!(Post::factory() { author: &editor }).await?;
    let other = create!(Post::factory() { author: &editor, title: "Other" }).await?;
    let revision = create!(PostRevision::factory() { post: &other, title: "Other's past" }).await?;

    app.put(route!(posts::revisions::update, &post, &revision)?)
        .acting_as(&editor)
        .await
        .assert_not_found();

    assert_eq!(Post::find_or_fail(post.id).await?.title, post.title);

    Ok(())
}

#[laravel::test]
async fn only_the_most_recent_revisions_are_kept(_app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    let post = create!(Post::factory() { author: &author }).await?;

    for _ in 0..(PostRevision::KEEP + 3) {
        workflow::record_revision(&post, &author).await?;
    }

    assert_eq!(
        PostRevision::query()
            .filter(PostRevision::post_id.eq(post.id))
            .count()
            .await?,
        PostRevision::KEEP
    );

    Ok(())
}
