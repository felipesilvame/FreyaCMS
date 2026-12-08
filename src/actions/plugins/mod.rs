//! Running installed plugins at the points FreyaCMS lets them in: rendering their blocks, checking
//! posts before they are saved, reacting to site events, and validating their settings.

pub mod fields;
pub mod install;

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use laravel::model::{row, update};
use laravel::storage;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::actions::blocks::{self, Block};
use crate::jobs::{RerenderPluginBlocks, RunPluginEvent};
use crate::models::{Plugin, PluginDatum};
use crate::support::plugins::{PluginEvent, RuntimeError, Sandbox, Storage, runtime};
use crate::support::trans;

pub use install::DISK;

const RENDER_LIMIT: Duration = Duration::from_millis(250);
const HOOK_LIMIT: Duration = Duration::from_secs(1);
pub const EVENT_LIMIT: Duration = Duration::from_secs(5);

pub async fn enabled() -> laravel::Result<Vec<Plugin>> {
    Plugin::query()
        .filter(Plugin::enabled.eq(true))
        .order_by(Plugin::id)
        .get()
        .await
}

/// Turn the plugin on. Doing so approves the permissions its manifest asks for.
pub async fn turn_on(plugin: &mut Plugin) -> laravel::Result<()> {
    let approved_permissions = plugin.manifest.permissions.clone();
    update!(plugin {
        enabled: true,
        approved_permissions
    })
    .await?;

    RerenderPluginBlocks { plugin_id: plugin.id }.dispatch().await?;

    Ok(())
}

/// Every block type the enabled plugins add, as the editor's add-block menu and forms need them.
pub async fn block_types() -> laravel::Result<Vec<Value>> {
    let mut types = Vec::new();

    for plugin in enabled().await? {
        for block in &plugin.manifest.blocks {
            types.push(json!({
                "plugin": plugin.slug,
                "plugin_name": plugin.name,
                "version": plugin.version,
                "type": block.name,
                "label": block.label,
                "hint": block.hint,
                "fields": block.fields,
                "defaults": fields::defaults(&block.fields),
            }));
        }
    }

    Ok(types)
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
        "settings": plugin.settings,
        "plugin": { "slug": plugin.slug, "version": plugin.version },
    });

    let output = match call(plugin, "render_block", &input, RENDER_LIMIT).await? {
        Ok(output) => output,
        Err(error) => return Ok(Err(error)),
    };

    let Some(html) = output.get("html").and_then(Value::as_str) else {
        return Ok(Err(RuntimeError::Output(
            "render_block must return {\"html\": \"...\"}".into(),
        )));
    };

    Ok(Ok(Rendered {
        html: blocks::clean_plugin_html(html, &plugin.slug),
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

/// Queue the event for every enabled plugin that subscribes to it. A failure here never breaks the
/// request that caused the event.
pub async fn announce(event: PluginEvent, payload: Value) {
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
            event: event.name().to_owned(),
            payload: payload.clone(),
        };

        if let Err(error) = job.dispatch().await {
            tracing::warn!(plugin = %plugin.slug, event = event.name(), %error, "plugin event failed");
        }
    }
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

/// Run one export inside the plugin's sandbox: only the hosts and storage that were both requested
/// and approved, and storage changes saved once the call succeeds.
pub async fn call(
    plugin: &Plugin,
    export: &'static str,
    input: &Value,
    limit: Duration,
) -> laravel::Result<Result<Value, RuntimeError>> {
    let module = storage::disk(DISK)?.get(&plugin.module_path()).await?.to_vec();

    let approved = &plugin.approved_permissions;
    let requested = &plugin.manifest.permissions;
    let hosts = requested
        .http
        .iter()
        .filter(|host| approved.http.contains(host))
        .cloned()
        .collect();
    let storage = if requested.storage && approved.storage {
        Some(load_storage(plugin).await?)
    } else {
        None
    };

    let sandbox = Sandbox { hosts, limit, storage };

    match runtime::call(module, sandbox, export, input).await {
        Ok((output, storage)) => {
            if let Some(storage) = storage {
                save_storage(plugin, storage).await?;
            }
            Ok(Ok(output))
        }
        Err(error) => Ok(Err(error)),
    }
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
