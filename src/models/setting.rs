use std::collections::BTreeMap;

use laravel::auth::policy;
use laravel::model::{model, row};
use laravel::time::Timestamp;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::models::User;
use crate::support::design::Design;

/// One site setting, stored as a JSON value under a unique key.
#[model]
pub struct Setting {
    pub id: u64,
    pub key: String,
    pub value: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Every site-wide option, with WordPress-like defaults.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteSettings {
    pub site_title: String,
    pub tagline: String,
    /// The active theme: a built-in one, or a plugin's as `<plugin>:<theme>`.
    pub theme: String,
    /// What the owner changed in each theme they customized, by the theme's id.
    #[serde(deserialize_with = "readable_customizations")]
    pub customizations: BTreeMap<String, Design>,
    /// The plugin whose icons the admin draws with, in place of its own.
    pub icon_pack: Option<String>,
    pub posts_per_page: u32,
    pub comments_enabled: bool,
    pub comment_moderation: bool,
    pub allow_guest_comments: bool,
    pub show_comments_closed: bool,
    pub front_page_id: Option<u64>,
    pub show_author: bool,
    pub footer_text: String,
    pub registration_enabled: bool,
    pub error_pages: ErrorPages,
}

/// Which parts of the site's frame surround a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageChrome {
    pub show_header: bool,
    pub show_navigation: bool,
    pub show_footer: bool,
}

impl Default for PageChrome {
    fn default() -> Self {
        Self {
            show_header: true,
            show_navigation: true,
            show_footer: true,
        }
    }
}

/// The frame around error pages, chosen separately for the visitor's mistakes (4xx) and ours (5xx).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ErrorPages {
    pub client: PageChrome,
    pub server: PageChrome,
}

impl Default for SiteSettings {
    fn default() -> Self {
        Self {
            site_title: laravel::config().app.name.clone(),
            tagline: "Just another CMS site".to_owned(),
            theme: "classic".to_owned(),
            customizations: BTreeMap::new(),
            icon_pack: None,
            posts_per_page: 10,
            comments_enabled: false,
            comment_moderation: true,
            allow_guest_comments: true,
            show_comments_closed: false,
            front_page_id: None,
            show_author: true,
            footer_text: String::new(),
            registration_enabled: true,
            error_pages: ErrorPages::default(),
        }
    }
}

impl SiteSettings {
    pub async fn load() -> laravel::Result<Self> {
        let mut map = serde_json::Map::new();

        for setting in Setting::all().await? {
            map.insert(setting.key, setting.value);
        }

        carry_over_site_wide_look(&mut map);

        Ok(serde_json::from_value(Value::Object(map))?)
    }

    pub async fn save(&self) -> laravel::Result<()> {
        let Value::Object(map) = serde_json::to_value(self)? else {
            return Err(laravel::Error::msg("settings must serialize to an object"));
        };

        let now = laravel::now().timestamp();
        let rows: Vec<_> = map
            .into_iter()
            .map(|(key, value)| {
                row!(Setting {
                    key,
                    value,
                    created_at: now,
                    updated_at: now
                })
            })
            .collect();

        Setting::upsert(rows, [Setting::key], (Setting::value, Setting::updated_at)).await?;

        Ok(())
    }
}

/// Sites set up before themes could be customized one by one stored a single accent color and
/// font. They become the customization of the theme the site was wearing, and are never read again.
fn carry_over_site_wide_look(settings: &mut serde_json::Map<String, Value>) {
    if settings.contains_key("customizations")
        || !["accent_color", "font"].iter().any(|key| settings.contains_key(*key))
    {
        return;
    }

    let theme = settings.get("theme").and_then(Value::as_str).unwrap_or("classic");
    let customization = json!({
        "colors": { "accent": settings.get("accent_color") },
        "typography": { "body_font": settings.get("font") },
    });

    settings.insert("customizations".into(), json!({ theme: customization }));
}

/// A customization this build can't read, saved by a newer one, is dropped rather than allowed
/// to stop every page that loads the settings.
fn readable_customizations<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<String, Design>, D::Error> {
    let saved = BTreeMap::<String, Value>::deserialize(deserializer)?;

    Ok(saved
        .into_iter()
        .filter_map(|(theme, design)| Some((theme, serde_json::from_value(design).ok()?)))
        .collect())
}

/// Site-wide abilities that don't belong to a record: settings, appearance, and users.
pub struct SitePolicy;

#[policy]
impl SitePolicy {
    fn before(user: &User) -> Option<bool> {
        user.is_administrator().then_some(true)
    }

    pub fn manage_settings(_user: &User) -> bool {
        false
    }

    pub fn manage_appearance(_user: &User) -> bool {
        false
    }

    pub fn manage_users(_user: &User) -> bool {
        false
    }

    pub fn manage_plugins(_user: &User) -> bool {
        false
    }
}
