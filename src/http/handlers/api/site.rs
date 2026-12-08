use laravel::prelude::*;
use laravel::url;
use serde_json::{Value, json};

use crate::models::SiteSettings;

pub async fn show() -> laravel::Result<Json<Value>> {
    let site = SiteSettings::load().await?;

    Ok(Json(json!({
        "title": site.site_title,
        "tagline": site.tagline,
        "url": url::to("/"),
        "theme": site.theme,
        "accent_color": site.accent_color,
        "comments_enabled": site.comments_enabled,
    })))
}
