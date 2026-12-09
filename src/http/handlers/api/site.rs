use laravel::prelude::*;
use laravel::url;
use serde_json::{Value, json};

use crate::actions::themes::Catalog;
use crate::models::SiteSettings;

pub async fn show() -> laravel::Result<Json<Value>> {
    let site = SiteSettings::load().await?;
    let catalog = Catalog::load().await?;
    let look = catalog.look(catalog.active(&site), &site);

    Ok(Json(json!({
        "title": site.site_title,
        "tagline": site.tagline,
        "url": url::to("/"),
        "theme": look.theme,
        "accent_color": look.colors.accent,
        "colors": look.colors,
        "typography": look.typography,
        "layout": look.layout,
        "comments_enabled": site.comments_enabled,
    })))
}
