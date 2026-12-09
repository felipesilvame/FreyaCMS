//! Running installed plugins at the points FreyaCMS lets them in: rendering their blocks, checking
//! posts before they are saved, reacting to site events, and validating their settings.

pub mod database;
pub mod fields;
pub mod host;
pub mod install;
pub mod requests;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use laravel::db;
use laravel::model::{row, update};
use laravel::storage;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::actions::blocks::{self, Block};
use crate::actions::webhooks;
use crate::jobs::{RerenderPluginBlocks, RunPluginEvent, RunPluginSchedule};
use crate::models::{Plugin, PluginDatum, User};
use crate::support::plugins::{FieldKind, Frequency, PluginEvent, RuntimeError, Sandbox, Storage, runtime};
use crate::support::trans;

use host::PluginHost;

pub use install::DISK;

const RENDER_LIMIT: Duration = Duration::from_millis(250);
const DYNAMIC_RENDER_LIMIT: Duration = Duration::from_millis(500);
const HOOK_LIMIT: Duration = Duration::from_secs(1);
pub const EVENT_LIMIT: Duration = Duration::from_secs(5);
pub const REQUEST_LIMIT: Duration = Duration::from_secs(10);
pub const SCHEDULE_LIMIT: Duration = Duration::from_secs(20);
const UPGRADE_LIMIT: Duration = Duration::from_secs(60);

pub async fn enabled() -> laravel::Result<Vec<Plugin>> {
    Plugin::query()
        .filter(Plugin::enabled.eq(true))
        .order_by(Plugin::id)
        .get()
        .await
}

/// Turn the plugin on. Doing so approves the permissions its manifest asks for, and creates or
/// extends the tables it declares.
pub async fn turn_on(plugin: &mut Plugin) -> laravel::Result<()> {
    if let Some(mount) = &plugin.manifest.mount
        && let Some(other) = enabled()
            .await?
            .into_iter()
            .find(|other| other.id != plugin.id && other.manifest.mount.as_ref() == Some(mount))
    {
        let message = trans(":other already serves /:mount. Turn it off first.");
        return Err(rejected(
            "plugin",
            message.replace(":other", &other.name).replace(":mount", mount),
        ));
    }

    if plugin.manifest.permissions.database {
        database::sync_schema(&plugin.manifest).await?;
    }

    // The upgrade step needs what was just approved, and a plugin whose step fails stays off...
    let approved_permissions = plugin.manifest.permissions.clone();
    update!(plugin { approved_permissions }).await?;

    if let Err(reason) = prepare_data(plugin).await? {
        let message = trans(":name could not prepare its data, so it stays turned off: :reason");
        return Err(rejected(
            "plugin",
            message.replace(":name", &plugin.name).replace(":reason", &reason),
        ));
    }

    update!(plugin { enabled: true }).await?;

    RerenderPluginBlocks { plugin_id: plugin.id }.dispatch().await?;

    Ok(())
}

/// Bring what the plugin stored up to the version installed. Its `on_upgrade` export runs once, in
/// one transaction, with the version its data was last prepared for (`null` the first time).
/// Going back to an earlier version runs nothing: the data stays as the newer version left it.
///
/// Returns the reason when the step fails. Nothing it wrote is kept, and it runs again next time.
pub(super) async fn prepare_data(plugin: &mut Plugin) -> laravel::Result<Result<(), String>> {
    let prepared_for = plugin
        .data_version
        .as_deref()
        .and_then(|version| semver::Version::parse(version).ok());

    if prepared_for.is_some_and(|prepared| prepared >= plugin.manifest.semver()) {
        return Ok(Ok(()));
    }

    if plugin.manifest.hooks.upgrade {
        let input = json!({
            "from": plugin.data_version,
            "to": plugin.version,
            "settings": plugin.settings,
            "plugin": context(plugin),
        });

        let failure = match call(plugin, "on_upgrade", &input, UPGRADE_LIMIT).await? {
            Ok(output) => output["error"].as_str().map(|error| truncate(error, 300)),
            Err(error) => Some(truncate(&error.to_string(), 300)),
        };

        if let Some(reason) = failure {
            tracing::warn!(plugin = %plugin.slug, version = %plugin.version, %reason, "a plugin's upgrade step failed");
            return Ok(Err(reason));
        }
    }

    let data_version = plugin.version.clone();
    update!(plugin {
        data_version: Some(data_version)
    })
    .await?;

    Ok(Ok(()))
}

/// Every block type the enabled plugins add, as the editor's add-block menu and forms need them.
/// Reference fields come with the rows the editor can pick from.
pub async fn block_types() -> laravel::Result<Vec<Value>> {
    let mut types = Vec::new();

    for plugin in enabled().await? {
        let has_database = plugin.granted().database;

        for block in &plugin.manifest.blocks {
            let mut form = serde_json::to_value(&block.fields)?;

            for (index, field) in block.fields.iter().enumerate() {
                if field.kind == FieldKind::Reference && has_database {
                    form[index]["choices"] =
                        json!(database::choices(&plugin.manifest, &field.table, &field.display).await?);
                }
            }

            types.push(json!({
                "plugin": plugin.slug,
                "plugin_name": plugin.name,
                "version": plugin.version,
                "type": block.name,
                "label": block.label,
                "hint": block.hint,
                "dynamic": block.dynamic,
                "fields": form,
                "defaults": fields::defaults(&block.fields),
            }));
        }
    }

    Ok(types)
}

/// What every hook is told about its plugin and the moment it runs in. A sandboxed module has no
/// clock of its own.
pub fn context(plugin: &Plugin) -> Value {
    json!({
        "slug": plugin.slug,
        "version": plugin.version,
        "site": plugin.site_prefix(),
        "admin": plugin.admin_prefix(),
        "api": plugin.api_prefix(),
        "url": laravel::url::to("/").trim_end_matches('/'),
        "now": laravel::now().timestamp().as_second(),
    })
}

/// The capabilities `user` has in the plugin's admin screens.
pub fn capabilities(plugin: &Plugin, user: &User) -> Vec<String> {
    let role = serde_json::to_value(user.role).unwrap_or_default();

    plugin
        .manifest
        .capabilities_of(role.as_str().unwrap_or_default(), &user.held_plugin_roles())
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// The roles enabled plugins add, for the screen that assigns them to users.
pub async fn roles() -> laravel::Result<Vec<Value>> {
    Ok(enabled()
        .await?
        .iter()
        .flat_map(|plugin| {
            plugin.manifest.roles.iter().map(|role| {
                json!({
                    "value": format!("{}:{}", plugin.slug, role.name),
                    "label": role.label,
                    "plugin": plugin.name,
                })
            })
        })
        .collect())
}

/// The sidebar links these plugins add for this user, grouped by plugin.
pub fn admin_menu(plugins: &[Plugin], user: Option<&User>) -> Vec<Value> {
    let Some(user) = user else {
        return Vec::new();
    };

    let mut menus = Vec::new();
    for plugin in plugins {
        let granted = capabilities(plugin, user);
        let items: Vec<Value> = plugin
            .manifest
            .admin_menu
            .iter()
            .filter(|entry| entry.capability.as_ref().is_none_or(|name| granted.contains(name)))
            .map(|entry| {
                json!({
                    "label": entry.label,
                    "href": format!("{}{}", plugin.admin_prefix(), entry.path.trim_end_matches('/')),
                    "icon": entry.icon,
                })
            })
            .collect();

        if !items.is_empty() {
            menus.push(json!({ "plugin": plugin.slug, "name": plugin.name, "items": items }));
        }
    }

    menus
}

/// The scripts approved plugins load on public pages. Signed-in staff never get them, so a plugin's
/// script can't act with an editor's or administrator's rights.
pub fn scripts(plugins: &[Plugin], user: Option<&User>) -> Vec<String> {
    if user.is_some_and(User::is_writer) {
        return Vec::new();
    }

    plugins
        .iter()
        .filter(|plugin| plugin.granted().scripts)
        .map(|plugin| format!("/plugins/{}/script.js?v={}", plugin.slug, plugin.version))
        .collect()
}

/// Render every plugin block, top level and inside columns, with its plugin's current version.
/// A block whose plugin is gone or fails keeps the HTML it was last saved with.
pub async fn render_blocks(blocks: &mut [Block]) -> laravel::Result<()> {
    if !blocks.iter().any(contains_plugin_block) {
        return Ok(());
    }

    let plugins: HashMap<String, Plugin> = enabled()
        .await?
        .into_iter()
        .map(|plugin| (plugin.slug.clone(), plugin))
        .collect();

    for block in blocks.iter_mut() {
        if let Block::Columns { columns, .. } = block {
            for child in columns.iter_mut().flat_map(|column| column.blocks.iter_mut()) {
                render_in_place(child, &plugins).await?;
            }
        } else {
            render_in_place(block, &plugins).await?;
        }
    }

    Ok(())
}

/// Render the blocks whose plugins asked to be rendered for every visitor, in content that is
/// about to be shown. Nothing is stored, and a block that fails shows what it was saved with.
/// `live` is false for an editor's preview, where a block may show an example instead of nothing.
pub async fn render_dynamic(content: &mut Value, live: bool) -> laravel::Result<()> {
    let Ok(mut blocks) = serde_json::from_value::<Vec<Block>>(content.clone()) else {
        return Ok(());
    };
    if !blocks.iter().any(contains_plugin_block) {
        return Ok(());
    }

    render_dynamic_blocks(&mut blocks, live, &HashSet::new()).await?;
    *content = serde_json::to_value(blocks)?;

    Ok(())
}

/// The same for blocks already parsed. The ones whose ids are in `drawn` are left alone: their
/// plugin rendered them itself, for the page it is serving.
pub async fn render_dynamic_blocks(blocks: &mut [Block], live: bool, drawn: &HashSet<String>) -> laravel::Result<()> {
    if !blocks.iter().any(contains_plugin_block) {
        return Ok(());
    }

    let plugins: HashMap<String, Plugin> = enabled()
        .await?
        .into_iter()
        .filter(|plugin| plugin.manifest.blocks.iter().any(|block| block.dynamic))
        .map(|plugin| (plugin.slug.clone(), plugin))
        .collect();
    if plugins.is_empty() {
        return Ok(());
    }

    for block in blocks::leaves_mut(blocks) {
        render_if_dynamic(block, &plugins, live, drawn).await?;
    }

    Ok(())
}

async fn render_if_dynamic(
    block: &mut Block,
    plugins: &HashMap<String, Plugin>,
    live: bool,
    drawn: &HashSet<String>,
) -> laravel::Result<()> {
    let Block::Plugin {
        id,
        plugin: slug,
        block: name,
        data,
        html,
        ..
    } = block
    else {
        return Ok(());
    };

    let Some(plugin) = plugins.get(slug.as_str()) else {
        return Ok(());
    };
    if drawn.contains(id.as_str()) || !plugin.manifest.block(name).is_some_and(|block| block.dynamic) {
        return Ok(());
    }

    match render_with(plugin, name, data, DYNAMIC_RENDER_LIMIT, live).await? {
        Ok(rendered) => *html = rendered.html,
        Err(error) => tracing::warn!(plugin = %plugin.slug, block = %name, %error, "plugin block failed to render"),
    }

    Ok(())
}

fn contains_plugin_block(block: &Block) -> bool {
    match block {
        Block::Plugin { .. } => true,
        Block::Columns { columns, .. } => columns
            .iter()
            .flat_map(|column| &column.blocks)
            .any(contains_plugin_block),
        _ => false,
    }
}

async fn render_in_place(block: &mut Block, plugins: &HashMap<String, Plugin>) -> laravel::Result<()> {
    let Block::Plugin {
        plugin: slug,
        block: name,
        version,
        data,
        html,
        ..
    } = block
    else {
        return Ok(());
    };

    let Some(plugin) = plugins.get(slug.as_str()) else {
        return Ok(());
    };

    match render(plugin, name, data).await? {
        Ok(rendered) => {
            *data = rendered.data;
            *html = rendered.html;
            *version = plugin.version.clone();
        }
        Err(error) => tracing::warn!(plugin = %plugin.slug, block = %name, %error, "plugin block failed to render"),
    }

    Ok(())
}

pub struct Rendered {
    pub html: String,
    pub data: Value,
}

/// Run a plugin's `render_block` for one block, returning sanitized HTML and the cleaned field data.
pub async fn render(plugin: &Plugin, name: &str, data: &Value) -> laravel::Result<Result<Rendered, RuntimeError>> {
    render_with(plugin, name, data, RENDER_LIMIT, false).await
}

/// `live` tells the plugin its markup goes straight to a visitor. Otherwise it is stored with the
/// post or shown in the editor, where a block that depends on the page may draw an example.
async fn render_with(
    plugin: &Plugin,
    name: &str,
    data: &Value,
    limit: Duration,
    live: bool,
) -> laravel::Result<Result<Rendered, RuntimeError>> {
    let Some(block_type) = plugin.manifest.block(name) else {
        return Ok(Err(RuntimeError::Failed(format!(
            "{} has no block type {name}",
            plugin.name
        ))));
    };

    let data = fields::clean(&block_type.fields, data);
    let input = json!({
        "block": name,
        "data": data,
        "live": live,
        "settings": plugin.settings,
        "plugin": context(plugin),
    });

    let output = match call(plugin, "render_block", &input, limit).await? {
        Ok(output) => output,
        Err(error) => return Ok(Err(error)),
    };

    let Some(html) = output.get("html").and_then(Value::as_str) else {
        return Ok(Err(RuntimeError::Output(
            "render_block must return {\"html\": \"...\"}".into(),
        )));
    };

    Ok(Ok(Rendered {
        html: blocks::clean_interactive_html(html, &plugin.slug, plugin.site_prefix().as_deref()),
        data,
    }))
}

/// What a post looks like to `post_saving` hooks.
pub struct Saving<'a> {
    pub kind: &'a str,
    pub title: &'a str,
    pub status: &'a str,
}

/// Give every enabled plugin with a `post_saving` hook the chance to reject or adjust the blocks.
pub async fn check_post(post: &Saving<'_>, mut content: Vec<Block>) -> laravel::Result<Vec<Block>> {
    for plugin in enabled().await? {
        if !plugin.manifest.hooks.post_saving {
            continue;
        }

        let input = json!({
            "post": { "kind": post.kind, "title": post.title, "status": post.status },
            "blocks": content,
            "settings": plugin.settings,
        });

        let output = match call(&plugin, "post_saving", &input, HOOK_LIMIT).await? {
            Ok(output) => output,
            Err(error) => {
                tracing::warn!(plugin = %plugin.slug, %error, "post_saving hook failed");
                let message = trans(":plugin could not check this content. Turn the plugin off or try again.");
                return Err(rejected("blocks", message.replace(":plugin", &plugin.name)));
            }
        };

        if let Some(error) = output.get("error").and_then(Value::as_str) {
            return Err(rejected("blocks", format!("{}: {}", plugin.name, truncate(error, 300))));
        }

        if let Some(changed) = output.get("blocks") {
            content = blocks::sanitize(changed.clone())
                .map_err(|error| rejected("blocks", format!("{}: {error}", plugin.name)))?;
        }
    }

    Ok(content)
}

/// Queue one of the site's own events for the plugins and webhooks that subscribed to it.
pub async fn announce(event: PluginEvent, payload: Value) {
    announce_named(event.name(), payload).await;
}

/// Queue an event, the site's or a plugin's (`shop.order.paid`), for every enabled plugin that
/// subscribes to it and every webhook that listens for it. A failure here never breaks the request
/// that caused the event.
pub async fn announce_named(event: &str, payload: Value) {
    webhooks::announce(event, &payload).await;

    let plugins = match enabled().await {
        Ok(plugins) => plugins,
        Err(error) => {
            tracing::warn!(%error, "could not load plugins for an event");
            return;
        }
    };

    for plugin in plugins
        .into_iter()
        .filter(|plugin| plugin.manifest.subscribes_to(event))
    {
        let job = RunPluginEvent {
            plugin_id: plugin.id,
            event: event.to_owned(),
            payload: payload.clone(),
        };

        if let Err(error) = job.dispatch().await {
            tracing::warn!(plugin = %plugin.slug, event, %error, "plugin event failed");
        }
    }
}

/// Queue the `on_schedule` hook of every enabled plugin that asked for this frequency.
pub async fn run_schedule(frequency: Frequency) -> laravel::Result<()> {
    for plugin in enabled().await? {
        if plugin.manifest.hooks.schedule.contains(&frequency) {
            RunPluginSchedule {
                plugin_id: plugin.id,
                task: frequency.name().to_owned(),
            }
            .dispatch()
            .await?;
        }
    }

    Ok(())
}

/// The public URLs plugins add to the sitemap: paths under their own mount, with an optional
/// modification time in Unix seconds.
pub async fn sitemap_entries() -> laravel::Result<Vec<(String, Option<i64>)>> {
    const MAX_ENTRIES: usize = 5_000;

    let mut entries = Vec::new();

    for plugin in enabled().await? {
        let Some(prefix) = plugin.site_prefix().filter(|_| plugin.manifest.hooks.sitemap) else {
            continue;
        };

        let input = json!({ "settings": plugin.settings, "plugin": context(&plugin) });
        let output = match call(&plugin, "sitemap", &input, EVENT_LIMIT).await? {
            Ok(output) => output,
            Err(error) => {
                tracing::warn!(plugin = %plugin.slug, %error, "sitemap hook failed");
                continue;
            }
        };

        for url in output["urls"].as_array().into_iter().flatten().take(MAX_ENTRIES) {
            let path = url["path"].as_str().unwrap_or_default();

            if is_inside(path, &prefix) {
                entries.push((path.to_owned(), url["updated_at"].as_i64()));
            }
        }
    }

    Ok(entries)
}

/// The links plugins offer to the menu builder, in groups such as a shop's pages, categories and
/// tags. Like sitemap entries, only paths inside the plugin's own mount are kept.
pub async fn menu_links() -> laravel::Result<Vec<Value>> {
    const MAX_GROUPS: usize = 10;
    const MAX_LINKS: usize = 200;

    let mut groups = Vec::new();

    for plugin in enabled().await? {
        let Some(prefix) = plugin.site_prefix().filter(|_| plugin.manifest.hooks.menu_links) else {
            continue;
        };

        let input = json!({ "settings": plugin.settings, "plugin": context(&plugin) });
        let output = match call(&plugin, "menu_links", &input, EVENT_LIMIT).await? {
            Ok(output) => output,
            Err(error) => {
                tracing::warn!(plugin = %plugin.slug, %error, "menu_links hook failed");
                continue;
            }
        };

        for group in output["groups"].as_array().into_iter().flatten().take(MAX_GROUPS) {
            let links: Vec<Value> = group["links"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|link| {
                    let url = link["path"].as_str().filter(|path| is_inside(path, &prefix))?;
                    let label = truncate(link["label"].as_str()?.trim(), 100);

                    (!label.is_empty()).then(|| json!({ "label": label, "url": url }))
                })
                .take(MAX_LINKS)
                .collect();

            if links.is_empty() {
                continue;
            }

            let label = match group["label"].as_str().map(str::trim) {
                Some(label) if !label.is_empty() => truncate(label, 100),
                _ => plugin.name.clone(),
            };
            groups.push(json!({ "plugin": plugin.slug, "label": label, "links": links }));
        }
    }

    Ok(groups)
}

/// Whether a site-relative path belongs to the plugin mounted at `prefix`, like `/shop/cart`.
fn is_inside(path: &str, prefix: &str) -> bool {
    (path == prefix || path.starts_with(&format!("{prefix}/"))) && blocks::safe_url(path) == path
}

/// Clean submitted settings against the manifest and let the plugin veto them.
pub async fn check_settings(plugin: &Plugin, submitted: &Value) -> laravel::Result<Value> {
    let settings = fields::clean(&plugin.manifest.settings, submitted);

    if !plugin.manifest.hooks.settings_saved {
        return Ok(settings);
    }

    let input = json!({ "settings": settings });
    let output = call(plugin, "settings_saved", &input, HOOK_LIMIT)
        .await?
        .map_err(|error| rejected("settings", error.to_string()))?;

    if let Some(error) = output.get("error").and_then(Value::as_str) {
        return Err(rejected("settings", truncate(error, 300)));
    }

    Ok(settings)
}

/// Run one export inside the plugin's sandbox: only the hosts, storage, tables and mail that were
/// both requested and approved.
///
/// A plugin with a database runs inside one transaction. Everything it wrote is kept when the call
/// succeeds, and undone when it fails or its output says `"rollback": true`, so a checkout either
/// takes the stock and records the order or does neither.
pub async fn call(
    plugin: &Plugin,
    export: &'static str,
    input: &Value,
    limit: Duration,
) -> laravel::Result<Result<Value, RuntimeError>> {
    call_at(plugin, export, input, limit, 0).await
}

pub(super) async fn call_at(
    plugin: &Plugin,
    export: &'static str,
    input: &Value,
    limit: Duration,
    depth: u8,
) -> laravel::Result<Result<Value, RuntimeError>> {
    let module = storage::disk(DISK)?.get(&plugin.module_path()).await?.to_vec();

    let granted = plugin.granted();
    let storage = if granted.storage {
        Some(load_storage(plugin).await?)
    } else {
        None
    };
    let sandbox = Sandbox {
        hosts: granted.http.clone(),
        limit,
        storage,
    };
    let transactional = granted.database;
    let mut host = PluginHost::new(plugin, granted, depth);

    if !transactional {
        return match runtime::call(module, sandbox, export, input, &mut host).await {
            Ok((output, storage)) => {
                if let Some(storage) = storage.filter(|_| !asks_for_rollback(export, &output)) {
                    save_storage(plugin, storage).await?;
                }
                Ok(Ok(output))
            }
            Err(error) => Ok(Err(error)),
        };
    }

    let mut outcome = None;
    let committed = db::transaction(async |_| {
        let result = runtime::call(module, sandbox, export, input, &mut host).await;

        let kept = match result {
            Ok((output, storage)) if !asks_for_rollback(export, &output) => {
                if let Some(storage) = storage {
                    save_storage(plugin, storage).await?;
                }
                outcome = Some(Ok(output));
                true
            }
            Ok((output, _)) => {
                outcome = Some(Ok(output));
                false
            }
            Err(error) => {
                outcome = Some(Err(error));
                false
            }
        };

        if kept {
            Ok(())
        } else {
            Err(laravel::Error::msg("the plugin's changes were rolled back"))
        }
    })
    .await;

    match (outcome, committed) {
        (Some(Ok(output)), Ok(())) => Ok(Ok(output)),
        (Some(Ok(output)), Err(_)) if asks_for_rollback(export, &output) => Ok(Ok(output)),
        (Some(Err(error)), _) => Ok(Err(error)),
        (_, Err(error)) => Err(error),
        (None, Ok(())) => Err(laravel::Error::msg("the plugin call ended without a result")),
    }
}

/// An upgrade step that reports an error must leave nothing half done.
fn asks_for_rollback(export: &str, output: &Value) -> bool {
    output.get("rollback") == Some(&Value::Bool(true)) || (export == "on_upgrade" && output["error"].is_string())
}

async fn load_storage(plugin: &Plugin) -> laravel::Result<Storage> {
    let values: BTreeMap<String, String> = PluginDatum::query()
        .filter(PluginDatum::plugin_id.eq(plugin.id))
        .limit(runtime::MAX_STORED_KEYS as u64)
        .get()
        .await?
        .into_iter()
        .map(|datum| (datum.key, datum.value))
        .collect();

    Ok(Storage::new(values))
}

async fn save_storage(plugin: &Plugin, storage: Storage) -> laravel::Result<()> {
    if storage.changed.is_empty() {
        return Ok(());
    }

    let now = laravel::now().timestamp();
    let (kept, removed): (Vec<String>, Vec<String>) = storage
        .changed
        .into_iter()
        .partition(|key| storage.values.contains_key(key));

    if !removed.is_empty() {
        PluginDatum::query()
            .filter(PluginDatum::plugin_id.eq(plugin.id) & PluginDatum::key.is_in(removed))
            .delete()
            .await?;
    }

    let rows: Vec<_> = kept
        .into_iter()
        .map(|key| {
            let value = storage.values.get(&key).cloned().unwrap_or_default();
            row!(PluginDatum {
                plugin_id: plugin.id,
                key,
                value,
                created_at: now,
                updated_at: now
            })
        })
        .collect();

    if !rows.is_empty() {
        PluginDatum::upsert(
            rows,
            (PluginDatum::plugin_id, PluginDatum::key),
            (PluginDatum::value, PluginDatum::updated_at),
        )
        .await?;
    }

    Ok(())
}

pub fn rejected(field: &str, message: impl Into<String>) -> laravel::Error {
    let mut invalid = InvalidInput::new();
    invalid.add(field, message.into());
    invalid.into()
}

fn truncate(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}
