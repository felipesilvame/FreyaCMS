use laravel::http::IntoResponse;
use laravel::prelude::*;
use laravel::storage;

use crate::actions::plugins::{DISK, requests};

/// A plugin's icon sprite, as it was rebuilt from plain shapes when the plugin was installed.
pub async fn show(Params(slug): Params<String>) -> laravel::Result<Response> {
    let Some(plugin) = requests::named(&slug).await? else {
        return Err(laravel::abort(404));
    };

    let disk = storage::disk(DISK)?;
    let path = format!("{}/icons.svg", plugin.slug);

    laravel::abort_unless(plugin.manifest.icons.is_some() && disk.exists(&path).await?, 404)?;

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
