use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Comment, CommentStatus, Media, Post, PostKind, PostStatus, User};
use crate::support::trans;

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let mine = (!user.is_editor()).then(|| Post::by(&user));

    let count = |condition| {
        let mine = mine.clone();
        async move { Post::query().filter(condition).filter(mine).count().await }
    };

    let stats = json!({
        "posts": count(Post::of_kind(PostKind::Post) & Post::status.ne(PostStatus::Trash)).await?,
        "published": count(Post::of_kind(PostKind::Post) & Post::status.eq(PostStatus::Published)).await?,
        "drafts": count(Post::status.eq(PostStatus::Draft)).await?,
        "pending": count(Post::status.eq(PostStatus::Pending)).await?,
        "scheduled": count(Post::status.eq(PostStatus::Scheduled)).await?,
        "pages": count(Post::of_kind(PostKind::Page) & Post::status.ne(PostStatus::Trash)).await?,
        "media": Media::query().count().await?,
        "comments_pending": if user.is_editor() {
            Comment::query().filter(Comment::status.eq(CommentStatus::Pending)).count().await?
        } else {
            0
        },
    });

    let recent_posts = Post::query()
        .filter(Post::status.ne(PostStatus::Trash))
        .filter(mine.clone())
        .with(Post::author)
        .order_by(Post::updated_at.desc())
        .limit(8)
        .get()
        .await?;

    let recent_comments = if user.is_editor() {
        Comment::query()
            .filter(Comment::status.ne(CommentStatus::Trash) & Comment::status.ne(CommentStatus::Spam))
            .with(Comment::post)
            .order_by(Comment::created_at.desc())
            .limit(6)
            .get()
            .await?
    } else {
        Vec::new()
    };

    head::merge(Head::new().title(trans("Dashboard")));

    Ok(inertia::render(
        "Admin/Dashboard",
        props! { stats, recent_posts, recent_comments },
    ))
}
