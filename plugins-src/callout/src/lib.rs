//! The Callout plugin: one block type that renders a highlighted box.
//!
//! FreyaCMS calls `render_block` with the block's field values and the plugin's settings as JSON,
//! and stores the HTML that comes back. Classes must start with the plugin's slug (`callout-`).

use extism_pdk::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct RenderInput {
    data: Callout,
    #[serde(default)]
    settings: Settings,
}

#[derive(Deserialize)]
struct Callout {
    tone: String,
    title: String,
    body: String,
    link_text: String,
    link_url: String,
}

#[derive(Deserialize)]
struct Settings {
    show_icon: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { show_icon: true }
    }
}

#[derive(Serialize)]
struct Rendered {
    html: String,
}

#[plugin_fn]
pub fn render_block(Json(input): Json<RenderInput>) -> FnResult<Json<Rendered>> {
    let callout = input.data;
    let tone = match callout.tone.as_str() {
        tone @ ("success" | "warning" | "danger") => tone,
        _ => "info",
    };

    let mut html = format!(r#"<div class="callout-box callout-{tone}">"#);

    if !callout.title.is_empty() {
        let icon = if input.settings.show_icon {
            format!(r#"<span class="callout-icon">{}</span> "#, icon(tone))
        } else {
            String::new()
        };
        html.push_str(&format!(r#"<p class="callout-title">{icon}<strong>{}</strong></p>"#, escape(&callout.title)));
    }

    // Rich text arrives already sanitized by FreyaCMS, and the output is sanitized once more.
    html.push_str(&format!(r#"<div class="callout-body">{}</div>"#, callout.body));

    if !callout.link_text.is_empty() && !callout.link_url.is_empty() {
        html.push_str(&format!(
            r#"<p class="callout-link"><a href="{}">{} →</a></p>"#,
            escape(&callout.link_url),
            escape(&callout.link_text)
        ));
    }

    html.push_str("</div>");

    Ok(Json(Rendered { html }))
}

fn icon(tone: &str) -> &'static str {
    match tone {
        "success" => "✓",
        "warning" => "⚠",
        "danger" => "✕",
        _ => "ℹ",
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
