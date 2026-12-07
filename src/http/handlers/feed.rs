use laravel::http::IntoResponse;
use laravel::prelude::*;
use laravel::url;

use crate::actions::blocks;
use crate::http::handlers::blog;
use crate::models::{Post, PostKind, SiteSettings};

/// An RSS 2.0 feed of the latest published posts.
pub async fn show() -> laravel::Result<Response> {
    let site = SiteSettings::load().await?;

    let posts = Post::query()
        .filter(Post::of_kind(PostKind::Post) & Post::is_published())
        .with(Post::author)
        .order_by(Post::published_at.desc())
        .limit(20)
        .get()
        .await?;

    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom"><channel>"#,
    );
    xml.push_str(&format!(
        r#"<title>{}</title><link>{}</link><description>{}</description><atom:link href="{}" rel="self" type="application/rss+xml"/>"#,
        escape(&site.site_title),
        url::to("/"),
        escape(&site.tagline),
        url::to("/feed"),
    ));

    for post in &posts {
        let link = route!(blog::show, post)?;
        let description = post.excerpt.clone().unwrap_or_default();
        let content = blocks::sanitize(post.blocks.clone())
            .map(|blocks| blocks::plain_text(&blocks))
            .unwrap_or_default();
        let published = post.published_at.map(|at| at.to_string()).unwrap_or_default();

        xml.push_str(&format!(
            "<item><title>{}</title><link>{link}</link><guid isPermaLink=\"true\">{link}</guid><pubDate>{}</pubDate><dc:creator xmlns:dc=\"http://purl.org/dc/elements/1.1/\">{}</dc:creator><description>{}</description><content:encoded xmlns:content=\"http://purl.org/rss/1.0/modules/content/\">{}</content:encoded></item>",
            escape(&post.title),
            escape(&published),
            escape(&post.author.name),
            escape(&description),
            escape(&content),
        ));
    }

    xml.push_str("</channel></rss>");

    Ok(xml
        .into_response()
        .with_header("content-type", "application/rss+xml; charset=utf-8"))
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
