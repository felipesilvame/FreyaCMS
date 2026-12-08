use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::actions::posts;
use crate::models::{Post, PostPolicy, PostStatus, User};
use crate::support::trans;

/// Publish right away, whatever the post's current status.
pub async fn store(Authenticated(user): Authenticated<User>, mut post: Post) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::publish, &post).await?;

    let published_at = post
        .published_at
        .filter(|at| at.is_past())
        .unwrap_or_else(|| laravel::now().timestamp());

    let before = post.status;

    update!(post {
        status: PostStatus::Published,
        published_at
    })
    .await?;

    posts::announce_if_published(&post, Some(before)).await;

    inertia::flash("toast", trans("Published."))?;

    Ok(Redirect::back())
}

/// Take the post offline again by turning it back into a draft.
pub async fn destroy(Authenticated(user): Authenticated<User>, mut post: Post) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::publish, &post).await?;

    update!(post {
        status: PostStatus::Draft,
        published_at: None::<Timestamp>
    })
    .await?;

    inertia::flash("toast", trans("Reverted to draft."))?;

    Ok(Redirect::back())
}
