//! The looks a site can wear: the built-in themes, the ones enabled plugins add, the fonts they
//! ship, and the icon sets that can replace the admin's own.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::actions::plugins;
use crate::models::{Plugin, SiteSettings};
use crate::support::design::{BUILT_IN_FONTS, BlogLayout, Colors, Design, Layout, ReadingWidth, Typography};
use crate::support::plugins::manifest::{Font as FontDeclaration, FontFallback, FontWeight};

/// The theme a site starts with, and falls back to when the plugin behind its theme is gone.
pub const DEFAULT_THEME: &str = "classic";

/// A theme the site can switch to. A plugin's theme is known as `<plugin>:<theme>`.
#[derive(Clone, Debug, Serialize)]
pub struct Theme {
    pub id: String,
    pub label: String,
    pub description: String,
    pub plugin: Option<Provider>,
    /// What the theme itself sets. Everything else comes from [`Design::base`].
    #[serde(skip)]
    design: Design,
}

/// The plugin a theme came from.
#[derive(Clone, Debug, Serialize)]
pub struct Provider {
    pub slug: String,
    pub name: String,
    pub version: String,
}

/// A font a theme or a site owner can choose.
#[derive(Clone, Debug, Serialize)]
pub struct Font {
    pub id: String,
    pub label: String,
    /// The CSS `font-family` value that shows it.
    pub stack: String,
    /// The stylesheet that loads its files. Built-in fonts need none.
    pub stylesheet: Option<String>,
}

/// A theme with every token decided: its own values, with the owner's changes on top.
#[derive(Clone, Debug, Serialize)]
pub struct Look {
    pub theme: String,
    pub colors: Colors,
    pub typography: Typography,
    pub layout: Layout,
    pub stacks: Stacks,
    pub stylesheets: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Stacks {
    pub body: String,
    pub heading: String,
}

/// The glyphs a plugin offers in place of the admin's own icons.
#[derive(Clone, Debug, Serialize)]
pub struct IconSet {
    pub plugin: String,
    pub label: String,
    pub sprite: String,
    /// The admin's icon name to the id of the symbol in the sprite.
    pub map: BTreeMap<String, String>,
}

pub struct Catalog {
    themes: Vec<Theme>,
    fonts: Vec<Font>,
}

impl Catalog {
    pub async fn load() -> laravel::Result<Self> {
        Ok(Self::of(&plugins::enabled().await?))
    }

    /// The built-in themes and fonts, then those of the enabled plugins in the order they were installed.
    pub fn of(plugins: &[Plugin]) -> Self {
        let mut themes = built_in_themes();
        let mut fonts = built_in_fonts();

        for plugin in plugins {
            fonts.extend(plugin.manifest.fonts.iter().map(|font| plugin_font(plugin, font)));
            themes.extend(plugin.manifest.themes.iter().map(|theme| Theme {
                id: format!("{}:{}", plugin.slug, theme.name),
                label: theme.label.clone(),
                description: theme.description.clone(),
                plugin: Some(Provider {
                    slug: plugin.slug.clone(),
                    name: plugin.name.clone(),
                    version: plugin.version.clone(),
                }),
                design: with_own_fonts(theme.design(), plugin),
            }));
        }

        Self { themes, fonts }
    }

    pub fn themes(&self) -> &[Theme] {
        &self.themes
    }

    pub fn fonts(&self) -> &[Font] {
        &self.fonts
    }

    pub fn theme(&self, id: &str) -> Option<&Theme> {
        self.themes.iter().find(|theme| theme.id == id)
    }

    pub fn knows_font(&self, id: &str) -> bool {
        self.fonts.iter().any(|font| font.id == id)
    }

    /// The theme the site wears: the one chosen, or the default once its plugin is turned off or deleted.
    pub fn active(&self, site: &SiteSettings) -> &Theme {
        self.theme(&site.theme)
            .or_else(|| self.theme(DEFAULT_THEME))
            .expect("the default theme is built in")
    }

    /// Every token as the theme ships it.
    pub fn defaults(&self, theme: &Theme) -> Design {
        theme.design.clone().over(Design::base())
    }

    /// The theme as the site shows it, with what the owner changed.
    pub fn look(&self, theme: &Theme, site: &SiteSettings) -> Look {
        let customization = site.customizations.get(&theme.id).cloned().unwrap_or_default();

        self.look_with(theme, customization)
    }

    pub fn look_with(&self, theme: &Theme, mut customization: Design) -> Look {
        // A font whose plugin was removed since it was chosen gives way to the theme's own...
        let installed = |font: &Option<String>| font.as_deref().is_some_and(|id| self.knows_font(id));
        if !installed(&customization.typography.body_font) {
            customization.typography.body_font = None;
        }
        if !installed(&customization.typography.heading_font) {
            customization.typography.heading_font = None;
        }

        let design = customization.over(self.defaults(theme));
        let font = |id: &Option<String>| self.fonts.iter().find(|font| Some(&font.id) == id.as_ref());
        let body = font(&design.typography.body_font).unwrap_or(&self.fonts[0]);
        let heading = font(&design.typography.heading_font).unwrap_or(body);

        let mut stylesheets: Vec<String> = [body, heading]
            .iter()
            .filter_map(|font| font.stylesheet.clone())
            .collect();
        stylesheets.dedup();

        Look {
            theme: theme.id.clone(),
            stacks: Stacks {
                body: body.stack.clone(),
                heading: heading.stack.clone(),
            },
            stylesheets,
            colors: design.colors,
            typography: design.typography,
            layout: design.layout,
        }
    }
}

/// The icon sets the enabled plugins offer.
pub fn icon_sets(plugins: &[Plugin]) -> Vec<IconSet> {
    plugins
        .iter()
        .filter_map(|plugin| {
            let pack = plugin.manifest.icons.as_ref()?;

            Some(IconSet {
                plugin: plugin.slug.clone(),
                label: pack.label.clone(),
                sprite: format!("/plugins/{}/icons.svg?v={}", plugin.slug, plugin.version),
                map: pack.map.clone(),
            })
        })
        .collect()
}

/// The icon set the admin draws with, when one was chosen and its plugin is still turned on.
pub fn icon_set(plugins: &[Plugin], site: &SiteSettings) -> Option<IconSet> {
    let chosen = site.icon_pack.as_deref()?;

    icon_sets(plugins).into_iter().find(|set| set.plugin == chosen)
}

/// The `@font-face` rules that load a plugin's fonts from its own folder.
pub fn font_faces(plugin: &Plugin) -> String {
    let mut css = String::new();

    for font in &plugin.manifest.fonts {
        for file in &font.files {
            let weight = match file.weight {
                FontWeight::One(weight) => weight.to_string(),
                FontWeight::Range([lightest, boldest]) => format!("{lightest} {boldest}"),
            };

            css.push_str(&format!(
                "@font-face{{font-family:\"{family}\";src:url(\"/plugins/{slug}/fonts/{name}?v={version}\") format(\"{format}\");font-weight:{weight};font-style:{style};font-display:swap}}\n",
                family = family_name(plugin, font),
                slug = plugin.slug,
                name = file.file,
                version = plugin.version,
                format = file.format(),
                style = if file.italic { "italic" } else { "normal" },
            ));
        }
    }

    css
}

/// Two plugins may ship the same typeface, so each font is loaded under a name of its own.
fn family_name(plugin: &Plugin, font: &FontDeclaration) -> String {
    format!("plugin-{}-{}", plugin.slug, font.name)
}

fn plugin_font(plugin: &Plugin, font: &FontDeclaration) -> Font {
    let fallback = match font.fallback {
        FontFallback::SansSerif => "ui-sans-serif, system-ui, sans-serif",
        FontFallback::Serif => "ui-serif, Georgia, serif",
        FontFallback::Monospace => "ui-monospace, SFMono-Regular, Menlo, monospace",
    };

    Font {
        id: format!("{}:{}", plugin.slug, font.name),
        label: font.family.clone(),
        stack: format!("\"{}\", {fallback}", family_name(plugin, font)),
        stylesheet: Some(format!("/plugins/{}/fonts.css?v={}", plugin.slug, plugin.version)),
    }
}

/// A manifest names its own fonts plainly. Everywhere else they carry the plugin's slug.
fn with_own_fonts(mut design: Design, plugin: &Plugin) -> Design {
    let qualify = |font: &mut Option<String>| {
        if let Some(name) = font.as_deref().filter(|name| !BUILT_IN_FONTS.contains(name)) {
            *font = Some(format!("{}:{name}", plugin.slug));
        }
    };

    qualify(&mut design.typography.body_font);
    qualify(&mut design.typography.heading_font);

    design
}

fn built_in_fonts() -> Vec<Font> {
    [("sans", "Sans-serif"), ("serif", "Serif"), ("mono", "Monospace")]
        .into_iter()
        .map(|(id, label)| Font {
            id: id.to_owned(),
            label: label.to_owned(),
            stack: format!("var(--font-{id})"),
            stylesheet: None,
        })
        .collect()
}

fn built_in_themes() -> Vec<Theme> {
    let theme = |id: &str, label: &str, description: &str, design: Design| Theme {
        id: id.to_owned(),
        label: label.to_owned(),
        description: description.to_owned(),
        plugin: None,
        design,
    };
    let colors = |background: &str, text: &str, muted: &str, surface: &str, border: &str| Colors {
        background: Some(background.to_owned()),
        text: Some(text.to_owned()),
        muted: Some(muted.to_owned()),
        surface: Some(surface.to_owned()),
        border: Some(border.to_owned()),
        accent: None,
    };

    vec![
        theme(
            DEFAULT_THEME,
            "Classic",
            "A clean, friendly blog layout with a sidebar for categories.",
            Design::default(),
        ),
        theme(
            "minimal",
            "Minimal",
            "Centered single-column reading with generous whitespace.",
            Design {
                colors: colors("#fdfdfc", "#1b1b18", "#6b6a66", "#fdfdfc", "#ecebe7"),
                layout: Layout {
                    blog: Some(BlogLayout::Centered),
                    reading_width: None,
                },
                ..Design::default()
            },
        ),
        theme(
            "editorial",
            "Editorial",
            "Magazine-style grid with large featured images.",
            Design {
                colors: colors("#f4f1ea", "#14110f", "#5d574f", "#ffffff", "#ddd6c8"),
                layout: Layout {
                    blog: Some(BlogLayout::Grid),
                    reading_width: Some(ReadingWidth::Wide),
                },
                ..Design::default()
            },
        ),
        theme(
            "midnight",
            "Midnight",
            "A dark theme that is easy on the eyes.",
            Design {
                colors: colors("#0f172a", "#e2e8f0", "#94a3b8", "#1e293b", "#334155"),
                ..Design::default()
            },
        ),
    ]
}
