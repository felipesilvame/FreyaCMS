use laravel::auth::policy;
use laravel::model::{model, row};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::User;

/// One site setting, stored as a JSON value under a unique key.
#[model]
pub struct Setting {
    pub id: u64,
    pub key: String,
    pub value: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The themes a site owner can switch between without touching content.
pub const THEMES: [&str; 4] = ["classic", "minimal", "editorial", "midnight"];

/// Every site-wide option, with WordPress-like defaults.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteSettings {
    pub site_title: String,
    pub tagline: String,
    pub theme: String,
    pub accent_color: String,
    pub font: String,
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
            accent_color: "#2563eb".to_owned(),
            font: "sans".to_owned(),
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
