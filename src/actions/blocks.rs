//! The block editor's document model. Content is stored as a JSON list of blocks, and every
//! block is validated and sanitized here before it reaches the database or a visitor's browser.
//! A columns block lays out its own lists of blocks side by side, one level deep.
//! A content block marks where a template shows the post or page that inherits from it.

use std::collections::HashSet;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::support::plugins::manifest;

pub const MAX_BLOCKS: usize = 500;
pub const MAX_COLUMNS: usize = 3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Paragraph {
        id: String,
        #[serde(default, deserialize_with = "text")]
        html: String,
    },
    Heading {
        id: String,
        level: u8,
        #[serde(default, deserialize_with = "text")]
        text: String,
    },
    Image {
        id: String,
        #[serde(default)]
        media_id: Option<u64>,
        #[serde(default, deserialize_with = "text")]
        url: String,
        #[serde(default, deserialize_with = "text")]
        alt: String,
        #[serde(default, deserialize_with = "text")]
        caption: String,
    },
    Quote {
        id: String,
        #[serde(default, deserialize_with = "text")]
        text: String,
        #[serde(default, deserialize_with = "text")]
        cite: String,
    },
    List {
        id: String,
        #[serde(default)]
        ordered: bool,
        #[serde(deserialize_with = "texts")]
        items: Vec<String>,
    },
    Code {
        id: String,
        #[serde(default, deserialize_with = "text")]
        language: String,
        #[serde(default, deserialize_with = "text")]
        code: String,
    },
    Embed {
        id: String,
        #[serde(default, deserialize_with = "text")]
        url: String,
    },
    Html {
        id: String,
        #[serde(default, deserialize_with = "text")]
        html: String,
    },
    Button {
        id: String,
        #[serde(default, deserialize_with = "text")]
        text: String,
        #[serde(default, deserialize_with = "text")]
        url: String,
        #[serde(default)]
        align: ButtonAlign,
        #[serde(default)]
        variant: ButtonVariant,
        #[serde(default)]
        full_width: bool,
    },
    Separator {
        id: String,
    },
    Columns {
        id: String,
        columns: Vec<Column>,
        /// How the width is shared between the columns. Missing means equal widths.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        layout: Option<ColumnLayout>,
    },
    /// The slot in a template where the inheriting post's or page's own blocks go.
    Content {
        id: String,
    },
    /// A block type added by a plugin. `html` is what the plugin rendered when the block was last saved.
    Plugin {
        id: String,
        plugin: String,
        block: String,
        #[serde(default, deserialize_with = "text")]
        version: String,
        #[serde(default)]
        data: Value,
        #[serde(default, deserialize_with = "text")]
        html: String,
    },
}

/// The width ratio of each column, from left to right.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ColumnLayout {
    #[serde(rename = "1-1")]
    Halves,
    #[serde(rename = "1-2")]
    NarrowLeft,
    #[serde(rename = "2-1")]
    NarrowRight,
    #[serde(rename = "1-1-1")]
    Thirds,
    #[serde(rename = "1-2-1")]
    WideCenter,
    #[serde(rename = "2-1-1")]
    WideLeft,
    #[serde(rename = "1-1-2")]
    WideRight,
}

impl ColumnLayout {
    fn columns(self) -> usize {
        match self {
            Self::Halves | Self::NarrowLeft | Self::NarrowRight => 2,
            Self::Thirds | Self::WideCenter | Self::WideLeft | Self::WideRight => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Column {
    pub id: String,
    #[serde(default)]
    pub blocks: Vec<Block>,
}

// The request middleware turns empty strings into `null`, but a block with an empty field is still a valid block...
fn text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

fn texts<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    let items = Vec::<Option<String>>::deserialize(deserializer)?;
    Ok(items.into_iter().map(Option::unwrap_or_default).collect())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonVariant {
    #[default]
    Primary,
    Secondary,
    Outline,
    Ghost,
}

#[derive(Debug, thiserror::Error)]
pub enum BlockError {
    #[error("The content must be a list of blocks.")]
    Malformed(#[from] serde_json::Error),
    #[error("A post can hold at most {MAX_BLOCKS} blocks.")]
    TooMany,
    #[error("A columns block holds between 1 and {MAX_COLUMNS} columns.")]
    ColumnCount,
    #[error("Columns can't be placed inside other columns.")]
    NestedColumns,
}

/// Parse untrusted block JSON, dropping markup and URLs that could run scripts.
pub fn sanitize(blocks: Value) -> Result<Vec<Block>, BlockError> {
    let blocks: Vec<Block> = serde_json::from_value(blocks)?;

    if count(&blocks) > MAX_BLOCKS {
        return Err(BlockError::TooMany);
    }

    for block in &blocks {
        check_columns(block)?;
    }

    Ok(blocks.into_iter().map(sanitize_block).collect())
}

fn count(blocks: &[Block]) -> usize {
    blocks
        .iter()
        .map(|block| match block {
            Block::Columns { columns, .. } => 1 + columns.iter().map(|column| count(&column.blocks)).sum::<usize>(),
            _ => 1,
        })
        .sum()
}

fn check_columns(block: &Block) -> Result<(), BlockError> {
    let Block::Columns { columns, .. } = block else {
        return Ok(());
    };

    if columns.is_empty() || columns.len() > MAX_COLUMNS {
        return Err(BlockError::ColumnCount);
    }

    let nested = columns
        .iter()
        .flat_map(|column| &column.blocks)
        .any(|block| matches!(block, Block::Columns { .. }));

    if nested {
        return Err(BlockError::NestedColumns);
    }

    Ok(())
}

/// Wrap `content` in a template: the content takes the place of the template's first content block, or
/// follows the template's blocks when it has none.
pub fn compose(template: Vec<Block>, content: Vec<Block>) -> Vec<Block> {
    let mut content = Some(content);
    let mut blocks = fill(template, &mut content);

    blocks.extend(content.unwrap_or_default());

    blocks
}

fn fill(template: Vec<Block>, content: &mut Option<Vec<Block>>) -> Vec<Block> {
    let mut blocks = Vec::with_capacity(template.len());

    for mut block in template {
        if matches!(block, Block::Content { .. }) {
            blocks.extend(content.take().unwrap_or_default());
            continue;
        }

        // Both documents number their blocks independently, and the page needs every id to be unique.
        let id = block.id_mut();
        *id = format!("template-{id}");

        if let Block::Columns { columns, .. } = &mut block {
            for column in columns {
                column.id = format!("template-{}", column.id);
                column.blocks = fill(std::mem::take(&mut column.blocks), content);
            }
        }

        blocks.push(block);
    }

    blocks
}

/// Every block that isn't a layout: the top-level ones and those inside columns, in reading order.
pub fn leaves_mut(blocks: &mut [Block]) -> Vec<&mut Block> {
    let mut leaves = Vec::new();

    for block in blocks {
        match block {
            Block::Columns { columns, .. } => {
                leaves.extend(columns.iter_mut().flat_map(|column| column.blocks.iter_mut()));
            }
            other => leaves.push(other),
        }
    }

    leaves
}

/// Drop the content blocks, which mean something only inside a template.
pub fn without_slots(blocks: Vec<Block>) -> Vec<Block> {
    blocks
        .into_iter()
        .filter(|block| !matches!(block, Block::Content { .. }))
        .map(|block| match block {
            Block::Columns { id, columns, layout } => Block::Columns {
                id,
                layout,
                columns: columns
                    .into_iter()
                    .map(|column| Column {
                        id: column.id,
                        blocks: without_slots(column.blocks),
                    })
                    .collect(),
            },
            block => block,
        })
        .collect()
}

impl Block {
    fn id_mut(&mut self) -> &mut String {
        match self {
            Block::Paragraph { id, .. }
            | Block::Heading { id, .. }
            | Block::Image { id, .. }
            | Block::Quote { id, .. }
            | Block::List { id, .. }
            | Block::Code { id, .. }
            | Block::Embed { id, .. }
            | Block::Html { id, .. }
            | Block::Button { id, .. }
            | Block::Separator { id }
            | Block::Columns { id, .. }
            | Block::Content { id }
            | Block::Plugin { id, .. } => id,
        }
    }
}

fn sanitize_block(block: Block) -> Block {
    match block {
        Block::Paragraph { id, html } => Block::Paragraph {
            id,
            html: clean_formatted(&html),
        },
        Block::Heading { id, level, text } => Block::Heading {
            id,
            level: level.clamp(2, 4),
            text,
        },
        Block::Image {
            id,
            media_id,
            url,
            alt,
            caption,
        } => Block::Image {
            id,
            media_id,
            url: safe_url(&url),
            alt,
            caption: clean_inline(&caption),
        },
        Block::Quote { id, text, cite } => Block::Quote {
            id,
            text: clean_inline(&text),
            cite,
        },
        Block::List { id, ordered, items } => Block::List {
            id,
            ordered,
            items: items.iter().map(|item| clean_inline(item)).collect(),
        },
        Block::Code { id, language, code } => Block::Code {
            id,
            language: language
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(20)
                .collect(),
            code,
        },
        Block::Embed { id, url } => Block::Embed {
            id,
            url: embed_url(&url).unwrap_or_default(),
        },
        Block::Html { id, html } => Block::Html {
            id,
            html: clean_rich(&html),
        },
        Block::Button {
            id,
            text,
            url,
            align,
            variant,
            full_width,
        } => Block::Button {
            id,
            text,
            url: safe_url(&url),
            align,
            variant,
            full_width,
        },
        Block::Separator { id } => Block::Separator { id },
        Block::Content { id } => Block::Content { id },
        Block::Plugin {
            id,
            plugin,
            block,
            version,
            data,
            html,
        } => {
            // These three end up in class names and URLs, so anything but a plain name is dropped...
            let plugin = if manifest::is_slug(&plugin) {
                plugin
            } else {
                String::new()
            };
            let name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+');

            Block::Plugin {
                html: clean_plugin_html(&html, &plugin),
                id,
                block: block.chars().filter(|c| name(*c)).take(64).collect(),
                version: version.chars().filter(|c| name(*c)).take(64).collect(),
                plugin,
                data,
            }
        }
        Block::Columns { id, columns, layout } => Block::Columns {
            id,
            // A layout made for another number of columns no longer describes them, so they fall back to equal widths.
            layout: layout.filter(|layout| layout.columns() == columns.len()),
            columns: columns
                .into_iter()
                .map(|column| Column {
                    id: column.id,
                    blocks: column.blocks.into_iter().map(sanitize_block).collect(),
                })
                .collect(),
        },
    }
}

/// Inline formatting only: bold, italics, links, code, and line breaks.
pub fn clean_inline(html: &str) -> String {
    let tags: HashSet<&str> = [
        "a", "b", "strong", "i", "em", "u", "s", "code", "br", "mark", "sub", "sup",
    ]
    .into_iter()
    .collect();

    sanitizer(tags).clean(html).to_string()
}

/// What the paragraph block's toolbar produces: inline formatting plus headings, lists, and quotes. Colors and
/// sizes arrive as inline styles, so only those two properties survive.
pub fn clean_formatted(html: &str) -> String {
    let tags: HashSet<&str> = [
        "a",
        "b",
        "strong",
        "i",
        "em",
        "u",
        "s",
        "strike",
        "code",
        "br",
        "mark",
        "sub",
        "sup",
        "p",
        "h2",
        "h3",
        "h4",
        "ul",
        "ol",
        "li",
        "blockquote",
        "span",
        "font",
    ]
    .into_iter()
    .collect();

    sanitizer(tags)
        .add_tag_attributes("span", &["style"])
        .add_tag_attributes("font", &["color", "size"])
        .filter_style_properties(["color", "font-size"].into_iter().collect())
        .clean(html)
        .to_string()
}

const RICH_TAGS: [&str; 33] = [
    "a",
    "b",
    "strong",
    "i",
    "em",
    "u",
    "s",
    "code",
    "br",
    "mark",
    "sub",
    "sup",
    "p",
    "h2",
    "h3",
    "h4",
    "ul",
    "ol",
    "li",
    "blockquote",
    "pre",
    "img",
    "figure",
    "figcaption",
    "table",
    "thead",
    "tbody",
    "tr",
    "th",
    "td",
    "hr",
    "span",
    "div",
];

/// Block-level markup for the raw HTML block, still without scripts, styles, or event handlers.
pub fn clean_rich(html: &str) -> String {
    let tags: HashSet<&str> = RICH_TAGS.into_iter().collect();

    sanitizer(tags).clean(html).to_string()
}

/// What a plugin's block may render: the raw HTML block's tags, plus classes named after the plugin
/// (`<slug>-…`) and a few layout-safe inline styles, so its `style.css` can target its own markup.
pub fn clean_plugin_html(html: &str, slug: &str) -> String {
    let tags: HashSet<&str> = RICH_TAGS.into_iter().collect();
    let prefix = format!("{slug}-");

    sanitizer(tags)
        .add_generic_attributes(["class", "style"])
        .filter_style_properties(PLUGIN_STYLES.into_iter().collect())
        .attribute_filter(move |_, attribute, value| match attribute {
            "class" => {
                let classes: Vec<&str> = value
                    .split_whitespace()
                    .filter(|class| class.starts_with(&prefix))
                    .collect();
                (!classes.is_empty()).then(|| classes.join(" ").into())
            }
            _ => Some(value.into()),
        })
        .clean(html)
        .to_string()
}

/// What a plugin may render on its own pages and in blocks it renders itself: everything
/// [`clean_plugin_html`] allows, plus forms, sectioning tags and video. A form survives only when
/// it posts to the plugin's own site routes (`mount`, like `/shop`), since the page submits it with
/// the visitor's session. Text an editor's browser sends back never goes through here.
pub fn clean_interactive_html(html: &str, slug: &str, mount: Option<&str>) -> String {
    const EXTRA_TAGS: [&str; 26] = [
        "form", "input", "select", "option", "optgroup", "textarea", "button", "label", "fieldset", "legend",
        "section", "article", "header", "footer", "nav", "aside", "small", "dl", "dt", "dd", "details", "summary",
        "time", "video", "source", "del",
    ];
    const INPUT_TYPES: [&str; 11] = [
        "text", "email", "tel", "number", "hidden", "checkbox", "radio", "search", "url", "date", "submit",
    ];

    let tags: HashSet<&str> = RICH_TAGS.into_iter().chain(EXTRA_TAGS).collect();
    let prefix = format!("{slug}-");
    let mount = mount.map(str::to_owned);

    sanitizer(tags)
        .add_generic_attributes(["class", "style", "title", "aria-label", "aria-hidden", "role"])
        .add_tag_attributes("form", &["action", "method", "data-confirm"])
        .add_tag_attributes(
            "input",
            &[
                "type",
                "name",
                "value",
                "placeholder",
                "required",
                "min",
                "max",
                "step",
                "checked",
                "disabled",
                "readonly",
                "maxlength",
                "minlength",
                "pattern",
                "autocomplete",
                "inputmode",
                "size",
                "data-autosubmit",
            ],
        )
        .add_tag_attributes("select", &["name", "required", "disabled", "data-autosubmit"])
        .add_tag_attributes("option", &["value", "selected", "disabled"])
        .add_tag_attributes("optgroup", &["label", "disabled"])
        .add_tag_attributes(
            "textarea",
            &[
                "name",
                "rows",
                "placeholder",
                "required",
                "maxlength",
                "disabled",
                "readonly",
            ],
        )
        .add_tag_attributes("button", &["type", "name", "value", "disabled", "data-confirm"])
        .add_tag_attributes("details", &["open"])
        .add_tag_attributes("time", &["datetime"])
        .add_tag_attributes(
            "video",
            &[
                "src",
                "poster",
                "controls",
                "preload",
                "muted",
                "loop",
                "playsinline",
                "width",
                "height",
            ],
        )
        .add_tag_attributes("source", &["src", "type"])
        .filter_style_properties(PLUGIN_STYLES.into_iter().collect())
        .attribute_filter(move |element, attribute, value| match (element, attribute) {
            (_, "class") => {
                let classes: Vec<&str> = value
                    .split_whitespace()
                    .filter(|class| class.starts_with(&prefix))
                    .collect();
                (!classes.is_empty()).then(|| classes.join(" ").into())
            }
            ("form", "action") => mount
                .as_deref()
                .is_some_and(|mount| is_under(value, mount))
                .then(|| value.into()),
            ("form", "method") => {
                matches!(value.to_ascii_lowercase().as_str(), "get" | "post").then(|| value.to_ascii_lowercase().into())
            }
            ("input", "type") => Some(if INPUT_TYPES.contains(&value.to_ascii_lowercase().as_str()) {
                value.to_ascii_lowercase().into()
            } else {
                "text".into()
            }),
            ("button", "type") => Some(
                if value.eq_ignore_ascii_case("button") {
                    "button"
                } else {
                    "submit"
                }
                .into(),
            ),
            _ => Some(value.into()),
        })
        .clean(html)
        .to_string()
}

/// Whether a site-relative URL stays inside `mount`: `/shop`, `/shop/cart`, `/shop?page=2`.
fn is_under(url: &str, mount: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or_default();

    safe_url(url) == url
        && !path.contains("..")
        && !path.contains('\\')
        && (path == mount || path.strip_prefix(mount).is_some_and(|rest| rest.starts_with('/')))
}

/// The body of an email a plugin sends: block markup with the inline styles mail clients need,
/// since an email can't link a stylesheet.
pub fn clean_mail_html(html: &str) -> String {
    const MAIL_STYLES: [&str; 12] = [
        "line-height",
        "font-family",
        "border",
        "border-top",
        "border-bottom",
        "border-collapse",
        "max-width",
        "height",
        "vertical-align",
        "display",
        "padding-top",
        "padding-bottom",
    ];

    let tags: HashSet<&str> = RICH_TAGS.into_iter().chain(["small", "del"]).collect();

    sanitizer(tags)
        .add_generic_attributes(["style"])
        .add_tag_attributes("table", &["width", "cellpadding", "cellspacing", "border", "align"])
        .add_tag_attributes("td", &["width", "align", "valign"])
        .add_tag_attributes("th", &["width", "align", "valign"])
        .filter_style_properties(PLUGIN_STYLES.into_iter().chain(MAIL_STYLES).collect())
        .clean(html)
        .to_string()
}

const PLUGIN_STYLES: [&str; 14] = [
    "color",
    "background-color",
    "font-size",
    "font-weight",
    "font-style",
    "text-align",
    "text-decoration",
    "border-color",
    "border-width",
    "border-style",
    "border-radius",
    "padding",
    "margin",
    "width",
];

fn sanitizer<'a>(tags: HashSet<&'a str>) -> ammonia::Builder<'a> {
    let mut builder = ammonia::Builder::new();
    builder
        .tags(tags)
        .link_rel(Some("noopener noreferrer"))
        .url_schemes(["http", "https", "mailto"].into_iter().collect())
        .add_tag_attributes("a", &["href", "title"])
        .add_tag_attributes("img", &["src", "alt", "width", "height"])
        .add_tag_attributes("td", &["colspan", "rowspan"])
        .add_tag_attributes("th", &["colspan", "rowspan"]);
    builder
}

/// Accept absolute http(s) URLs and site-relative paths, and reject everything else (like `javascript:`).
pub fn safe_url(url: &str) -> String {
    let url = url.trim();
    let lower = url.to_ascii_lowercase();

    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:") {
        return url.to_owned();
    }

    if url.starts_with('/') && !url.starts_with("//") {
        return url.to_owned();
    }

    String::new()
}

/// Turn a YouTube or Vimeo link into the URL of its player, the only hosts the embed block allows.
pub fn embed_url(url: &str) -> Option<String> {
    let url = url.trim();
    let without_scheme = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let (host, rest) = without_scheme.split_once('/').unwrap_or((without_scheme, ""));
    let host = host.strip_prefix("www.").unwrap_or(host);

    let id = |segment: &str| -> Option<String> {
        let id: String = segment
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .collect();
        (!id.is_empty()).then_some(id)
    };

    match host {
        "youtube.com" | "m.youtube.com" | "youtube-nocookie.com" => {
            if let Some(embedded) = rest.strip_prefix("embed/") {
                return Some(format!("https://www.youtube-nocookie.com/embed/{}", id(embedded)?));
            }

            let query = rest.split_once('?').map(|(_, query)| query)?;
            let video = query.split('&').find_map(|pair| pair.strip_prefix("v="))?;

            Some(format!("https://www.youtube-nocookie.com/embed/{}", id(video)?))
        }
        "youtu.be" => Some(format!("https://www.youtube-nocookie.com/embed/{}", id(rest)?)),
        "vimeo.com" => Some(format!("https://player.vimeo.com/video/{}", id(rest)?)),
        "player.vimeo.com" => {
            let video = rest.strip_prefix("video/")?;
            Some(format!("https://player.vimeo.com/video/{}", id(video)?))
        }
        _ => None,
    }
}

/// The plain text of the blocks, for excerpts and search.
pub fn plain_text(blocks: &[Block]) -> String {
    let mut text = String::new();

    for block in blocks {
        let piece = match block {
            Block::Paragraph { html, .. } | Block::Html { html, .. } | Block::Plugin { html, .. } => {
                strip_tags(html).split_whitespace().collect::<Vec<_>>().join(" ")
            }
            Block::Heading { text, .. } | Block::Quote { text, .. } | Block::Button { text, .. } => text.clone(),
            Block::List { items, .. } => items.iter().map(|item| strip_tags(item)).collect::<Vec<_>>().join(" "),
            Block::Image { caption, .. } => strip_tags(caption),
            Block::Code { code, .. } => code.clone(),
            Block::Columns { columns, .. } => columns
                .iter()
                .map(|column| plain_text(&column.blocks))
                .collect::<Vec<_>>()
                .join(" "),
            Block::Embed { .. } | Block::Separator { .. } | Block::Content { .. } => continue,
        };

        if !piece.trim().is_empty() {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(piece.trim());
        }
    }

    text
}

pub fn strip_tags(html: &str) -> String {
    const BREAKING: [&str; 9] = ["p", "br", "li", "h2", "h3", "h4", "blockquote", "ul", "ol"];

    let mut out = String::with_capacity(html.len());
    let mut tag: Option<String> = None;

    for c in html.chars() {
        match (&mut tag, c) {
            (None, '<') => tag = Some(String::new()),
            (Some(name), '>') => {
                let name = name.trim_start_matches('/').split_whitespace().next().unwrap_or("");
                if BREAKING.contains(&name.trim_end_matches('/').to_ascii_lowercase().as_str()) {
                    out.push(' ');
                }
                tag = None;
            }
            (Some(name), c) => name.push(c),
            (None, c) => out.push(c),
        }
    }

    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn scripts_are_stripped_from_paragraphs() {
        let cleaned =
            clean_inline(r#"<p onclick="x()">Hi <script>alert(1)</script><a href="javascript:evil()">x</a></p>"#);

        assert!(!cleaned.contains("script"));
        assert!(!cleaned.contains("javascript"));
        assert!(!cleaned.contains("onclick"));
        assert!(cleaned.contains("Hi"));
    }

    #[test]
    fn paragraphs_keep_block_formatting_and_safe_styles() {
        let cleaned = clean_formatted(
            r#"<h2>Title</h2><ul><li><u>one</u></li></ul><blockquote>q</blockquote><span style="color: red; position: fixed; font-size: x-large">hot</span><img src=x onerror=alert(1)>"#,
        );

        assert!(cleaned.contains("<h2>Title</h2>"));
        assert!(cleaned.contains("<ul><li><u>one</u></li></ul>"));
        assert!(cleaned.contains("<blockquote>q</blockquote>"));
        assert!(
            cleaned.contains(r#"<span style="color:red;font-size:x-large">hot</span>"#),
            "{cleaned}"
        );
        assert!(!cleaned.contains("img"));
        assert!(!cleaned.contains("position"));
    }

    #[test]
    fn plain_text_separates_paragraphs_but_not_inline_tags() {
        let blocks = vec![Block::Paragraph {
            id: "b1".into(),
            html: "<p>One</p><p>Two <b>wor</b>ds</p><ul><li>a</li><li>b</li></ul>".into(),
        }];

        assert_eq!(plain_text(&blocks), "One Two words a b");
    }

    #[test]
    fn blocks_inside_columns_are_sanitized_and_searchable() {
        let blocks = sanitize(json!([{
            "id": "c1",
            "type": "columns",
            "columns": [
                { "id": "l", "blocks": [{ "id": "p1", "type": "paragraph", "html": "Left<script>x()</script>" }] },
                { "id": "r", "blocks": [{ "id": "b1", "type": "button", "text": "Go", "url": "javascript:x()" }] },
            ],
        }]))
        .expect("valid columns");

        let Block::Columns { columns, .. } = &blocks[0] else {
            panic!("expected columns");
        };
        assert_eq!(
            columns[0].blocks[0],
            Block::Paragraph {
                id: "p1".into(),
                html: "Left".into()
            }
        );
        assert!(matches!(&columns[1].blocks[0], Block::Button { url, .. } if url.is_empty()));
        assert_eq!(plain_text(&blocks), "Left Go");
    }

    #[test]
    fn columns_hold_one_to_three_columns_and_never_nest() {
        let column = |blocks: Value| json!({ "id": "col", "blocks": blocks });
        let columns = |columns: Vec<Value>| json!([{ "id": "c", "type": "columns", "columns": columns }]);

        assert!(matches!(sanitize(columns(vec![])), Err(BlockError::ColumnCount)));
        assert!(matches!(
            sanitize(columns(vec![column(json!([])); 4])),
            Err(BlockError::ColumnCount)
        ));
        assert!(sanitize(columns(vec![column(json!([])); 3])).is_ok());

        let nested = columns(vec![column(json!([{ "id": "n", "type": "columns", "columns": [] }]))]);
        assert!(matches!(sanitize(nested), Err(BlockError::NestedColumns)));
    }

    #[test]
    fn a_columns_layout_must_match_its_column_count() {
        let columns = |count: usize, layout: &str| {
            let columns: Vec<Value> = (0..count).map(|i| json!({ "id": format!("col{i}") })).collect();
            sanitize(json!([{ "id": "c", "type": "columns", "layout": layout, "columns": columns }]))
        };
        let layout = |blocks: Vec<Block>| match &blocks[0] {
            Block::Columns { layout, .. } => *layout,
            _ => panic!("expected columns"),
        };

        assert_eq!(
            layout(columns(2, "1-2").expect("valid")),
            Some(ColumnLayout::NarrowLeft)
        );
        assert_eq!(
            layout(columns(3, "1-2-1").expect("valid")),
            Some(ColumnLayout::WideCenter)
        );
        assert_eq!(layout(columns(3, "2-1").expect("valid")), None);
        assert!(matches!(columns(2, "3-1"), Err(BlockError::Malformed(_))));
    }

    #[test]
    fn nested_blocks_count_toward_the_limit() {
        let paragraphs: Vec<Value> = (0..MAX_BLOCKS)
            .map(|i| json!({ "id": format!("p{i}"), "type": "paragraph", "html": "x" }))
            .collect();
        let blocks = json!([{ "id": "c", "type": "columns", "columns": [{ "id": "a", "blocks": paragraphs }] }]);

        assert!(matches!(sanitize(blocks), Err(BlockError::TooMany)));
    }

    #[test]
    fn a_template_wraps_content_where_its_content_block_sits() {
        let paragraph = |id: &str| Block::Paragraph {
            id: id.into(),
            html: id.into(),
        };
        let slot = || Block::Content { id: "slot".into() };
        let ids = |blocks: &[Block]| {
            serde_json::to_value(blocks)
                .expect("blocks")
                .as_array()
                .expect("list")
                .iter()
                .map(|block| block["id"].as_str().expect("id").to_owned())
                .collect::<Vec<_>>()
        };

        let wrapped = compose(
            vec![paragraph("b1"), slot(), paragraph("b2"), slot()],
            vec![paragraph("b1")],
        );
        assert_eq!(ids(&wrapped), ["template-b1", "b1", "template-b2"]);

        let appended = compose(vec![paragraph("b1")], vec![paragraph("b1")]);
        assert_eq!(ids(&appended), ["template-b1", "b1"]);

        let sidebar = compose(
            vec![Block::Columns {
                id: "c".into(),
                layout: None,
                columns: vec![
                    Column {
                        id: "main".into(),
                        blocks: vec![slot()],
                    },
                    Column {
                        id: "side".into(),
                        blocks: vec![paragraph("b2")],
                    },
                ],
            }],
            vec![paragraph("b1")],
        );
        let Block::Columns { columns, .. } = &sidebar[0] else {
            panic!("expected columns");
        };
        assert_eq!(ids(&columns[0].blocks), ["b1"]);
        assert_eq!(ids(&columns[1].blocks), ["template-b2"]);
        assert_eq!(sidebar.len(), 1);
    }

    #[test]
    fn content_blocks_are_dropped_outside_templates() {
        let blocks = sanitize(json!([
            { "id": "s", "type": "content" },
            { "id": "c", "type": "columns", "columns": [{ "id": "a", "blocks": [{ "id": "s2", "type": "content" }] }] },
        ]))
        .expect("valid blocks");

        let blocks = without_slots(blocks);

        assert!(matches!(&blocks[..], [Block::Columns { columns, .. }] if columns[0].blocks.is_empty()));
    }

    #[test]
    fn only_video_hosts_can_be_embedded() {
        assert_eq!(
            embed_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=1").as_deref(),
            Some("https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ")
        );
        assert_eq!(
            embed_url("https://youtu.be/abc_123").as_deref(),
            Some("https://www.youtube-nocookie.com/embed/abc_123")
        );
        assert_eq!(
            embed_url("https://vimeo.com/12345").as_deref(),
            Some("https://player.vimeo.com/video/12345")
        );
        assert_eq!(embed_url("https://evil.example/embed"), None);
    }

    #[test]
    fn plugin_forms_only_post_to_the_plugins_own_pages() {
        let html = concat!(
            r#"<form action="/shop/cart" method="POST" onsubmit="x()"><input type="password" name="q" class="shop-q other">"#,
            r#"<select name="v" data-autosubmit="1"><option value="1" selected>One</option></select>"#,
            r#"<button type="submit" formaction="/admin/users/1">Add</button></form>"#,
            r#"<form action="/admin/users/1" method="post"><button>Win</button></form>"#,
            r#"<form action="/shopping/../admin" method="delete"></form><form action="//evil.example/shop/x"></form>"#,
        );

        let cleaned = clean_interactive_html(html, "shop", Some("/shop"));

        assert!(
            cleaned.contains(r#"<form action="/shop/cart" method="post">"#),
            "{cleaned}"
        );
        assert!(
            cleaned.contains(r#"<input type="text" name="q" class="shop-q">"#),
            "{cleaned}"
        );
        assert!(cleaned.contains(r#"data-autosubmit="1""#));
        assert!(!cleaned.contains("/admin"), "{cleaned}");
        assert!(!cleaned.contains("evil"), "{cleaned}");
        assert!(!cleaned.contains("onsubmit") && !cleaned.contains("formaction") && !cleaned.contains("delete"));

        let without_pages = clean_interactive_html(html, "shop", None);
        assert!(!without_pages.contains("action="), "{without_pages}");

        let from_an_editor = clean_plugin_html(html, "shop");
        assert!(!from_an_editor.contains("<form") && !from_an_editor.contains("<input"));
    }

    #[test]
    fn unsafe_urls_are_dropped() {
        assert_eq!(safe_url("javascript:alert(1)"), "");
        assert_eq!(safe_url("//evil.example"), "");
        assert_eq!(safe_url("/about"), "/about");
        assert_eq!(safe_url("https://example.com/x"), "https://example.com/x");
    }
}
