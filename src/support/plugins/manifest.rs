//! `plugin.toml`: everything FreyaCMS knows about a plugin before running any of its code.

use std::collections::HashSet;

use laravel::db;
use serde::{Deserialize, Serialize};

/// The newest plugin API this build of FreyaCMS speaks. Plugins built for an older one keep working;
/// a plugin built for a newer one is refused.
pub const API_VERSION: u32 = 2;

/// The API that added tables, routes, capabilities, mail and the hooks between plugins.
const EXTENDED_API: u32 = 2;

const MAX_BLOCK_TYPES: usize = 20;
const MAX_FIELDS: usize = 30;
const MAX_HOSTS: usize = 10;
const MAX_TABLES: usize = 40;
const MAX_COLUMNS: usize = 60;
const MAX_ROUTES: usize = 200;
const MAX_NAMES: usize = 50;

/// Database table names stop at 64 characters on MySQL and MariaDB.
const MAX_TABLE_NAME: usize = 64;

/// First path segments the CMS keeps for itself, so no plugin can mount its pages there.
const RESERVED_MOUNTS: [&str; 17] = [
    "admin",
    "api",
    "blog",
    "build",
    "category",
    "feed",
    "locale",
    "login",
    "logout",
    "plugins",
    "posts",
    "register",
    "sitemap.xml",
    "storage",
    "tag",
    "up",
    "assets",
];

const CORE_ROLES: [&str; 5] = ["administrator", "editor", "author", "contributor", "subscriber"];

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
    /// The first segment of the plugin's public URLs: `shop` serves its site routes under `/shop`.
    #[serde(default)]
    pub mount: Option<String>,
    #[serde(default)]
    pub tables: Vec<Table>,
    #[serde(default)]
    pub routes: Vec<Route>,
    #[serde(default)]
    pub capabilities: Vec<Capability>,
    #[serde(default)]
    pub roles: Vec<PluginRole>,
    #[serde(default)]
    pub admin_menu: Vec<MenuEntry>,
    /// The events this plugin announces. Other plugins and webhooks see them as `<slug>.<name>`.
    #[serde(default)]
    pub emits: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, db::Json)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    #[serde(default)]
    pub http: Vec<String>,
    #[serde(default)]
    pub storage: bool,
    #[serde(default)]
    pub database: bool,
    #[serde(default)]
    pub mail: bool,
    #[serde(default)]
    pub scripts: bool,
}

impl Permissions {
    /// Whether everything asked for here was already granted, so an update needs no new approval.
    pub fn is_covered_by(&self, approved: &Permissions) -> bool {
        (!self.storage || approved.storage)
            && (!self.database || approved.database)
            && (!self.mail || approved.mail)
            && (!self.scripts || approved.scripts)
            && self.http.iter().all(|host| approved.http.contains(host))
    }

    /// What was both asked for and approved: the only things a running plugin may use.
    pub fn granted(&self, approved: &Permissions) -> Permissions {
        Permissions {
            http: self
                .http
                .iter()
                .filter(|host| approved.http.contains(host))
                .cloned()
                .collect(),
            storage: self.storage && approved.storage,
            database: self.database && approved.database,
            mail: self.mail && approved.mail,
            scripts: self.scripts && approved.scripts,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hooks {
    #[serde(default)]
    pub post_saving: bool,
    #[serde(default)]
    pub settings_saved: bool,
    /// Site events (`post.published`) and other plugins' events (`shop.order.paid`).
    #[serde(default)]
    pub events: Vec<String>,
    /// Filters of other plugins this one answers, as `<slug>.<name>`.
    #[serde(default)]
    pub filters: Vec<String>,
    #[serde(default)]
    pub schedule: Vec<Frequency>,
    #[serde(default)]
    pub sitemap: bool,
    /// Runs the `on_upgrade` export once when the plugin is first turned on, and once for every
    /// higher version after that: the place to seed and to migrate what the plugin stored.
    #[serde(default)]
    pub upgrade: bool,
    /// Runs the `menu_links` export when the menu builder opens, so the plugin's pages can be
    /// added to the site's menus.
    #[serde(default)]
    pub menu_links: bool,
}

/// How often a plugin's `on_schedule` export runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Frequency {
    Hourly,
    Daily,
}

impl Frequency {
    pub fn name(self) -> &'static str {
        match self {
            Self::Hourly => "hourly",
            Self::Daily => "daily",
        }
    }
}

/// The events FreyaCMS itself announces. Each runs subscribed plugins' `on_event` export from a
/// queued job, and is delivered to matching webhooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PluginEvent {
    PostPublished,
    CommentCreated,
    MediaUploaded,
    UserRegistered,
}

impl PluginEvent {
    pub const ALL: [PluginEvent; 4] = [
        Self::PostPublished,
        Self::CommentCreated,
        Self::MediaUploaded,
        Self::UserRegistered,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::PostPublished => "post.published",
            Self::CommentCreated => "comment.created",
            Self::MediaUploaded => "media.uploaded",
            Self::UserRegistered => "user.registered",
        }
    }
}

/// A table the plugin owns. FreyaCMS creates it as `px_<slug>__<name>`, with `id`, `created_at`
/// and `updated_at` columns of its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub name: String,
    pub columns: Vec<Column>,
    #[serde(default)]
    pub unique: Vec<Vec<String>>,
    #[serde(default)]
    pub indexes: Vec<Vec<String>>,
}

impl Table {
    pub fn column(&self, name: &str) -> Option<ColumnType> {
        match name {
            "id" | "created_at" | "updated_at" => Some(ColumnType::Integer),
            _ => self
                .columns
                .iter()
                .find(|column| column.name == name)
                .map(|column| column.kind),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Column {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: ColumnType,
    /// Integers, booleans and strings default to `0`, `false` and `""` unless they are nullable.
    #[serde(default)]
    pub nullable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColumnType {
    /// Up to 255 characters, and the only text that can be indexed.
    String,
    Text,
    Integer,
    Boolean,
    Json,
}

/// Where a route is served, which decides its URL prefix and who may reach it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Area {
    /// `/<mount>/...`, inside the site's theme, with the visitor's session.
    Site,
    /// `/admin/x/<slug>/...`, inside the admin, for signed-in users with the route's capability.
    Admin,
    /// `/api/x/<slug>/...`, without a session or CSRF token: JSON clients and incoming webhooks.
    Api,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Verb {
    #[default]
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Verb {
    pub fn name(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub name: String,
    pub area: Area,
    #[serde(default)]
    pub method: Verb,
    /// Relative to the area's prefix: `/`, `/products`, `/products/{id}`.
    pub path: String,
    /// Admin routes: the capability the signed-in user needs.
    #[serde(default)]
    pub capability: Option<String>,
    /// Site routes: whether the visitor must be signed in.
    #[serde(default)]
    pub auth: bool,
}

impl Route {
    /// The route parameters when `path` (relative to the area's prefix) matches this route.
    pub fn matches(&self, path: &str) -> Option<Vec<(String, String)>> {
        let pattern: Vec<&str> = segments(&self.path).collect();
        let actual: Vec<&str> = segments(path).collect();

        if pattern.len() != actual.len() {
            return None;
        }

        let mut parameters = Vec::new();
        for (expected, given) in pattern.iter().zip(&actual) {
            match parameter_name(expected) {
                Some(name) => parameters.push((name.to_owned(), (*given).to_owned())),
                None if expected == given => {}
                None => return None,
            }
        }

        Some(parameters)
    }

    /// Fixed segments win over parameters, as in the application's own router.
    fn specificity(&self) -> usize {
        segments(&self.path)
            .filter(|segment| parameter_name(segment).is_none())
            .count()
    }
}

fn segments(path: &str) -> impl Iterator<Item = &str> {
    path.split('/').filter(|segment| !segment.is_empty())
}

fn parameter_name(segment: &str) -> Option<&str> {
    segment.strip_prefix('{')?.strip_suffix('}')
}

/// Something a user may be allowed to do in the plugin's admin screens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capability {
    pub name: String,
    pub label: String,
    /// The site roles that have it without being given one of the plugin's roles. Administrators always do.
    #[serde(default)]
    pub roles: Vec<String>,
}

/// A role the plugin adds, which an administrator can give to any user alongside their site role.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginRole {
    pub name: String,
    pub label: String,
    pub capabilities: Vec<String>,
}

/// A link in the admin sidebar, shown to users who have the capability.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuEntry {
    pub label: String,
    /// An admin route's path, like `/orders`.
    pub path: String,
    #[serde(default)]
    pub capability: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockType {
    #[serde(rename = "type")]
    pub name: String,
    pub label: String,
    #[serde(default)]
    pub hint: String,
    /// Rendered again for every visitor instead of once when the post is saved, for blocks that show
    /// data which changes on its own, like a price or what is left in stock.
    #[serde(default)]
    pub dynamic: bool,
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
    /// Reference fields: the plugin table whose rows the editor picks from.
    #[serde(default)]
    pub table: String,
    /// Reference fields: the column shown for each row.
    #[serde(default)]
    pub display: String,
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
    /// The id of a row in one of the plugin's own tables.
    Reference,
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

    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|table| table.name == name)
    }

    /// The name of one of the plugin's tables in the site's database.
    pub fn table_name(&self, table: &str) -> String {
        format!("px_{}__{table}", self.slug.replace('-', "_"))
    }

    pub fn subscribes_to(&self, event: &str) -> bool {
        self.hooks.events.iter().any(|subscribed| subscribed == event)
    }

    pub fn answers(&self, filter: &str) -> bool {
        self.hooks.filters.iter().any(|answered| answered == filter)
    }

    /// The route serving `path` (relative to the area's prefix), with its parameters.
    pub fn route(&self, area: Area, method: Verb, path: &str) -> Option<(&Route, Vec<(String, String)>)> {
        self.routes
            .iter()
            .filter(|route| route.area == area && route.method == method)
            .filter_map(|route| Some((route, route.matches(path)?)))
            .max_by_key(|(route, _)| route.specificity())
    }

    /// Whether some route answers `path` with another method, which makes the request a 405, not a 404.
    pub fn knows_path(&self, area: Area, path: &str) -> bool {
        self.routes
            .iter()
            .any(|route| route.area == area && route.matches(path).is_some())
    }

    /// The capabilities a user has from their site role and the plugin roles they were given.
    pub fn capabilities_of(&self, site_role: &str, plugin_roles: &[String]) -> Vec<&str> {
        self.capabilities
            .iter()
            .filter(|capability| {
                site_role == "administrator"
                    || capability.roles.iter().any(|role| role == site_role)
                    || self.roles.iter().any(|role| {
                        plugin_roles.contains(&format!("{}:{}", self.slug, role.name))
                            && role.capabilities.contains(&capability.name)
                    })
            })
            .map(|capability| capability.name.as_str())
            .collect()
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
        if !self.routes.is_empty() {
            exports.push("handle_request");
        }
        if !self.hooks.filters.is_empty() {
            exports.push("on_filter");
        }
        if !self.hooks.schedule.is_empty() {
            exports.push("on_schedule");
        }
        if self.hooks.sitemap {
            exports.push("sitemap");
        }
        if self.hooks.upgrade {
            exports.push("on_upgrade");
        }
        if self.hooks.menu_links {
            exports.push("menu_links");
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
        if self.api == 0 || self.api > API_VERSION {
            return Err(format!(
                "the plugin targets plugin API {}, but this FreyaCMS supports API 1 to {API_VERSION}",
                self.api
            ));
        }
        if self.api < EXTENDED_API && self.uses_extended_api() {
            return Err(format!(
                "tables, routes, capabilities, mail, scripts, filters, schedules, upgrade steps and menu links need api = {EXTENDED_API}"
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

        self.validate_tables()?;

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
            self.validate_fields(&block.fields, true)?;
        }

        self.validate_fields(&self.settings, false)?;
        self.validate_access()?;
        self.validate_routes()?;
        self.validate_hooks()
    }

    fn uses_extended_api(&self) -> bool {
        self.permissions.database
            || self.permissions.mail
            || self.permissions.scripts
            || self.mount.is_some()
            || !self.tables.is_empty()
            || !self.routes.is_empty()
            || !self.capabilities.is_empty()
            || !self.roles.is_empty()
            || !self.admin_menu.is_empty()
            || !self.emits.is_empty()
            || !self.hooks.filters.is_empty()
            || !self.hooks.schedule.is_empty()
            || self.hooks.sitemap
            || self.hooks.upgrade
            || self.hooks.menu_links
            || self.blocks.iter().any(|block| block.dynamic)
    }

    fn validate_tables(&self) -> Result<(), String> {
        if self.tables.is_empty() {
            return Ok(());
        }
        if !self.permissions.database {
            return Err("tables need permissions.database = true".into());
        }
        if self.slug.contains("--") {
            return Err("a plugin with tables can't have \"--\" in its slug".into());
        }
        if self.tables.len() > MAX_TABLES {
            return Err(format!("a plugin can have at most {MAX_TABLES} tables"));
        }

        let mut names = HashSet::new();
        for table in &self.tables {
            if !is_identifier(&table.name) || table.name.contains("__") || !names.insert(&table.name) {
                return Err(format!("table \"{}\" must be a unique snake_case name", table.name));
            }
            if self.table_name(&table.name).len() > MAX_TABLE_NAME {
                return Err(format!("table \"{}\" has too long a name", table.name));
            }
            if table.columns.is_empty() || table.columns.len() > MAX_COLUMNS {
                return Err(format!("table \"{}\" needs 1 to {MAX_COLUMNS} columns", table.name));
            }

            let mut columns = HashSet::new();
            for column in &table.columns {
                let reserved = matches!(column.name.as_str(), "id" | "created_at" | "updated_at");
                if !is_identifier(&column.name) || reserved || !columns.insert(&column.name) {
                    return Err(format!(
                        "column \"{}.{}\" must be a unique snake_case name other than id, created_at and updated_at",
                        table.name, column.name
                    ));
                }
            }

            for index in table.unique.iter().chain(&table.indexes) {
                let indexable = |name: &String| {
                    matches!(
                        table.column(name),
                        Some(ColumnType::String | ColumnType::Integer | ColumnType::Boolean)
                    )
                };
                if index.is_empty() || index.len() > 4 || !index.iter().all(indexable) {
                    return Err(format!(
                        "table \"{}\": an index covers 1 to 4 string, integer or boolean columns",
                        table.name
                    ));
                }
            }
        }

        Ok(())
    }

    fn validate_fields(&self, fields: &[Field], allow_lists: bool) -> Result<(), String> {
        validate_fields(fields, allow_lists)?;

        for field in fields
            .iter()
            .flat_map(|field| std::iter::once(field).chain(&field.fields))
        {
            if field.kind != FieldKind::Reference {
                continue;
            }

            let column = self.table(&field.table).and_then(|table| table.column(&field.display));
            if column != Some(ColumnType::String) {
                return Err(format!(
                    "reference field \"{}\" needs a table of this plugin and a string column to display",
                    field.name
                ));
            }
        }

        Ok(())
    }

    fn validate_access(&self) -> Result<(), String> {
        if self.capabilities.len() > MAX_NAMES || self.roles.len() > MAX_NAMES || self.admin_menu.len() > MAX_NAMES {
            return Err(format!(
                "a plugin can declare at most {MAX_NAMES} capabilities, roles and menu entries each"
            ));
        }

        let mut names = HashSet::new();
        for capability in &self.capabilities {
            if !is_identifier(&capability.name) || !names.insert(&capability.name) || !is_label(&capability.label) {
                return Err(format!(
                    "capability \"{}\" needs a unique snake_case name and a label",
                    capability.name
                ));
            }
            if !capability.roles.iter().all(|role| CORE_ROLES.contains(&role.as_str())) {
                return Err(format!(
                    "capability \"{}\" can only be given to the site roles {}",
                    capability.name,
                    CORE_ROLES.join(", ")
                ));
            }
        }

        let mut roles = HashSet::new();
        for role in &self.roles {
            if !is_identifier(&role.name) || !roles.insert(&role.name) || !is_label(&role.label) {
                return Err(format!(
                    "role \"{}\" needs a unique snake_case name and a label",
                    role.name
                ));
            }
            if role.capabilities.is_empty() || !role.capabilities.iter().all(|name| names.contains(name)) {
                return Err(format!(
                    "role \"{}\" must list capabilities this plugin declares",
                    role.name
                ));
            }
        }

        for entry in &self.admin_menu {
            let known = entry.capability.as_ref().is_none_or(|name| names.contains(name));
            if !is_label(&entry.label) || !is_route_path(&entry.path) || !known {
                return Err(format!(
                    "menu entry \"{}\" needs a label, a path like /orders and a declared capability",
                    entry.label
                ));
            }
        }

        Ok(())
    }

    fn validate_routes(&self) -> Result<(), String> {
        if let Some(mount) = &self.mount
            && (!is_slug(mount) || RESERVED_MOUNTS.contains(&mount.as_str()))
        {
            return Err(format!("mount \"{mount}\" must be a slug FreyaCMS doesn't use itself"));
        }
        if self.routes.len() > MAX_ROUTES {
            return Err(format!("a plugin can declare at most {MAX_ROUTES} routes"));
        }

        let mut names = HashSet::new();
        for route in &self.routes {
            if !is_route_name(&route.name) || !names.insert(&route.name) {
                return Err(format!("route \"{}\" needs a unique name like orders.show", route.name));
            }
            if !is_route_path(&route.path) {
                return Err(format!(
                    "route \"{}\": the path must look like /orders/{{id}}",
                    route.name
                ));
            }
            if route.area == Area::Site && self.mount.is_none() {
                return Err("site routes need a mount, like mount = \"shop\"".into());
            }
            // The site's own pages live at /<slug>, so the router has no POST there to hand over...
            if route.area == Area::Site && route.method == Verb::Post && route.path == "/" {
                return Err(format!(
                    "route \"{}\": a site route can't take POST at \"/\", use a path like /cart",
                    route.name
                ));
            }
            if route.area == Area::Site && !matches!(route.method, Verb::Get | Verb::Post) {
                return Err(format!("route \"{}\": site routes answer GET or POST", route.name));
            }

            let declared = |name: &String| self.capabilities.iter().any(|capability| &capability.name == name);
            match (&route.capability, route.area) {
                (Some(name), Area::Admin) if declared(name) => {}
                (None, Area::Site | Area::Api) => {}
                (_, Area::Admin) => {
                    return Err(format!(
                        "admin route \"{}\" must name a capability this plugin declares",
                        route.name
                    ));
                }
                _ => {
                    return Err(format!("route \"{}\": only admin routes take a capability", route.name));
                }
            }
        }

        Ok(())
    }

    fn validate_hooks(&self) -> Result<(), String> {
        let hooks = &self.hooks;
        if hooks.events.len() > MAX_NAMES || hooks.filters.len() > MAX_NAMES || self.emits.len() > MAX_NAMES {
            return Err(format!(
                "a plugin can list at most {MAX_NAMES} events, filters and emitted events each"
            ));
        }

        let core: Vec<&str> = PluginEvent::ALL.iter().map(|event| event.name()).collect();
        let core_namespaces = ["post", "comment", "media", "user"];

        for event in &hooks.events {
            let namespace = event.split('.').next().unwrap_or_default();
            let known = core.contains(&event.as_str());
            let foreign = is_qualified_name(event) && !core_namespaces.contains(&namespace) && namespace != self.slug;

            if !known && !foreign {
                return Err(format!(
                    "hooks.events: \"{event}\" is not a site event or another plugin's event"
                ));
            }
        }

        for filter in &hooks.filters {
            if !is_qualified_name(filter) || filter.starts_with(&format!("{}.", self.slug)) {
                return Err(format!(
                    "hooks.filters: \"{filter}\" must name another plugin's filter, like shop.payment_methods"
                ));
            }
        }

        if !self.emits.iter().all(|event| is_route_name(event)) {
            return Err("emits takes event names like order.paid".into());
        }
        if hooks.sitemap && self.mount.is_none() {
            return Err("hooks.sitemap needs a mount".into());
        }
        if hooks.menu_links && self.mount.is_none() {
            return Err("hooks.menu_links needs a mount".into());
        }

        Ok(())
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

fn is_label(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 100
}

/// Dotted lowercase names: `orders.show`, `order.paid`.
fn is_route_name(value: &str) -> bool {
    (1..=64).contains(&value.len()) && value.split('.').all(is_identifier)
}

/// `<slug>.<name>`: something in another plugin's namespace.
fn is_qualified_name(value: &str) -> bool {
    value
        .split_once('.')
        .is_some_and(|(slug, name)| is_slug(slug) && is_route_name(name))
}

fn is_route_path(value: &str) -> bool {
    let literal = |segment: &str| {
        segment
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.'))
    };

    value == "/"
        || (value.starts_with('/')
            && value.len() <= 200
            && value[1..].split('/').all(|segment| {
                !segment.is_empty()
                    && match parameter_name(segment) {
                        Some(name) => is_identifier(name),
                        None => literal(segment),
                    }
            }))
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
        assert!(manifest.subscribes_to(PluginEvent::PostPublished.name()));
        assert_eq!(manifest.required_exports(), ["render_block", "on_event"]);
        assert!(manifest.block("pricing_table").is_some());
    }

    #[test]
    fn mistakes_are_reported_before_any_code_runs() {
        let broken = [
            VALID.replace("pricing-table\"", "Pricing Table\""),
            VALID.replace("1.2.0", "one"),
            VALID.replace("api = 1", "api = 3"),
            VALID.replace("api = 1", "api = 1\nmount = \"shop\""),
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
            ..Permissions::default()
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
                ..Permissions::default()
            }
            .is_covered_by(&approved)
        );
        assert!(
            !Permissions {
                database: true,
                ..Permissions::default()
            }
            .is_covered_by(&approved)
        );
    }

    const EXTENDED: &str = r#"
        slug = "shop"
        name = "Shop"
        version = "1.0.0"
        api = 2
        mount = "shop"
        emits = ["order.paid"]

        [permissions]
        database = true

        [hooks]
        events = ["post.published", "gateway.payment.settled"]
        filters = ["gateway.methods"]
        schedule = ["hourly"]
        sitemap = true
        upgrade = true
        menu_links = true

        [[tables]]
        name = "products"
        columns = [
            { name = "name", type = "string" },
            { name = "price", type = "integer" },
            { name = "sale_price", type = "integer", nullable = true },
            { name = "details", type = "json" },
        ]
        unique = [["name"]]

        [[capabilities]]
        name = "manage_catalog"
        label = "Manage the catalog"
        roles = ["editor"]

        [[roles]]
        name = "catalog_editor"
        label = "Catalog editor"
        capabilities = ["manage_catalog"]

        [[admin_menu]]
        label = "Products"
        path = "/products"
        capability = "manage_catalog"

        [[routes]]
        name = "catalog"
        area = "site"
        path = "/"

        [[routes]]
        name = "product"
        area = "site"
        path = "/product/{slug}"

        [[routes]]
        name = "product.new"
        area = "site"
        path = "/product/new"

        [[routes]]
        name = "products.update"
        area = "admin"
        method = "PUT"
        path = "/products/{id}"
        capability = "manage_catalog"

        [[blocks]]
        type = "product"
        label = "Product"
        dynamic = true
        fields = [{ name = "product", kind = "reference", table = "products", display = "name" }]
    "#;

    #[test]
    fn an_extended_manifest_declares_tables_routes_and_access() {
        let manifest = Manifest::parse(EXTENDED).expect("valid manifest");

        assert_eq!(manifest.table_name("products"), "px_shop__products");
        assert_eq!(
            manifest.required_exports(),
            [
                "render_block",
                "on_event",
                "handle_request",
                "on_filter",
                "on_schedule",
                "sitemap",
                "on_upgrade",
                "menu_links"
            ]
        );

        let (route, parameters) = manifest
            .route(Area::Site, Verb::Get, "/product/blue-shirt")
            .expect("route");
        assert_eq!(route.name, "product");
        assert_eq!(parameters, [("slug".to_owned(), "blue-shirt".to_owned())]);

        let (fixed, _) = manifest.route(Area::Site, Verb::Get, "/product/new").expect("route");
        assert_eq!(fixed.name, "product.new");

        assert!(manifest.route(Area::Site, Verb::Post, "/product/x").is_none());
        assert!(manifest.knows_path(Area::Site, "/product/x"));
        assert!(manifest.route(Area::Admin, Verb::Put, "/products/7").is_some());
    }

    #[test]
    fn capabilities_come_from_site_roles_and_plugin_roles() {
        let manifest = Manifest::parse(EXTENDED).expect("valid manifest");
        let granted = vec!["shop:catalog_editor".to_owned()];

        assert_eq!(manifest.capabilities_of("administrator", &[]), ["manage_catalog"]);
        assert_eq!(manifest.capabilities_of("editor", &[]), ["manage_catalog"]);
        assert!(manifest.capabilities_of("subscriber", &[]).is_empty());
        assert_eq!(manifest.capabilities_of("subscriber", &granted), ["manage_catalog"]);
        assert!(
            manifest
                .capabilities_of("subscriber", &["other:catalog_editor".to_owned()])
                .is_empty()
        );
    }

    #[test]
    fn extended_manifests_are_checked_as_strictly() {
        let broken = [
            EXTENDED.replace("api = 2", "api = 1"),
            EXTENDED.replace("mount = \"shop\"", "mount = \"admin\""),
            EXTENDED.replace("database = true", "database = false"),
            EXTENDED.replace("name = \"price\"", "name = \"id\""),
            EXTENDED.replace("unique = [[\"name\"]]", "unique = [[\"details\"]]"),
            EXTENDED.replace("roles = [\"editor\"]", "roles = [\"owner\"]"),
            EXTENDED.replace("capabilities = [\"manage_catalog\"]", "capabilities = [\"fly\"]"),
            EXTENDED.replace("path = \"/product/{slug}\"", "path = \"product/../x\""),
            EXTENDED.replace(
                "{id}\"\n        capability = \"manage_catalog\"",
                "{id}\"\n        capability = \"fly\"",
            ),
            EXTENDED.replace("path = \"/\"", "path = \"/\"\n        method = \"POST\""),
            EXTENDED.replace(
                "path = \"/product/new\"",
                "path = \"/product/new\"\n        method = \"DELETE\"",
            ),
            EXTENDED.replace("\"gateway.methods\"", "\"shop.own_filter\""),
            EXTENDED.replace("\"gateway.payment.settled\"", "\"post.deleted\""),
            EXTENDED.replace("table = \"products\"", "table = \"orders\""),
        ];

        for source in broken {
            assert!(Manifest::parse(&source).is_err(), "{source}");
        }
    }
}
