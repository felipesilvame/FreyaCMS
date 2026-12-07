//! Document head metadata for public pages: titles, descriptions, social cards, and structured data.

use laravel::head::schema::{Article, Person, WebSite};
use laravel::head::{self, Head, OgImage, OgType, Robots};
use laravel::url;

use crate::models::{Media, Post, SiteSettings};

pub fn page(site: &SiteSettings, title: &str, description: Option<&str>) {
    let mut head = Head::new()
        .exact_title(format!("{title} · {}", site.site_title))
        .canonical()
        .og_type(OgType::Website)
        .og_site_name(&site.site_title);

    if let Some(description) = description.filter(|text| !text.is_empty()) {
        head = head.description(description);
    }

    head::merge(head);
}

pub fn home(site: &SiteSettings) {
    head::merge(
        Head::new()
            .exact_title(format!("{} · {}", site.site_title, site.tagline))
            .description(&site.tagline)
            .canonical()
            .og_type(OgType::Website)
            .og_site_name(&site.site_title)
            .schema(WebSite::new().name(&site.site_title).url(url::to("/"))),
    );
}

pub fn post(site: &SiteSettings, post: &Post, image: Option<&Media>) {
    let title = post.meta_title.clone().unwrap_or_else(|| post.title.clone());
    let description = post
        .meta_description
        .clone()
        .or_else(|| post.excerpt.clone())
        .unwrap_or_default();

    let mut head = Head::new()
        .exact_title(format!("{title} · {}", site.site_title))
        .canonical()
        .og_type(OgType::Article)
        .og_site_name(&site.site_title);

    if !description.is_empty() {
        head = head.description(&description);
    }

    if let Some(image) = image {
        let mut og_image = OgImage::new(image.url());
        if let Some(alt) = image.alt.as_deref().filter(|alt| !alt.is_empty()) {
            og_image = og_image.alt(alt);
        }
        if let (Some(width), Some(height)) = (image.width, image.height) {
            og_image = og_image.size(width, height);
        }
        head = head.og_image(og_image);
    }

    if !post.is_page() {
        let mut article = Article::new().headline(&post.title);
        if let Some(published_at) = post.published_at {
            article = article.date_published(published_at);
        }
        if let Some(author) = post.author.try_loaded() {
            article = article.author(Person::new().name(&author.name));
        }
        head = head.schema(article);
    }

    if !post.is_live() {
        head = head.robots([Robots::NoIndex, Robots::NoFollow]);
    }

    head::merge(head);
}
