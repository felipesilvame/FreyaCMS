use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Post, PostKind, SitePolicy, SiteSettings, User};
use crate::support::trans;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateSettings {
    #[validate(required, max_length(100))]
    pub site_title: String,
    #[validate(max_length(200))]
    pub tagline: Option<String>,
    #[validate(required, min_value(1), max_value(50))]
    pub posts_per_page: u32,
    #[serde(default)]
    pub comments_enabled: bool,
    #[serde(default)]
    pub comment_moderation: bool,
    #[serde(default)]
    pub allow_guest_comments: bool,
    #[serde(default)]
    pub show_comments_closed: bool,
    #[serde(default)]
    pub registration_enabled: bool,
    #[serde(default)]
    pub show_author: bool,
    #[validate(exists(Post::id, filter = Post::of_kind(PostKind::Page) & Post::is_published()))]
    pub front_page_id: Option<u64>,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(SitePolicy::manage_settings, ()).await?;

    let pages = Post::query()
        .filter(Post::of_kind(PostKind::Page) & Post::is_published())
        .order_by(Post::title)
        .get()
        .await?
        .into_iter()
        .map(|page| json!({ "id": page.id, "title": page.title, "slug": page.slug }))
        .collect::<Vec<_>>();

    Ok(inertia::render("Admin/Settings/Show", props! { pages }))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<UpdateSettings>,
) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_settings, ()).await?;

    let mut settings = SiteSettings::load().await?;

    settings.site_title = input.site_title;
    settings.tagline = input.tagline.unwrap_or_default();
    settings.posts_per_page = input.posts_per_page;
    settings.comments_enabled = input.comments_enabled;
    settings.comment_moderation = input.comment_moderation;
    settings.allow_guest_comments = input.allow_guest_comments;
    settings.show_comments_closed = input.show_comments_closed;
    settings.registration_enabled = input.registration_enabled;
    settings.show_author = input.show_author;
    settings.front_page_id = input.front_page_id;

    settings.save().await?;

    inertia::flash("toast", trans("Settings saved."))?;

    Ok(Redirect::back())
}
