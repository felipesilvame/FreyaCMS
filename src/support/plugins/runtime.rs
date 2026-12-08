//! Running plugin code: every call gets a fresh Extism instance with capped memory and time, no
//! file system, network access only to approved hosts, and JSON in and out.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use extism::{CompiledPlugin, CurrentPlugin, PTR, Plugin, PluginBuilder, UserData, Val, Wasm};
use serde_json::Value;

/// 32 MB of linear memory, in 64 KiB WebAssembly pages.
const MEMORY_PAGES: u32 = 512;
const MAX_OUTPUT_BYTES: usize = 1024 * 1024;
const MAX_CACHED_MODULES: usize = 32;

pub const MAX_STORED_KEYS: usize = 1_000;
const MAX_KEY_BYTES: usize = 191;
const MAX_VALUE_BYTES: usize = 64 * 1024;

static COMPILED: LazyLock<Mutex<HashMap<u64, Arc<CompiledPlugin>>>> = LazyLock::new(Default::default);

#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    #[error("plugin.wasm is not a valid WebAssembly module: {0}")]
    Compile(String),
    #[error("plugin.wasm does not export {0}")]
    MissingExport(String),
    #[error("the plugin failed: {0}")]
    Failed(String),
    #[error("the plugin returned output FreyaCMS can't read: {0}")]
    Output(String),
}

/// What a plugin may touch while it runs.
#[derive(Clone, Debug, Default)]
pub struct Sandbox {
    pub hosts: Vec<String>,
    pub limit: Duration,
    pub storage: Option<Storage>,
}

/// The plugin's key/value store, loaded before a call and saved afterwards when it changed.
#[derive(Clone, Debug, Default)]
pub struct Storage {
    pub values: BTreeMap<String, String>,
    pub changed: BTreeSet<String>,
}

impl Storage {
    pub fn new(values: BTreeMap<String, String>) -> Self {
        Self {
            values,
            changed: BTreeSet::new(),
        }
    }

    fn set(&mut self, key: String, value: String) -> Result<(), extism::Error> {
        if key.is_empty() || key.len() > MAX_KEY_BYTES || value.len() > MAX_VALUE_BYTES {
            return Err(extism::Error::msg(format!(
                "storage keys hold up to {MAX_KEY_BYTES} bytes and values up to {MAX_VALUE_BYTES}"
            )));
        }
        if !self.values.contains_key(&key) && self.values.len() >= MAX_STORED_KEYS {
            return Err(extism::Error::msg(format!(
                "a plugin can store at most {MAX_STORED_KEYS} keys"
            )));
        }

        if value.is_empty() {
            self.values.remove(&key);
        } else {
            self.values.insert(key.clone(), value);
        }
        self.changed.insert(key);

        Ok(())
    }
}

type Context = Arc<Mutex<Option<Storage>>>;

/// Call one export with a JSON input, returning its JSON output and the storage as it ended up.
pub async fn call(
    module: Vec<u8>,
    sandbox: Sandbox,
    export: &'static str,
    input: &Value,
) -> Result<(Value, Option<Storage>), RuntimeError> {
    let input = serde_json::to_vec(input).map_err(|error| RuntimeError::Failed(error.to_string()))?;

    run_blocking(move || {
        let compiled = compile(&module, &sandbox.hosts, sandbox.limit)?;
        let mut plugin =
            Plugin::new_from_compiled(&compiled).map_err(|error| RuntimeError::Failed(error.to_string()))?;

        if !plugin.function_exists(export) {
            return Err(RuntimeError::MissingExport(export.to_owned()));
        }

        let context: Context = Arc::new(Mutex::new(sandbox.storage));
        let output: Vec<u8> = plugin
            .call_with_host_context::<&[u8], &[u8], Context>(export, &input, context.clone())
            .map_err(|error| RuntimeError::Failed(first_line(&error.to_string())))?
            .to_vec();

        if output.len() > MAX_OUTPUT_BYTES {
            return Err(RuntimeError::Output("more than 1 MB".into()));
        }

        let value = if output.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&output).map_err(|error| RuntimeError::Output(error.to_string()))?
        };
        let storage = context.lock().map_or(None, |mut storage| storage.take());

        Ok((value, storage))
    })
    .await
}

/// The exports of `names` the module lacks, checked by compiling it without calling anything.
pub async fn missing_exports(module: Vec<u8>, names: Vec<&'static str>) -> Result<Vec<&'static str>, RuntimeError> {
    run_blocking(move || {
        let compiled = compile(&module, &[], Duration::from_secs(5))?;
        let plugin = Plugin::new_from_compiled(&compiled).map_err(|error| RuntimeError::Compile(error.to_string()))?;

        Ok(names.into_iter().filter(|name| !plugin.function_exists(name)).collect())
    })
    .await
}

async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, RuntimeError> + Send + 'static,
) -> Result<T, RuntimeError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| RuntimeError::Failed(error.to_string()))?
}

/// Compiling is the slow part of a call, so compiled modules are kept per module and sandbox.
fn compile(module: &[u8], hosts: &[String], limit: Duration) -> Result<Arc<CompiledPlugin>, RuntimeError> {
    let mut hasher = DefaultHasher::new();
    (module, hosts, limit).hash(&mut hasher);
    let key = hasher.finish();

    if let Some(compiled) = COMPILED.lock().ok().and_then(|cache| cache.get(&key).cloned()) {
        return Ok(compiled);
    }

    let manifest = extism::Manifest::new([Wasm::data(module.to_vec())])
        .with_allowed_hosts(hosts.iter().cloned())
        .with_memory_max(MEMORY_PAGES)
        .with_timeout(limit);
    let builder = PluginBuilder::new(manifest)
        .with_wasi(false)
        .with_function("kv_get", [PTR], [PTR], UserData::new(()), kv_get)
        .with_function("kv_set", [PTR, PTR], [], UserData::new(()), kv_set);
    let compiled =
        Arc::new(CompiledPlugin::new(builder).map_err(|error| RuntimeError::Compile(first_line(&error.to_string())))?);

    if let Ok(mut cache) = COMPILED.lock() {
        if cache.len() >= MAX_CACHED_MODULES {
            cache.clear();
        }
        cache.insert(key, compiled.clone());
    }

    Ok(compiled)
}

fn kv_get(
    plugin: &mut CurrentPlugin,
    inputs: &[Val],
    outputs: &mut [Val],
    _: UserData<()>,
) -> Result<(), extism::Error> {
    let key: String = plugin.memory_get_val(&inputs[0])?;
    let value = with_storage(plugin, |storage| {
        Ok(storage.values.get(&key).cloned().unwrap_or_default())
    })?;

    let handle = plugin.memory_new(value)?;
    outputs[0] = plugin.memory_to_val(handle);

    Ok(())
}

fn kv_set(plugin: &mut CurrentPlugin, inputs: &[Val], _: &mut [Val], _: UserData<()>) -> Result<(), extism::Error> {
    let key: String = plugin.memory_get_val(&inputs[0])?;
    let value: String = plugin.memory_get_val(&inputs[1])?;

    with_storage(plugin, |storage| storage.set(key, value))
}

fn with_storage<T>(
    plugin: &mut CurrentPlugin,
    use_storage: impl FnOnce(&mut Storage) -> Result<T, extism::Error>,
) -> Result<T, extism::Error> {
    let context = plugin.host_context::<Context>()?.clone();
    let mut storage = context
        .lock()
        .map_err(|_| extism::Error::msg("storage is unavailable"))?;

    match storage.as_mut() {
        Some(storage) => use_storage(storage),
        None => Err(extism::Error::msg("this plugin was not granted storage")),
    }
}

fn first_line(message: &str) -> String {
    message.lines().next().unwrap_or_default().chars().take(300).collect()
}
