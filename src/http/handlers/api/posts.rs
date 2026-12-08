use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::url;
use serde_json::{Value, json};

use crate::actions::blocks;
use crate::models::{Category, Post, PostKind, Tag};

#[laravel::query]
pub struct PostFilters {
    #[default]
    #[validate(max_length(100))]
    pub q: String,
    #[validate(max_length(100))]
    pub category: Option<String>,
    #[validate(max_length(100))]
    pub tag: Option<String>,
    #[validate(min_value(1), max_value(50))]
    pub per_page: Option<u64>,
}

pub async fn index(Query(filters): Query<PostFilters>) -> laravel::Result<Json<Paginator<Value>>> {
    let query = filters.q.trim();

    let mut posts = Post::query()
        .filter(Post::of_kind(PostKind::Post) & Post::is_published())
        .filter((!query.is_empty()).then(|| Post::title.contains(query) | Post::excerpt.contains(query)));

    if let Some(slug) = &filters.category {
        posts = posts.has_where(Post::categories, Category::slug.eq(slug));
    }
    if let Some(slug) = &filters.tag {
        posts = posts.has_where(Post::tags, Tag::slug.eq(slug));
    }

    let posts = posts
        .with((Post::author, Post::categories, Post::tags, Post::featured_media))
        .order_by(Post::published_at.desc())
        .paginate(filters.per_page.unwrap_or(10))
        .await?
        .with_query_string();

    Ok(Json(posts.map(|post| summary(&post))))
}

pub async fn show(Params(slug): Params<String>) -> laravel::Result<Json<Value>> {
    let post = Post::query()
        .filter(Post::of_kind(PostKind::Post) & Post::is_published() & Post::slug.eq(&slug))
        .with((Post::author, Post::categories, Post::tags, Post::featured_media))
        .first()
        .await?;

    match post {
        Some(post) => Ok(Json(detail(&post))),
        None => Err(laravel::abort(404)),
    }
}

/// A post as lists show it. Loaded with its author, categories, tags and featured media.
pub fn summary(post: &Post) -> Value {
    json!({
        "id": post.id,
        "kind": post.kind,
        "title": post.title,
        "slug": post.slug,
        "excerpt": post.excerpt,
        "url": url::to(&path(post)),
        "author": post.author.name,
        "image": post.featured_media.as_ref().map(|media| json!({
            "url": url::to(&media.url()),
            "alt": media.alt,
            "width": media.width,
            "height": media.height,
        })),
        "categories": post.categories.iter().map(|category| json!({ "name": category.name, "slug": category.slug })).collect::<Vec<_>>(),
        "tags": post.tags.iter().map(|tag| json!({ "name": tag.name, "slug": tag.slug })).collect::<Vec<_>>(),
        "published_at": post.published_at,
        "updated_at": post.updated_at,
    })
}

/// A post in full: its blocks as the site stores them, and the same content as plain text.
pub fn detail(post: &Post) -> Value {
    let mut resource = summary(post);
    let content = blocks::sanitize(post.blocks.clone()).unwrap_or_default();

    resource["meta_title"] = json!(post.meta_title);
    resource["meta_description"] = json!(post.meta_description);
    resource["text"] = json!(blocks::plain_text(&content));
    resource["blocks"] = json!(content);

    resource
}

fn path(post: &Post) -> String {
    match post.kind {
        PostKind::Page => format!("/{}", post.slug),
        PostKind::Post => format!("/blog/{}", post.slug),
    }
}
