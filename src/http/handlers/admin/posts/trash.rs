use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{Post, PostPolicy, PostStatus, User};
use crate::support::trans;

pub async fn store(Authenticated(user): Authenticated<User>, mut post: Post) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::delete, &post).await?;

    update!(post {
        status: PostStatus::Trash
    })
    .await?;

    inertia::flash("toast", trans("Moved to trash."))?;

    Ok(Redirect::back())
}

/// Restoring from the trash always lands on draft, so nothing goes live by surprise.
pub async fn destroy(Authenticated(user): Authenticated<User>, mut post: Post) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::delete, &post).await?;

    update!(post {
        status: PostStatus::Draft
    })
    .await?;

    inertia::flash("toast", trans("Restored from trash."))?;

    Ok(Redirect::back())
}
