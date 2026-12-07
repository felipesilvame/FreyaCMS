use laravel::inertia::Page;
use laravel::prelude::*;

use crate::http::handlers::blog;
use crate::models::{Post, PostPolicy, SiteSettings, User};

/// Show the post as visitors would see it, whatever its status.
pub async fn show(Authenticated(user): Authenticated<User>, mut post: Post) -> laravel::Result<Page> {
    user.authorize(PostPolicy::view, &post).await?;

    let site = SiteSettings::load().await?;

    post.load((Post::author, Post::categories, Post::tags, Post::featured_media))
        .await?;

    blog::render(post, &site, Some(&user), true).await
}
