use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{SitePolicy, SiteSettings, THEMES, User};
use crate::support::trans;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateTheme {
    #[validate(required, one_of("classic", "minimal", "editorial", "midnight"))]
    pub theme: String,
    #[validate(required, hex_color)]
    pub accent_color: String,
    #[validate(required, one_of("sans", "serif", "mono"))]
    pub font: String,
    #[validate(max_length(500))]
    pub footer_text: Option<String>,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(SitePolicy::manage_appearance, ()).await?;

    let themes = THEMES
        .iter()
        .map(|name| json!({ "name": name, "description": describe(name) }))
        .collect::<Vec<_>>();

    Ok(inertia::render("Admin/Theme/Show", props! { themes }))
}

/// Switching themes changes how content looks without touching a single post.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<UpdateTheme>,
) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_appearance, ()).await?;

    let mut settings = SiteSettings::load().await?;

    settings.theme = input.theme;
    settings.accent_color = input.accent_color;
    settings.font = input.font;
    settings.footer_text = input.footer_text.unwrap_or_default();

    settings.save().await?;

    inertia::flash("toast", trans("Appearance saved."))?;

    Ok(Redirect::back())
}

fn describe(theme: &str) -> &'static str {
    match theme {
        "classic" => "A clean, friendly blog layout with a sidebar for categories.",
        "minimal" => "Centered single-column reading with generous whitespace.",
        "editorial" => "Magazine-style grid with large featured images.",
        "midnight" => "A dark theme that is easy on the eyes.",
        _ => "",
    }
}
