//! A plugin's optional `style.css` and `icon.svg`, checked so they can only affect the plugin's own blocks.

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AssetError {
    #[error("style.css can't use {0}.")]
    ForbiddenCss(&'static str),
    #[error("style.css could not be read: unbalanced braces.")]
    MalformedCss,
    #[error("icon.svg is not an SVG image.")]
    NotSvg,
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
    fn icons_must_be_svg() {
        assert!(check_svg(b"<svg xmlns='http://www.w3.org/2000/svg'/>").is_ok());
        assert!(check_svg(b"<?xml version='1.0'?><svg/>").is_ok());
        assert_eq!(check_svg(b"<html></html>"), Err(AssetError::NotSvg));
    }
}
