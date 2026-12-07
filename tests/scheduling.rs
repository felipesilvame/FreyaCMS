use app::actions::posts::publish_due_posts;
use app::models::{Post, PostStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn scheduled_posts_go_live_once_their_time_comes(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;
    let soon =
        create!(Post::factory().scheduled() { author: &author, published_at: laravel::now().plus(1.hour()) }).await?;
    let later =
        create!(Post::factory().scheduled() { author: &author, published_at: laravel::now().plus(3.days()) }).await?;

    assert_eq!(publish_due_posts().await?, 0);
    app.get(format!("/blog/{}", soon.slug)).await.assert_not_found();

    app.travel(2.hours());

    assert_eq!(publish_due_posts().await?, 1);
    assert_eq!(Post::find_or_fail(soon.id).await?.status, PostStatus::Published);
    assert_eq!(Post::find_or_fail(later.id).await?.status, PostStatus::Scheduled);

    app.get(format!("/blog/{}", soon.slug)).await.assert_ok();
    app.get(format!("/blog/{}", later.slug)).await.assert_not_found();

    Ok(())
}
