use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::actions::{plugins, templates};
use crate::http::seo;
use crate::models::{Category, Comment, Post, PostKind, SiteSettings, User};
use crate::support::trans;

#[laravel::query]
#[derive(Serialize)]
pub struct BlogFilters {
    #[default]
    #[validate(max_length(100))]
    pub q: String,
}

pub async fn index(Query(filters): Query<BlogFilters>) -> laravel::Result<Page> {
    let site = SiteSettings::load().await?;

    listing(filters, &site).await
}

pub async fn listing(filters: BlogFilters, site: &SiteSettings) -> laravel::Result<Page> {
    let query = filters.q.trim().to_owned();

    let posts = Post::query()
        .filter(Post::of_kind(PostKind::Post) & Post::is_published())
        .filter((!query.is_empty()).then(|| Post::title.contains(&query) | Post::excerpt.contains(&query)))
        .with((Post::author, Post::categories, Post::featured_media))
        .with_count(Post::comments.query(|comments| comments.filter(Comment::is_approved())))
        .order_by(Post::published_at.desc())
        .paginate(site.posts_per_page.clamp(1, 50) as u64)
        .await?
        .with_query_string();

    let categories = Category::query().order_by(Category::name).get().await?;

    if query.is_empty() {
        seo::home(site);
    } else {
        seo::page(site, &trans("Search: :query").replace(":query", &query), None);
    }

    Ok(inertia::render(
        "Site/Blog",
        props! {
            posts,
            categories,
            filters,
            archive => json!(null),
        },
    ))
}

pub async fn show(auth: Auth<User>, mut post: Post) -> laravel::Result<Page> {
    let site = SiteSettings::load().await?;

    laravel::abort_unless(!post.is_page() && post.is_live(), 404)?;

    post.load((Post::author, Post::categories, Post::tags, Post::featured_media))
        .await?;

    let viewer: Option<User> = auth.user().await?;

    render(post, &site, viewer.as_ref(), false).await
}

/// Render a post or page in the public theme, with its approved comments and the form to add one.
pub async fn render(
    mut post: Post,
    site: &SiteSettings,
    viewer: Option<&User>,
    preview: bool,
) -> laravel::Result<Page> {
    templates::inherit(&mut post).await?;
    plugins::render_dynamic(&mut post.blocks, !preview).await?;

    let comments_open = site.comments_enabled && post.comments_enabled && post.is_live();

    let comments = if site.comments_enabled {
        Comment::query()
            .filter(Comment::post_id.eq(post.id) & Comment::is_approved())
            .with(Comment::user)
            .order_by(Comment::created_at)
            .get()
            .await?
    } else {
        Vec::new()
    };

    let can_comment = comments_open && (site.allow_guest_comments || viewer.is_some());
    let comments_closed_notice = site.show_comments_closed && !comments_open && !preview;

    seo::post(
        site,
        &post,
        post.featured_media.try_loaded().and_then(|media| media.as_ref()),
    );

    Ok(inertia::render(
        "Site/Post",
        props! {
            post,
            comments,
            comments_open,
            can_comment,
            comments_closed_notice,
            preview,
        },
    ))
}
