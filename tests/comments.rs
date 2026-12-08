use app::http::handlers::admin::comments;
use app::models::{Comment, CommentStatus, Post, SiteSettings, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn enable_comments(moderation: bool) -> laravel::Result<()> {
    let mut settings = SiteSettings::load().await?;
    settings.comments_enabled = true;
    settings.comment_moderation = moderation;
    settings.save().await
}

#[laravel::test]
async fn comments_are_off_until_the_site_turns_them_on(app: Application) -> laravel::Result<()> {
    let post = Post::factory().published().create().await?;

    app.post(format!("/posts/{}/comments", post.id))
        .form([("author_name", "Visitor"), ("body", "Hello there")])
        .await
        .assert_not_found();

    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("comments_open", false);

    Ok(())
}

#[laravel::test]
async fn the_closed_notice_follows_its_own_setting(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let open = Post::factory().published().create().await?;
    let closed = create!(Post::factory().published() { comments_enabled: false }).await?;

    let notice = |post: &Post, shown: bool| {
        let page = app.get(format!("/blog/{}", post.slug));
        async move {
            page.await.assert_inertia().equals("comments_closed_notice", shown);
        }
    };

    notice(&open, false).await;

    let show_notice = |comments_enabled: bool| {
        app.put("/admin/settings").acting_as(&admin).json(json!({
            "site_title": "Site",
            "posts_per_page": 10,
            "comments_enabled": comments_enabled,
            "show_comments_closed": true,
        }))
    };

    show_notice(false).await.assert_redirect();
    notice(&open, true).await;
    notice(&closed, true).await;

    show_notice(true).await.assert_redirect();
    notice(&open, false).await;
    notice(&closed, true).await;

    Ok(())
}

#[laravel::test]
async fn guest_comments_wait_for_moderation(app: Application) -> laravel::Result<()> {
    enable_comments(true).await?;
    let post = Post::factory().published().create().await?;

    app.post(format!("/posts/{}/comments", post.id))
        .form([
            ("author_name", "Visitor"),
            ("author_email", "v@example.com"),
            ("body", "Nice <script>x</script>post"),
        ])
        .await
        .assert_redirect();

    let comment = Comment::query().first().await?.expect("comment");
    assert_eq!(comment.status, CommentStatus::Pending);
    assert_eq!(comment.author_name, "Visitor");
    assert!(!comment.body.contains("script"));

    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_inertia()
        .equals("comments_open", true)
        .has_count("comments", 0);

    Ok(())
}

#[laravel::test]
async fn staff_comments_are_approved_immediately(app: Application) -> laravel::Result<()> {
    enable_comments(true).await?;
    let author = User::factory().author().create().await?;
    let post = Post::factory().published().create().await?;

    app.post(format!("/posts/{}/comments", post.id))
        .acting_as(&author)
        .form([("body", "Thanks for reading!")])
        .await
        .assert_redirect();

    let comment = Comment::query().first().await?.expect("comment");
    assert_eq!(comment.status, CommentStatus::Approved);
    assert_eq!(comment.author_name, author.name);
    assert_eq!(comment.user_id, Some(author.id));

    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_inertia()
        .has_count("comments", 1);

    Ok(())
}

#[laravel::test]
async fn bots_and_closed_posts_are_turned_away(app: Application) -> laravel::Result<()> {
    enable_comments(false).await?;
    let open = Post::factory().published().create().await?;
    let closed = create!(Post::factory().published() { comments_enabled: false }).await?;

    app.post(format!("/posts/{}/comments", open.id))
        .from(&format!("/blog/{}", open.slug))
        .form([
            ("author_name", "Bot"),
            ("body", "Buy now"),
            ("website", "http://spam.example"),
        ])
        .await
        .assert_redirect_back_with_errors(&["website"]);

    app.post(format!("/posts/{}/comments", open.id))
        .from(&format!("/blog/{}", open.slug))
        .form([("body", "No name given")])
        .await
        .assert_redirect_back_with_errors(&["author_name"]);

    app.post(format!("/posts/{}/comments", closed.id))
        .form([("author_name", "V"), ("body", "Hello?")])
        .await
        .assert_not_found();

    app.assert_database_empty("comments").await;

    Ok(())
}

#[laravel::test]
async fn editors_moderate_comments(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let author = User::factory().author().create().await?;
    let comment = Comment::factory().create().await?;
    Comment::factory().spam().create().await?;

    app.get("/admin/comments").acting_as(&author).await.assert_forbidden();
    app.put(route!(comments::update, &comment)?)
        .acting_as(&author)
        .form([("status", "approved")])
        .await
        .assert_forbidden();

    app.get("/admin/comments")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Comments/Index")
        .has_count("comments.data", 1)
        .equals("counts.pending", 1)
        .equals("counts.spam", 1);

    app.get("/admin/comments?status=spam")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("comments.data", 1);

    app.put(route!(comments::update, &comment)?)
        .acting_as(&editor)
        .form([("status", "approved")])
        .await
        .assert_redirect();
    assert_eq!(Comment::find_or_fail(comment.id).await?.status, CommentStatus::Approved);

    app.put(route!(comments::update, &comment)?)
        .acting_as(&editor)
        .form([("status", "trash")])
        .await
        .assert_redirect();
    assert_eq!(Comment::find_or_fail(comment.id).await?.status, CommentStatus::Trash);

    app.put(route!(comments::update, &comment)?)
        .acting_as(&editor)
        .form([("status", "bogus")])
        .await
        .assert_redirect()
        .assert_invalid(&["status"]);

    app.delete(route!(comments::destroy, &comment)?)
        .acting_as(&editor)
        .await
        .assert_redirect();
    app.assert_model_missing(&comment).await;

    Ok(())
}
