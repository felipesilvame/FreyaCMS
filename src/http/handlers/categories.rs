use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::blog::BlogFilters;
use crate::http::seo;
use crate::models::{Category, Comment, Post, PostKind, SiteSettings};

pub async fn show(category: Category, Query(filters): Query<BlogFilters>) -> laravel::Result<Page> {
    let site = SiteSettings::load().await?;

    let posts = category
        .posts()
        .query()
        .filter(Post::of_kind(PostKind::Post) & Post::is_published())
        .with((Post::author, Post::categories, Post::featured_media))
        .with_count(Post::comments.query(|comments| comments.filter(Comment::is_approved())))
        .order_by(Post::published_at.desc())
        .paginate(site.posts_per_page.clamp(1, 50) as u64)
        .await?
        .with_query_string();

    let categories = Category::query().order_by(Category::name).get().await?;

    seo::page(&site, &category.name, category.description.as_deref());

    Ok(inertia::render(
        "Site/Blog",
        props! {
            posts,
            categories,
            filters,
            archive => json!({ "kind": "category", "name": category.name, "description": category.description }),
        },
    ))
}
