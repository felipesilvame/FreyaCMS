use laravel::model::{BelongsTo, HasMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::support::plugins::{Manifest, Permissions};

/// Where an installed plugin came from, which decides how it is updated.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PluginSource {
    Upload,
    Github,
    Folder,
}

/// An installed plugin. Its files live on the `plugins` disk under its slug.
#[model(route_key = "slug")]
pub struct Plugin {
    pub id: u64,
    pub slug: String,
    pub name: String,
    pub version: String,
    pub source: PluginSource,
    pub repository: Option<String>,
    #[default]
    pub enabled: bool,
    pub manifest: Manifest,
    pub approved_permissions: Permissions,
    pub settings: Value,
    pub previous_version: Option<String>,
    /// The version the plugin's stored data was last prepared for, by its upgrade step if it has one.
    pub data_version: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub data: HasMany<PluginDatum>,
}

impl Plugin {
    pub fn module_path(&self) -> String {
        format!("{}/plugin.wasm", self.slug)
    }

    /// What the plugin both asked for and was granted.
    pub fn granted(&self) -> Permissions {
        self.manifest.permissions.granted(&self.approved_permissions)
    }

    /// Where the plugin's site routes live, like `/shop`.
    pub fn site_prefix(&self) -> Option<String> {
        self.manifest.mount.as_ref().map(|mount| format!("/{mount}"))
    }

    pub fn admin_prefix(&self) -> String {
        format!("/admin/x/{}", self.slug)
    }

    pub fn api_prefix(&self) -> String {
        format!("/api/x/{}", self.slug)
    }

    /// Whether the plugin asks for more than the admin approved, so it must be approved again.
    pub fn needs_approval(&self) -> bool {
        !self.manifest.permissions.is_covered_by(&self.approved_permissions)
    }
}

/// One entry of a plugin's key/value store.
#[model(table = "plugin_data")]
pub struct PluginDatum {
    pub id: u64,
    pub plugin_id: u64,
    pub key: String,
    pub value: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub plugin: BelongsTo<Plugin>,
}
