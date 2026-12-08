//! The plugin the test suite installs. Each export misbehaves on request, so tests can watch
//! FreyaCMS contain it. Rebuild `../probe.wasm` with `../build.sh` after changing this file.

use extism_pdk::*;
use serde_json::{Value, json};

#[host_fn]
extern "ExtismHost" {
    fn kv_get(key: String) -> String;
    fn kv_set(key: String, value: String);
}

#[plugin_fn]
pub fn render_block(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    let text = input["data"]["text"].as_str().unwrap_or_default();
    let suffix = input["settings"]["suffix"].as_str().unwrap_or_default();

    match input["block"].as_str() {
        Some("spin") => loop {
            std::hint::black_box(0);
        },
        Some("silent") => Ok(Json(json!({ "nothing": true }))),
        _ => Ok(Json(json!({
            "html": format!(
                r#"<div class="probe-box theme-hijack" onclick="steal()"><script>steal()</script><p class="probe-text">{text}{suffix}</p><a href="javascript:steal()">x</a></div>"#
            ),
        }))),
    }
}

#[plugin_fn]
pub fn post_saving(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    let title = input["post"]["title"].as_str().unwrap_or_default();

    if title.contains("forbidden") {
        return Ok(Json(json!({ "error": "Titles can't say forbidden." })));
    }

    if title.contains("stamp") {
        let mut blocks = input["blocks"].as_array().cloned().unwrap_or_default();
        blocks.push(json!({ "id": "stamp", "type": "paragraph", "html": "Stamped<script>x()</script>" }));
        return Ok(Json(json!({ "blocks": blocks })));
    }

    Ok(Json(json!({})))
}

#[plugin_fn]
pub fn on_event(Json(input): Json<Value>) -> FnResult<()> {
    let event = input["event"].as_str().unwrap_or_default().to_owned();
    let key = format!("count:{event}");

    let count: u64 = unsafe { kv_get(key.clone())? }.parse().unwrap_or(0);

    unsafe {
        kv_set(key, (count + 1).to_string())?;
        kv_set("last".into(), input["payload"].to_string())?;
    }

    Ok(())
}

#[plugin_fn]
pub fn settings_saved(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    if input["settings"]["suffix"] == "bad" {
        return Ok(Json(json!({ "error": "That suffix isn't allowed." })));
    }

    Ok(Json(json!({})))
}
