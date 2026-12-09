//! Design tokens: the colors, type and layout a theme sets and a site owner may override.
//!
//! Every token is optional, so the same shape describes a whole theme, the part of one a plugin
//! declares, and the few values an owner changed. Layers are combined with [`Design::over`].

use serde::{Deserialize, Serialize};

/// The fonts every site has without installing anything.
pub const BUILT_IN_FONTS: [&str; 3] = ["sans", "serif", "mono"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Design {
    pub colors: Colors,
    pub typography: Typography,
    pub layout: Layout,
}

/// Each color is written `#rrggbb`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Colors {
    pub background: Option<String>,
    pub text: Option<String>,
    pub muted: Option<String>,
    pub surface: Option<String>,
    pub border: Option<String>,
    pub accent: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Typography {
    /// A built-in font (`sans`, `serif`, `mono`) or one a plugin ships, as `<plugin>:<font>`.
    pub body_font: Option<String>,
    /// Headings use the body font when this is left out.
    pub heading_font: Option<String>,
    /// The size of body text in pixels. Every other size on the site scales with it.
    pub base_size: Option<u8>,
    pub line_height: Option<f64>,
    pub body_weight: Option<u16>,
    /// Multiplies the size of every heading.
    pub heading_scale: Option<f64>,
    pub heading_weight: Option<u16>,
    pub heading_style: Option<FontStyle>,
    pub heading_transform: Option<TextTransform>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontStyle {
    Normal,
    Italic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextTransform {
    None,
    Uppercase,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Layout {
    pub blog: Option<BlogLayout>,
    pub reading_width: Option<ReadingWidth>,
}

/// How the list of posts is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlogLayout {
    /// Posts beside a column with the search box and categories.
    Sidebar,
    /// One narrow column.
    Centered,
    /// Cards in a grid.
    Grid,
}

/// How wide a post's text runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingWidth {
    Normal,
    Wide,
}

/// A token that can't be used, as the path of the field and what is wrong with it.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{field} {problem}")]
pub struct InvalidToken {
    pub field: &'static str,
    pub problem: &'static str,
}

impl Design {
    /// The look every theme starts from, with a value for every token except the heading font.
    pub fn base() -> Self {
        Self {
            colors: Colors {
                background: Some("#ffffff".into()),
                text: Some("#1b1b18".into()),
                muted: Some("#6b6a66".into()),
                surface: Some("#f7f7f5".into()),
                border: Some("#e5e4df".into()),
                accent: Some("#2563eb".into()),
            },
            typography: Typography {
                body_font: Some("sans".into()),
                heading_font: None,
                base_size: Some(16),
                line_height: Some(1.75),
                body_weight: Some(400),
                heading_scale: Some(1.0),
                heading_weight: Some(600),
                heading_style: Some(FontStyle::Normal),
                heading_transform: Some(TextTransform::None),
            },
            layout: Layout {
                blog: Some(BlogLayout::Sidebar),
                reading_width: Some(ReadingWidth::Normal),
            },
        }
    }

    /// This design where it says something, and `under` everywhere else.
    pub fn over(self, under: Design) -> Design {
        let (colors, lower) = (self.colors, under.colors);
        let colors = Colors {
            background: colors.background.or(lower.background),
            text: colors.text.or(lower.text),
            muted: colors.muted.or(lower.muted),
            surface: colors.surface.or(lower.surface),
            border: colors.border.or(lower.border),
            accent: colors.accent.or(lower.accent),
        };

        let (type_, lower) = (self.typography, under.typography);
        let typography = Typography {
            body_font: type_.body_font.or(lower.body_font),
            heading_font: type_.heading_font.or(lower.heading_font),
            base_size: type_.base_size.or(lower.base_size),
            line_height: type_.line_height.or(lower.line_height),
            body_weight: type_.body_weight.or(lower.body_weight),
            heading_scale: type_.heading_scale.or(lower.heading_scale),
            heading_weight: type_.heading_weight.or(lower.heading_weight),
            heading_style: type_.heading_style.or(lower.heading_style),
            heading_transform: type_.heading_transform.or(lower.heading_transform),
        };

        let layout = Layout {
            blog: self.layout.blog.or(under.layout.blog),
            reading_width: self.layout.reading_width.or(under.layout.reading_width),
        };

        Design {
            colors,
            typography,
            layout,
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Design::default()
    }

    /// Check every token that was given. `knows_font` says whether a font id can be used here.
    pub fn validate(&self, knows_font: impl Fn(&str) -> bool) -> Result<(), InvalidToken> {
        let invalid = |field, problem| Err(InvalidToken { field, problem });

        let colors = [
            ("colors.background", &self.colors.background),
            ("colors.text", &self.colors.text),
            ("colors.muted", &self.colors.muted),
            ("colors.surface", &self.colors.surface),
            ("colors.border", &self.colors.border),
            ("colors.accent", &self.colors.accent),
        ];
        for (field, color) in colors {
            if color.as_deref().is_some_and(|color| !is_hex_color(color)) {
                return invalid(field, "must be a color like #1e90ff");
            }
        }

        let typography = &self.typography;
        let fonts = [
            ("typography.body_font", &typography.body_font),
            ("typography.heading_font", &typography.heading_font),
        ];
        for (field, font) in fonts {
            if font.as_deref().is_some_and(|font| !knows_font(font)) {
                return invalid(field, "must be sans, serif, mono or an installed font");
            }
        }

        if typography.base_size.is_some_and(|size| !(12..=24).contains(&size)) {
            return invalid("typography.base_size", "must be between 12 and 24 pixels");
        }
        if typography
            .line_height
            .is_some_and(|height| !(1.0..=2.5).contains(&height))
        {
            return invalid("typography.line_height", "must be between 1 and 2.5");
        }
        if typography
            .heading_scale
            .is_some_and(|scale| !(0.75..=1.75).contains(&scale))
        {
            return invalid("typography.heading_scale", "must be between 0.75 and 1.75");
        }

        let weights = [
            ("typography.body_weight", typography.body_weight),
            ("typography.heading_weight", typography.heading_weight),
        ];
        for (field, weight) in weights {
            if weight.is_some_and(|weight| !is_font_weight(weight)) {
                return invalid(field, "must be a weight from 100 to 900, in hundreds");
            }
        }

        Ok(())
    }
}

pub fn is_hex_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn is_font_weight(weight: u16) -> bool {
    (100..=900).contains(&weight) && weight.is_multiple_of(100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_upper_layer_wins_only_where_it_says_something() {
        let owner = Design {
            colors: Colors {
                accent: Some("#ff8800".into()),
                ..Colors::default()
            },
            typography: Typography {
                base_size: Some(18),
                ..Typography::default()
            },
            ..Design::default()
        };

        let look = owner.over(Design::base());

        assert_eq!(look.colors.accent.as_deref(), Some("#ff8800"));
        assert_eq!(look.colors.background.as_deref(), Some("#ffffff"));
        assert_eq!(look.typography.base_size, Some(18));
        assert_eq!(look.typography.heading_weight, Some(600));
        assert_eq!(look.layout.blog, Some(BlogLayout::Sidebar));
    }

    #[test]
    fn tokens_outside_their_range_are_named() {
        let design = |source: &str| toml::from_str::<Design>(source).expect("design");
        let field = |source: &str| {
            design(source)
                .validate(|font| BUILT_IN_FONTS.contains(&font))
                .expect_err("invalid")
                .field
        };

        assert!(Design::base().validate(|font| font == "sans").is_ok());
        assert!(Design::default().validate(|_| false).is_ok());
        assert_eq!(field("[colors]\nbackground = \"red\""), "colors.background");
        assert_eq!(field("[colors]\naccent = \"#12345g\""), "colors.accent");
        assert_eq!(field("[typography]\nbody_font = \"comic\""), "typography.body_font");
        assert_eq!(field("[typography]\nbase_size = 40"), "typography.base_size");
        assert_eq!(field("[typography]\nline_height = 4.0"), "typography.line_height");
        assert_eq!(field("[typography]\nheading_weight = 650"), "typography.heading_weight");
        assert!(toml::from_str::<Design>("[colors]\nbackgroud = \"#ffffff\"").is_err());
    }
}
