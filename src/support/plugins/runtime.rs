//! Running plugin code: every call gets a fresh Extism instance with capped memory and time, no
//! file system, network access only to approved hosts, and JSON in and out.
//!
//! Plugin code runs on a blocking thread. When it asks the CMS for something (a query, an email),
//! the request travels over a channel to the task that started the call, which answers it with
//! its own database transaction and request context. Nothing the plugin asks for runs on its thread.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use extism::{CompiledPlugin, CurrentPlugin, PTR, Plugin, PluginBuilder, UserData, Val, Wasm};
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};

/// 32 MB of linear memory, in 64 KiB WebAssembly pages.
const MEMORY_PAGES: u32 = 512;
const MAX_OUTPUT_BYTES: usize = 1024 * 1024;
const MAX_CACHED_MODULES: usize = 32;
const MAX_HOST_CALLS: usize = 5_000;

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

/// What the CMS does for a plugin while it runs: queries on its tables, mail, events.
pub trait Host: Send {
    /// Answer one request from the plugin. An `Err` reaches the plugin as an error it can handle.
    fn handle(&mut self, request: Value) -> impl Future<Output = Result<Value, String>> + Send;
}

/// For calls that must not reach the CMS at all.
pub struct NoHost;

impl Host for NoHost {
    async fn handle(&mut self, _: Value) -> Result<Value, String> {
        Err("this call has no access to the site".into())
    }
}

type Reply = oneshot::Sender<Result<Value, String>>;

struct State {
    storage: Option<Storage>,
    requests: mpsc::UnboundedSender<(Value, Reply)>,
    host_calls: usize,
}

type Context = Arc<Mutex<State>>;

/// Call one export with a JSON input, returning its JSON output and the storage as it ended up.
/// `host` answers the plugin's requests on the calling task while the plugin runs.
pub async fn call<H: Host>(
    module: Vec<u8>,
    sandbox: Sandbox,
    export: &'static str,
    input: &Value,
    host: &mut H,
) -> Result<(Value, Option<Storage>), RuntimeError> {
    let input = serde_json::to_vec(input).map_err(|error| RuntimeError::Failed(error.to_string()))?;
    let (requests, mut inbox) = mpsc::unbounded_channel();

    let running = tokio::task::spawn_blocking(move || {
        let compiled = compile(&module, &sandbox.hosts, sandbox.limit)?;
        let mut plugin =
            Plugin::new_from_compiled(&compiled).map_err(|error| RuntimeError::Failed(error.to_string()))?;

        if !plugin.function_exists(export) {
            return Err(RuntimeError::MissingExport(export.to_owned()));
        }

        let context: Context = Arc::new(Mutex::new(State {
            storage: sandbox.storage,
            requests,
            host_calls: 0,
        }));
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
        let storage = context.lock().map_or(None, |mut state| state.storage.take());

        Ok((value, storage))
    });

    // The channel closes when the plugin's thread is done with it, whether it returned or failed.
    while let Some((request, reply)) = inbox.recv().await {
        let _ = reply.send(host.handle(request).await);
    }

    running.await.map_err(|error| RuntimeError::Failed(error.to_string()))?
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
        .with_function("kv_set", [PTR, PTR], [], UserData::new(()), kv_set)
        .with_function("host_call", [PTR], [PTR], UserData::new(()), host_call);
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

/// Hand a JSON request to the CMS and wait for its JSON answer: `{"ok": ...}` or `{"error": "..."}`.
fn host_call(
    plugin: &mut CurrentPlugin,
    inputs: &[Val],
    outputs: &mut [Val],
    _: UserData<()>,
) -> Result<(), extism::Error> {
    let request: String = plugin.memory_get_val(&inputs[0])?;
    let answer = match serde_json::from_str(&request) {
        Ok(request) => ask_host(plugin, request)?,
        Err(error) => Err(format!("the request is not JSON: {error}")),
    };

    let response = match answer {
        Ok(value) => json!({ "ok": value }),
        Err(error) => json!({ "error": error }),
    };
    let handle = plugin.memory_new(response.to_string())?;
    outputs[0] = plugin.memory_to_val(handle);

    Ok(())
}

fn ask_host(plugin: &mut CurrentPlugin, request: Value) -> Result<Result<Value, String>, extism::Error> {
    let context = plugin.host_context::<Context>()?.clone();
    let (reply, answer) = oneshot::channel();

    {
        let mut state = context
            .lock()
            .map_err(|_| extism::Error::msg("the site is unavailable"))?;

        state.host_calls += 1;
        if state.host_calls > MAX_HOST_CALLS {
            return Err(extism::Error::msg(format!(
                "a plugin can ask the site for at most {MAX_HOST_CALLS} things per call"
            )));
        }

        state
            .requests
            .send((request, reply))
            .map_err(|_| extism::Error::msg("the site stopped listening"))?;
    }

    answer
        .blocking_recv()
        .map_err(|_| extism::Error::msg("the site stopped listening"))
}

fn with_storage<T>(
    plugin: &mut CurrentPlugin,
    use_storage: impl FnOnce(&mut Storage) -> Result<T, extism::Error>,
) -> Result<T, extism::Error> {
    let context = plugin.host_context::<Context>()?.clone();
    let mut state = context
        .lock()
        .map_err(|_| extism::Error::msg("storage is unavailable"))?;

    match state.storage.as_mut() {
        Some(storage) => use_storage(storage),
        None => Err(extism::Error::msg("this plugin was not granted storage")),
    }
}

fn first_line(message: &str) -> String {
    message.lines().next().unwrap_or_default().chars().take(300).collect()
}
