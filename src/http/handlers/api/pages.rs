use laravel::prelude::*;
use serde_json::Value;

use crate::http::handlers::api::posts;
use crate::models::{Post, PostKind};

pub async fn index() -> laravel::Result<Json<Vec<Value>>> {
    let pages = published()
        .order_by(Post::menu_order)
        .order_by(Post::title)
        .limit(500)
        .get()
        .await?;

    Ok(Json(pages.iter().map(posts::summary).collect()))
}

pub async fn show(Params(slug): Params<String>) -> laravel::Result<Json<Value>> {
    match published().filter(Post::slug.eq(&slug)).first().await? {
        Some(page) => Ok(Json(posts::detail(&page))),
        None => Err(laravel::abort(404)),
    }
}

fn published() -> laravel::db::Builder<Post> {
    Post::query()
        .filter(Post::of_kind(PostKind::Page) & Post::is_published() & Post::is_template.eq(false))
        .with((Post::author, Post::categories, Post::tags, Post::featured_media))
}
