use laravel::http::IntoResponse;
use laravel::prelude::*;
use laravel::storage;

use crate::actions::plugins::DISK;
use crate::models::Plugin;

/// The plugin's stylesheet, already scoped to its own blocks when it was installed. A plugin
/// without one gets an empty stylesheet, so pages can link it without knowing.
pub async fn show(plugin: Plugin) -> laravel::Result<Response> {
    let disk = storage::disk(DISK)?;
    let path = format!("{}/style.css", plugin.slug);

    let css = if disk.exists(&path).await? {
        disk.get(&path).await?.to_vec()
    } else {
        Vec::new()
    };

    Ok((
        [
            ("content-type", "text/css; charset=utf-8"),
            ("cache-control", "public, max-age=3600"),
            ("x-content-type-options", "nosniff"),
        ],
        css,
    )
        .into_response())
}
