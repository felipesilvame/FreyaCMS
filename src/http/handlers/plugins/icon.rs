use laravel::http::IntoResponse;
use laravel::prelude::*;
use laravel::storage;

use crate::actions::plugins::DISK;
use crate::models::Plugin;

/// The plugin's icon. The policy header keeps scripts inside an SVG from ever running.
pub async fn show(plugin: Plugin) -> laravel::Result<Response> {
    let disk = storage::disk(DISK)?;
    let path = format!("{}/icon.svg", plugin.slug);

    laravel::abort_unless(disk.exists(&path).await?, 404)?;

    Ok((
        [
            ("content-type", "image/svg+xml"),
            ("cache-control", "public, max-age=3600"),
            (
                "content-security-policy",
                "default-src 'none'; style-src 'unsafe-inline'; sandbox",
            ),
            ("x-content-type-options", "nosniff"),
        ],
        disk.get(&path).await?.to_vec(),
    )
        .into_response())
}
