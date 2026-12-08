use laravel::http::IntoResponse;
use laravel::prelude::*;
use laravel::url;

use crate::actions::plugins;
use crate::http::handlers::feed::escape;
use crate::http::handlers::{blog, categories, pages, tags};
use crate::models::{Category, Post, PostKind, Tag};

/// Every public URL, so search engines find pages and posts as soon as they're published.
pub async fn show() -> laravel::Result<Response> {
    let posts = Post::query()
        .filter(Post::is_published())
        .order_by(Post::published_at.desc())
        .get()
        .await?;

    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#,
    );

    let mut entry = |location: String, modified: Option<String>| {
        xml.push_str("<url><loc>");
        xml.push_str(&escape(&location));
        xml.push_str("</loc>");
        if let Some(modified) = modified {
            xml.push_str(&format!("<lastmod>{}</lastmod>", escape(&modified)));
        }
        xml.push_str("</url>");
    };

    entry(url::to("/"), None);
    entry(url::to("/blog"), None);

    for post in &posts {
        let location = if post.kind == PostKind::Page {
            route!(pages::show, &post.slug)?
        } else {
            route!(blog::show, post)?
        };
        entry(location, Some(post.updated_at.to_string()));
    }

    for category in Category::all().await? {
        entry(route!(categories::show, &category)?, None);
    }

    for tag in Tag::all().await? {
        entry(route!(tags::show, &tag)?, None);
    }

    for (path, updated_at) in plugins::sitemap_entries().await? {
        let modified = updated_at
            .and_then(|seconds| laravel::time::Timestamp::from_second(seconds).ok())
            .map(|time| time.to_string());
        entry(url::to(&path), modified);
    }

    xml.push_str("</urlset>");

    Ok(xml
        .into_response()
        .with_header("content-type", "application/xml; charset=utf-8"))
}
