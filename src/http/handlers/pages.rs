use laravel::auth::Auth;
use laravel::inertia::Page;

use crate::http::handlers::blog;
use crate::models::{Post, SiteSettings, User};

/// Static pages live at the site root: `/about`, `/contact`, and so on.
pub async fn show(auth: Auth<User>, post: Post) -> laravel::Result<Page> {
    let site = SiteSettings::load().await?;

    laravel::abort_unless(post.is_page() && post.is_live(), 404)?;

    let viewer: Option<User> = auth.user().await?;

    render_for(post, &site, viewer.as_ref()).await
}

pub async fn render(post: Post, site: &SiteSettings) -> laravel::Result<Page> {
    render_for(post, site, None).await
}

async fn render_for(mut post: Post, site: &SiteSettings, viewer: Option<&User>) -> laravel::Result<Page> {
    post.load((Post::author, Post::featured_media)).await?;

    blog::render(post, site, viewer, false).await
}
