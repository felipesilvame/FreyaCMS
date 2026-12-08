//! `plugin.toml`: everything FreyaCMS knows about a plugin before running any of its code.

use std::collections::HashSet;

use laravel::db;
use serde::{Deserialize, Serialize};

/// The plugin API this build of FreyaCMS speaks. A plugin built for another one is refused.
pub const API_VERSION: u32 = 1;

const MAX_BLOCK_TYPES: usize = 20;
const MAX_FIELDS: usize = 30;
const MAX_HOSTS: usize = 10;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub slug: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    pub api: u32,
    #[serde(default)]
    pub permissions: Permissions,
    #[serde(default)]
    pub hooks: Hooks,
    #[serde(default)]
    pub blocks: Vec<BlockType>,
    #[serde(default)]
    pub settings: Vec<Field>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, db::Json)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    #[serde(default)]
    pub http: Vec<String>,
    #[serde(default)]
    pub storage: bool,
}

impl Permissions {
    /// Whether everything asked for here was already granted, so an update needs no new approval.
    pub fn is_covered_by(&self, approved: &Permissions) -> bool {
        (!self.storage || approved.storage) && self.http.iter().all(|host| approved.http.contains(host))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hooks {
    #[serde(default)]
    pub post_saving: bool,
    #[serde(default)]
    pub settings_saved: bool,
    #[serde(default)]
    pub events: Vec<PluginEvent>,
}

/// Site events a plugin can subscribe to. Each runs the plugin's `on_event` export from a queued job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PluginEvent {
    #[serde(rename = "post.published")]
    PostPublished,
    #[serde(rename = "comment.created")]
    CommentCreated,
    #[serde(rename = "media.uploaded")]
    MediaUploaded,
}

impl PluginEvent {
    pub fn name(self) -> &'static str {
        match self {
            Self::PostPublished => "post.published",
            Self::CommentCreated => "comment.created",
            Self::MediaUploaded => "media.uploaded",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockType {
    #[serde(rename = "type")]
    pub name: String,
    pub label: String,
    #[serde(default)]
    pub hint: String,
    #[serde(default)]
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    pub kind: FieldKind,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub help: String,
    #[serde(default)]
    pub default: Option<serde_json::Value>,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub fields: Vec<Field>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Text,
    Textarea,
    RichText,
    Url,
    Image,
    Select,
    Toggle,
    Number,
    Color,
    List,
}

#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    #[error("plugin.toml could not be read: {0}")]
    Syntax(#[from] toml::de::Error),
    #[error("plugin.toml: {0}")]
    Invalid(String),
}

impl Manifest {
    pub fn parse(source: &str) -> Result<Self, ManifestError> {
        let manifest: Manifest = toml::from_str(source)?;
        manifest.validate().map_err(ManifestError::Invalid)?;

        Ok(manifest)
    }

    pub fn semver(&self) -> semver::Version {
        semver::Version::parse(&self.version).unwrap_or(semver::Version::new(0, 0, 0))
    }

    pub fn block(&self, name: &str) -> Option<&BlockType> {
        self.blocks.iter().find(|block| block.name == name)
    }

    pub fn subscribes_to(&self, event: PluginEvent) -> bool {
        self.hooks.events.contains(&event)
    }

    /// The exports `plugin.wasm` must provide for the hooks declared here.
    pub fn required_exports(&self) -> Vec<&'static str> {
        let mut exports = Vec::new();

        if !self.blocks.is_empty() {
            exports.push("render_block");
        }
        if self.hooks.post_saving {
            exports.push("post_saving");
        }
        if self.hooks.settings_saved {
            exports.push("settings_saved");
        }
        if !self.hooks.events.is_empty() {
            exports.push("on_event");
        }

        exports
    }

    fn validate(&self) -> Result<(), String> {
        if !is_slug(&self.slug) {
            return Err("slug must be 2 to 64 lowercase letters, digits or dashes".into());
        }
        if self.name.trim().is_empty() || self.name.len() > 100 {
            return Err("name must be 1 to 100 characters".into());
        }
        if semver::Version::parse(&self.version).is_err() {
            return Err(format!(
                "version \"{}\" is not a semantic version like 1.2.0",
                self.version
            ));
        }
        if self.api != API_VERSION {
            return Err(format!(
                "the plugin targets plugin API {}, but this FreyaCMS supports API {API_VERSION}",
                self.api
            ));
        }
        if self.author.len() > 100 || self.description.len() > 1000 {
            return Err("author or description is too long".into());
        }
        if self.permissions.http.len() > MAX_HOSTS || !self.permissions.http.iter().all(|host| is_host(host)) {
            return Err(format!(
                "permissions.http takes up to {MAX_HOSTS} bare host names, like api.example.com"
            ));
        }
        if self.blocks.len() > MAX_BLOCK_TYPES {
            return Err(format!("a plugin can add at most {MAX_BLOCK_TYPES} block types"));
        }

        let mut names = HashSet::new();
        for block in &self.blocks {
            if !is_identifier(&block.name) || !names.insert(&block.name) {
                return Err(format!(
                    "block type \"{}\" must be a unique snake_case name",
                    block.name
                ));
            }
            if block.label.trim().is_empty() || block.label.len() > 60 || block.hint.len() > 200 {
                return Err(format!(
                    "block type \"{}\" needs a label of up to 60 characters",
                    block.name
                ));
            }
            validate_fields(&block.fields, true)?;
        }

        validate_fields(&self.settings, false)
    }
}

fn validate_fields(fields: &[Field], allow_lists: bool) -> Result<(), String> {
    if fields.len() > MAX_FIELDS {
        return Err(format!("a form can have at most {MAX_FIELDS} fields"));
    }

    let mut names = HashSet::new();
    for field in fields {
        if !is_identifier(&field.name) || !names.insert(&field.name) {
            return Err(format!("field \"{}\" must be a unique snake_case name", field.name));
        }
        if field.label.len() > 100 || field.help.len() > 300 || field.options.len() > 50 {
            return Err(format!(
                "field \"{}\" has a label, help text or options list that is too long",
                field.name
            ));
        }

        match field.kind {
            FieldKind::Select if field.options.is_empty() => {
                return Err(format!("select field \"{}\" needs options", field.name));
            }
            FieldKind::List if !allow_lists => {
                return Err(format!("field \"{}\": lists can't be used here or nested", field.name));
            }
            FieldKind::List if field.fields.is_empty() => {
                return Err(format!("list field \"{}\" needs fields", field.name));
            }
            FieldKind::List => validate_fields(&field.fields, false)?,
            _ if !field.fields.is_empty() => {
                return Err(format!("only list fields have nested fields (\"{}\")", field.name));
            }
            _ => {}
        }
    }

    Ok(())
}

pub fn is_slug(value: &str) -> bool {
    (2..=64).contains(&value.len())
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !value.starts_with('-')
        && !value.ends_with('-')
}

fn is_identifier(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value.starts_with(|c: char| c.is_ascii_lowercase())
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn is_host(value: &str) -> bool {
    let labels: Vec<&str> = value.split('.').collect();

    labels.len() >= 2
        && value.len() <= 253
        && labels.iter().all(|label| {
            (1..=63).contains(&label.len())
                && label
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                && !label.starts_with('-')
                && !label.ends_with('-')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"
        slug = "pricing-table"
        name = "Pricing table"
        version = "1.2.0"
        api = 1

        [permissions]
        http = ["api.example.com"]

        [hooks]
        events = ["post.published"]

        [[blocks]]
        type = "pricing_table"
        label = "Pricing table"
        fields = [
            { name = "heading", kind = "text" },
            { name = "plans", kind = "list", fields = [{ name = "name", kind = "text" }] },
            { name = "highlight", kind = "select", options = ["none", "first"] },
        ]
    "#;

    #[test]
    fn a_complete_manifest_parses() {
        let manifest = Manifest::parse(VALID).expect("valid manifest");

        assert_eq!(manifest.slug, "pricing-table");
        assert!(manifest.subscribes_to(PluginEvent::PostPublished));
        assert_eq!(manifest.required_exports(), ["render_block", "on_event"]);
        assert!(manifest.block("pricing_table").is_some());
    }

    #[test]
    fn mistakes_are_reported_before_any_code_runs() {
        let broken = [
            VALID.replace("pricing-table\"", "Pricing Table\""),
            VALID.replace("1.2.0", "one"),
            VALID.replace("api = 1", "api = 2"),
            VALID.replace("api.example.com", "https://api.example.com/"),
            VALID.replace(r#"options = ["none", "first"]"#, "options = []"),
            VALID.replace(
                r#"{ name = "name", kind = "text" }"#,
                r#"{ name = "name", kind = "list" }"#,
            ),
            VALID.replace("[hooks]", "[hooks]\nrun_shell = true"),
        ];

        for source in broken {
            assert!(Manifest::parse(&source).is_err(), "{source}");
        }
    }

    #[test]
    fn updates_need_approval_only_for_new_permissions() {
        let approved = Permissions {
            http: vec!["a.example.com".into()],
            storage: false,
        };

        assert!(Permissions::default().is_covered_by(&approved));
        assert!(approved.is_covered_by(&approved));
        assert!(
            !Permissions {
                storage: true,
                ..approved.clone()
            }
            .is_covered_by(&approved)
        );
        assert!(
            !Permissions {
                http: vec!["b.example.com".into()],
                storage: false
            }
            .is_covered_by(&approved)
        );
    }
}
