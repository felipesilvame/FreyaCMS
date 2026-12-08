use laravel::auth::Auth;
use laravel::http::IntoResponse;
use laravel::inertia::Page;
use laravel::prelude::*;

use crate::actions::plugins::requests;
use crate::http::handlers::blog;
use crate::models::{Post, PostKind, SiteSettings, User};
use crate::support::plugins::Area;

/// Static pages live at the site root: `/about`, `/contact`, and so on. A plugin's front page
/// lives there too, like `/shop`, and comes first: a mount can't be taken while a plugin holds it.
pub async fn show(auth: Auth<User>, Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    if let Some(plugin) = requests::mounted_at(&slug).await? {
        return requests::dispatch(&request, &plugin, Area::Site, "").await;
    }

    let post = Post::query()
        .filter(Post::of_kind(PostKind::Page) & Post::slug.eq(&slug))
        .first()
        .await?;
    let Some(post) = post.filter(Post::is_live) else {
        return Err(laravel::abort(404));
    };

    let site = SiteSettings::load().await?;
    let viewer: Option<User> = auth.user().await?;

    Ok(render_for(post, &site, viewer.as_ref()).await?.into_response())
}

pub async fn render(post: Post, site: &SiteSettings) -> laravel::Result<Page> {
    render_for(post, site, None).await
}

async fn render_for(mut post: Post, site: &SiteSettings, viewer: Option<&User>) -> laravel::Result<Page> {
    post.load((Post::author, Post::featured_media)).await?;

    blog::render(post, site, viewer, false).await
}
