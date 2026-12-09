//! A plugin's optional `style.css`, `icon.svg`, `icons.svg` and fonts, checked so the stylesheet
//! can only affect the plugin's own blocks and the images and fonts are only ever what they claim.

use std::collections::HashSet;

use xmlparser::{ElementEnd, Token, Tokenizer};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AssetError {
    #[error("style.css can't use {0}.")]
    ForbiddenCss(&'static str),
    #[error("style.css could not be read: unbalanced braces.")]
    MalformedCss,
    #[error("icon.svg is not an SVG image.")]
    NotSvg,
    #[error("icons.svg could not be read as an SVG sprite: an <svg> holding <symbol> elements.")]
    MalformedSprite,
    #[error("icons.svg can't contain <{0}>. Icons are drawn with paths and basic shapes only.")]
    SpriteElement(String),
    #[error("icons.svg has more than one symbol called {0}.")]
    DuplicateSymbol(String),
    #[error("icons.svg: the {attribute} of <{element}> has a value icons can't use.")]
    SpriteValue { element: String, attribute: String },
    #[error("icons.svg nests its shapes too deeply.")]
    SpriteTooDeep,
    #[error("fonts/{0} is not a font file of the kind its name says.")]
    NotFont(String),
}

const FORBIDDEN_CSS: [&str; 6] = ["@import", "@font-face", "url(", "expression(", "</", "\\"];

/// Prefix every selector with `.plugin-<slug>`, so the stylesheet styles only that plugin's blocks.
/// Only plain rules and `@media` groups are accepted; anything that loads resources is refused.
pub fn scope_css(css: &str, slug: &str) -> Result<String, AssetError> {
    let css = strip_comments(css);
    let lower = css.to_ascii_lowercase();

    for forbidden in FORBIDDEN_CSS {
        if lower.contains(forbidden) {
            return Err(AssetError::ForbiddenCss(forbidden));
        }
    }

    let scope = format!(".plugin-{slug}");
    let mut out = String::with_capacity(css.len() + 64);
    scope_rules(&css, &scope, &mut out)?;

    Ok(out)
}

fn scope_rules(css: &str, scope: &str, out: &mut String) -> Result<(), AssetError> {
    let mut rest = css;

    while let Some(open) = rest.find('{') {
        let prelude = rest[..open].trim();
        let close = matching_brace(rest, open).ok_or(AssetError::MalformedCss)?;
        let body = &rest[open + 1..close];

        if prelude.is_empty() || prelude.contains('}') || prelude.contains(';') {
            return Err(AssetError::MalformedCss);
        }

        if let Some(query) = prelude.strip_prefix("@media") {
            out.push_str("@media");
            out.push_str(query);
            out.push('{');
            scope_rules(body, scope, out)?;
            out.push('}');
        } else if prelude.starts_with('@') {
            return Err(AssetError::ForbiddenCss("at-rules other than @media"));
        } else {
            if body.contains('{') {
                return Err(AssetError::MalformedCss);
            }

            let selectors: Vec<String> = prelude
                .split(',')
                .map(|selector| format!("{scope} {}", selector.trim()))
                .collect();
            out.push_str(&selectors.join(","));
            out.push('{');
            out.push_str(body.trim());
            out.push('}');
        }

        rest = &rest[close + 1..];
    }

    if !rest.trim().is_empty() || rest.contains('}') {
        return Err(AssetError::MalformedCss);
    }

    Ok(())
}

fn matching_brace(css: &str, open: usize) -> Option<usize> {
    let mut depth = 0;

    for (index, c) in css[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + index);
                }
            }
            _ => {}
        }
    }

    None
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;

    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start + 2..].split_once("*/").map_or("", |(_, after)| after);
    }
    out.push_str(rest);

    out
}

/// The icon is served as an image with a script-blocking policy, so this only checks it is an SVG at all.
pub fn check_svg(bytes: &[u8]) -> Result<(), AssetError> {
    let text = std::str::from_utf8(bytes).map_err(|_| AssetError::NotSvg)?;
    let start = text.trim_start().trim_start_matches('\u{feff}');
    let is_svg = start.starts_with("<svg") || (start.starts_with("<?xml") && start.contains("<svg"));

    if !is_svg {
        return Err(AssetError::NotSvg);
    }

    Ok(())
}

/// An icon sprite rebuilt from the few things icons need, and the ids of the symbols it holds.
#[derive(Debug, PartialEq, Eq)]
pub struct Sprite {
    pub svg: String,
    pub symbols: Vec<String>,
}

const MAX_DEPTH: usize = 12;
const MAX_VALUE_LENGTH: usize = 40_000;

const SHAPES: [&str; 8] = ["path", "circle", "ellipse", "rect", "line", "polyline", "polygon", "g"];

/// Elements that describe an icon without drawing anything. They are left out with all they contain.
const DESCRIPTIONS: [&str; 3] = ["title", "desc", "metadata"];

const GEOMETRY: [&str; 17] = [
    "d",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "x",
    "y",
    "x1",
    "y1",
    "x2",
    "y2",
    "width",
    "height",
    "points",
    "transform",
    "pathLength",
];

const PRESENTATION: [&str; 14] = [
    "fill",
    "stroke",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
    "fill-rule",
    "clip-rule",
    "opacity",
    "fill-opacity",
    "stroke-opacity",
    "vector-effect",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Root,
    Definitions,
    Symbol,
    Shape,
    Description,
}

/// The element whose attributes are being read.
struct Opening<'a> {
    part: Part,
    name: &'a str,
    attributes: Vec<(&'a str, &'a str)>,
}

/// Rebuild an icon sprite from scratch, keeping only the symbols `wanted` names, their shapes and
/// the attributes that draw them. The admin places these symbols in its own pages, so nothing
/// that can load a resource, run a script or style the page around it may survive: there are no
/// links, styles or event handlers in what this writes, and every value is plain numbers, names
/// and colors.
pub fn clean_sprite(source: &str, wanted: impl Fn(&str) -> bool) -> Result<Sprite, AssetError> {
    let mut svg = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg">"#);
    let mut symbols = Vec::new();
    let mut seen = HashSet::new();
    let mut open: Vec<(Part, &str)> = Vec::new();
    let mut opening: Option<Opening> = None;
    let mut has_root = false;

    for token in Tokenizer::from(source) {
        match token.map_err(|_| AssetError::MalformedSprite)? {
            Token::DtdStart { .. }
            | Token::EmptyDtd { .. }
            | Token::EntityDeclaration { .. }
            | Token::DtdEnd { .. } => {
                return Err(AssetError::SpriteElement("!DOCTYPE".into()));
            }
            Token::ElementStart { prefix, local, .. } => {
                let name = local.as_str();
                let part = part_of(open.last().map(|(part, _)| *part), name, prefix.is_empty())?;

                if part == Part::Root && std::mem::replace(&mut has_root, true) {
                    return Err(AssetError::MalformedSprite);
                }

                opening = Some(Opening {
                    part,
                    name,
                    attributes: Vec::new(),
                });
            }
            Token::Attribute {
                prefix, local, value, ..
            } => {
                let element = opening.as_mut().ok_or(AssetError::MalformedSprite)?;

                if prefix.is_empty() && is_kept(element.part, local.as_str()) {
                    element.attributes.push((local.as_str(), value.as_str()));
                }
            }
            Token::ElementEnd { end, .. } => match end {
                ElementEnd::Open | ElementEnd::Empty => {
                    let mut element = opening.take().ok_or(AssetError::MalformedSprite)?;

                    if element.part == Part::Symbol {
                        match symbol_id(&element).filter(|id| wanted(id)) {
                            Some(id) if !seen.insert(id) => return Err(AssetError::DuplicateSymbol(id.to_owned())),
                            Some(id) => symbols.push(id.to_owned()),
                            None => element.part = Part::Description,
                        }
                    }
                    if open.len() >= MAX_DEPTH {
                        return Err(AssetError::SpriteTooDeep);
                    }

                    let is_empty = end == ElementEnd::Empty;
                    write_tag(&mut svg, &element, is_empty)?;

                    if !is_empty {
                        open.push((element.part, element.name));
                    }
                }
                ElementEnd::Close(_, local) => {
                    let (part, name) = open.pop().ok_or(AssetError::MalformedSprite)?;

                    if name != local.as_str() {
                        return Err(AssetError::MalformedSprite);
                    }
                    if matches!(part, Part::Symbol | Part::Shape) {
                        svg.push_str(&format!("</{name}>"));
                    }
                }
            },
            _ => {}
        }
    }

    if !has_root || !open.is_empty() {
        return Err(AssetError::MalformedSprite);
    }

    svg.push_str("</svg>");

    Ok(Sprite { svg, symbols })
}

/// What an element is, given where it sits. Anything that has no place in an icon refuses the sprite.
fn part_of(parent: Option<Part>, name: &str, plain: bool) -> Result<Part, AssetError> {
    let refused = || Err(AssetError::SpriteElement(name.to_owned()));

    if parent == Some(Part::Description) {
        return Ok(Part::Description);
    }
    if !plain {
        return refused();
    }

    match (parent, name) {
        (None, "svg") => Ok(Part::Root),
        (None, _) => Err(AssetError::MalformedSprite),
        (Some(_), name) if DESCRIPTIONS.contains(&name) => Ok(Part::Description),
        (Some(Part::Root | Part::Definitions), "defs") => Ok(Part::Definitions),
        (Some(Part::Root | Part::Definitions), "symbol") => Ok(Part::Symbol),
        (Some(Part::Symbol | Part::Shape), name) if SHAPES.contains(&name) => Ok(Part::Shape),
        _ => refused(),
    }
}

fn is_kept(part: Part, attribute: &str) -> bool {
    match part {
        Part::Symbol => matches!(attribute, "id" | "viewBox") || PRESENTATION.contains(&attribute),
        Part::Shape => GEOMETRY.contains(&attribute) || PRESENTATION.contains(&attribute),
        Part::Root | Part::Definitions | Part::Description => false,
    }
}

fn symbol_id<'a>(element: &Opening<'a>) -> Option<&'a str> {
    element
        .attributes
        .iter()
        .find(|(name, _)| *name == "id")
        .map(|(_, id)| *id)
}

fn write_tag(svg: &mut String, element: &Opening, is_empty: bool) -> Result<(), AssetError> {
    if !matches!(element.part, Part::Symbol | Part::Shape) {
        return Ok(());
    }

    svg.push('<');
    svg.push_str(element.name);

    for (attribute, value) in &element.attributes {
        if !is_plain_value(value) {
            return Err(AssetError::SpriteValue {
                element: element.name.to_owned(),
                attribute: (*attribute).to_owned(),
            });
        }

        svg.push_str(&format!(" {attribute}=\"{}\"", value.trim()));
    }

    svg.push_str(if is_empty { "/>" } else { ">" });

    Ok(())
}

/// Numbers, names, hex colors and transform lists. No quotes, entities or references to elsewhere.
fn is_plain_value(value: &str) -> bool {
    value.len() <= MAX_VALUE_LENGTH
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c.is_ascii_whitespace() || "#.,()%+-_".contains(c))
        && !value.to_ascii_lowercase().contains("url(")
}

/// A font is served to every visitor, so the file must at least start as its extension promises.
pub fn check_font(name: &str, bytes: &[u8]) -> Result<(), AssetError> {
    let signatures: &[&[u8]] = match name.rsplit('.').next() {
        Some("woff2") => &[b"wOF2"],
        Some("woff") => &[b"wOFF"],
        Some("otf") => &[b"OTTO"],
        Some("ttf") => &[&[0, 1, 0, 0], b"true"],
        _ => &[],
    };

    if !signatures.iter().any(|signature| bytes.starts_with(signature)) {
        return Err(AssetError::NotFont(name.to_owned()));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_selector_is_scoped_to_the_plugin() {
        let css = "/* card */ .card, h3 { color: red }\n@media (min-width: 640px) { .card { padding: 2rem } }";

        assert_eq!(
            scope_css(css, "callout").unwrap(),
            ".plugin-callout .card,.plugin-callout h3{color: red}@media (min-width: 640px){.plugin-callout .card{padding: 2rem}}"
        );
    }

    #[test]
    fn stylesheets_cannot_load_resources_or_break_out() {
        assert!(scope_css("@import 'x.css';", "a").is_err());
        assert!(scope_css(".a { background: URL(https://x) }", "a").is_err());
        assert!(scope_css("@keyframes x { from {} }", "a").is_err());
        assert!(scope_css(".a { color: red } } body { display: none }", "a").is_err());
        assert!(scope_css(".a { color: red", "a").is_err());
    }

    #[test]
    fn a_sprite_is_rebuilt_from_symbols_and_shapes_only() {
        let source = r##"<?xml version="1.0"?>
            <!-- Font Awesome Free -->
            <svg xmlns="http://www.w3.org/2000/svg" style="display: none" onload="alert(1)">
                <defs>
                    <symbol id="house" viewBox="0 0 576 512" class="fa" data-x="1">
                        <title>House</title>
                        <path d="M575.8 255.5c0 18-15 32.1-32 32.1z" onclick="alert(1)" style="fill: red"/>
                    </symbol>
                </defs>
                <symbol id="tag_2" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
                    <g transform="rotate(45 12 12)"><circle cx="12" cy="12" r="3" fill="#ff8800"></circle></g>
                </symbol>
                <symbol id="unused" viewBox="0 0 24 24"><script>alert(1)</script></symbol>
                <symbol viewBox="0 0 24 24"><path d="M0 0"/></symbol>
            </svg>"##;

        let sprite = clean_sprite(source, |id| id != "unused").expect("sprite");

        assert_eq!(sprite.symbols, ["house", "tag_2"]);
        assert_eq!(
            sprite.svg,
            concat!(
                r##"<svg xmlns="http://www.w3.org/2000/svg">"##,
                r##"<symbol id="house" viewBox="0 0 576 512">"##,
                r##"<path d="M575.8 255.5c0 18-15 32.1-32 32.1z"/></symbol>"##,
                r##"<symbol id="tag_2" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">"##,
                r##"<g transform="rotate(45 12 12)"><circle cx="12" cy="12" r="3" fill="#ff8800"></circle></g>"##,
                r##"</symbol></svg>"##,
            )
        );
    }

    #[test]
    fn a_sprite_cannot_carry_scripts_links_or_references() {
        let symbol = |inside: &str| format!(r#"<svg><symbol id="a" viewBox="0 0 1 1">{inside}</symbol></svg>"#);

        for (inside, element) in [
            ("<script>alert(1)</script>", "script"),
            ("<foreignObject><iframe/></foreignObject>", "foreignObject"),
            (r##"<use href="#b"/>"##, "use"),
            (r#"<image href="https://example.com/x.png"/>"#, "image"),
            ("<style>* { display: none }</style>", "style"),
            (r#"<a href="javascript:alert(1)"><path d="M0 0"/></a>"#, "a"),
            (r#"<animate attributeName="d"/>"#, "animate"),
            (r#"<svg:path d="M0 0"/>"#, "path"),
        ] {
            assert_eq!(
                clean_sprite(&symbol(inside), |_| true),
                Err(AssetError::SpriteElement(element.into())),
                "{inside}"
            );
        }

        for inside in [
            r##"<path d="M0 0" fill="url(#gradient)"/>"##,
            r#"<path d="M0 0" fill="URL(https://example.com/x.svg)"/>"#,
            r#"<path d="M0 0&quot; onload=&quot;alert(1)"/>"#,
            r#"<path d="M0 0" transform="rotate(45);x:expression"/>"#,
        ] {
            assert!(
                matches!(
                    clean_sprite(&symbol(inside), |_| true),
                    Err(AssetError::SpriteValue { .. })
                ),
                "{inside}"
            );
        }

        assert_eq!(
            clean_sprite(r#"<!DOCTYPE svg [<!ENTITY x "y">]><svg><symbol id="a"/></svg>"#, |_| {
                true
            }),
            Err(AssetError::SpriteElement("!DOCTYPE".into()))
        );
    }

    #[test]
    fn a_sprite_is_one_svg_of_symbols() {
        for source in [
            "<html></html>",
            r#"<svg><symbol id="a"><path d="M0 0"/></svg>"#,
            r#"<svg><symbol id="a"/></svg><svg><symbol id="b"/></svg>"#,
            "not xml at all",
        ] {
            assert_eq!(
                clean_sprite(source, |_| true),
                Err(AssetError::MalformedSprite),
                "{source}"
            );
        }

        assert_eq!(
            clean_sprite(r#"<svg><symbol id="a"/><symbol id="a"/></svg>"#, |_| true),
            Err(AssetError::DuplicateSymbol("a".into()))
        );
        assert_eq!(
            clean_sprite(r#"<svg><path d="M0 0"/></svg>"#, |_| true),
            Err(AssetError::SpriteElement("path".into()))
        );
        assert!(
            clean_sprite("<svg></svg>", |_| true)
                .expect("sprite")
                .symbols
                .is_empty()
        );
    }

    #[test]
    fn fonts_must_start_as_their_extension_says() {
        assert!(check_font("inter.woff2", b"wOF2\0\x01").is_ok());
        assert!(check_font("inter.woff", b"wOFF....").is_ok());
        assert!(check_font("inter.otf", b"OTTO....").is_ok());
        assert!(check_font("inter.ttf", &[0, 1, 0, 0, 0, 12]).is_ok());
        assert_eq!(
            check_font("inter.woff2", b"<html>"),
            Err(AssetError::NotFont("inter.woff2".into()))
        );
        assert!(check_font("inter.woff2", b"wOFF....").is_err());
    }

    #[test]
    fn icons_must_be_svg() {
        assert!(check_svg(b"<svg xmlns='http://www.w3.org/2000/svg'/>").is_ok());
        assert!(check_svg(b"<?xml version='1.0'?><svg/>").is_ok());
        assert_eq!(check_svg(b"<html></html>"), Err(AssetError::NotSvg));
    }
}
