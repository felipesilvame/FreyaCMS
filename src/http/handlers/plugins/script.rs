use laravel::http::IntoResponse;
use laravel::prelude::*;
use laravel::storage;

use crate::actions::plugins::DISK;
use crate::models::Plugin;

/// The script a plugin runs in visitors' browsers, for plugins the administrator allowed to.
pub async fn show(plugin: Plugin) -> laravel::Result<Response> {
    laravel::abort_unless(plugin.enabled && plugin.granted().scripts, 404)?;

    let disk = storage::disk(DISK)?;
    let path = format!("{}/script.js", plugin.slug);

    laravel::abort_unless(disk.exists(&path).await?, 404)?;

    Ok((
        [
            ("content-type", "text/javascript; charset=utf-8"),
            ("cache-control", "public, max-age=3600"),
            ("x-content-type-options", "nosniff"),
        ],
        disk.get(&path).await?.to_vec(),
    )
        .into_response())
}
