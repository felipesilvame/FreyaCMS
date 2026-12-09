use laravel::http::IntoResponse;
use laravel::prelude::*;
use laravel::storage;

use crate::actions::plugins::{DISK, requests};
use crate::actions::themes;
use crate::support::plugins::archive::FONTS_FOLDER;

/// The `@font-face` rules for the fonts a plugin ships, written from its manifest.
pub async fn index(Params(slug): Params<String>) -> laravel::Result<Response> {
    let Some(plugin) = requests::named(&slug).await? else {
        return Err(laravel::abort(404));
    };

    Ok((
        [
            ("content-type", "text/css; charset=utf-8"),
            ("cache-control", "public, max-age=3600"),
            ("x-content-type-options", "nosniff"),
        ],
        themes::font_faces(&plugin),
    )
        .into_response())
}

/// One font file. Only the files the manifest lists are served, whatever else sits in the folder.
pub async fn show(Params((slug, file)): Params<(String, String)>) -> laravel::Result<Response> {
    let Some(plugin) = requests::named(&slug).await? else {
        return Err(laravel::abort(404));
    };
    let Some(font) = plugin
        .manifest
        .fonts
        .iter()
        .flat_map(|font| &font.files)
        .find(|font| font.file == file)
    else {
        return Err(laravel::abort(404));
    };

    let disk = storage::disk(DISK)?;
    let path = format!("{}/{FONTS_FOLDER}/{}", plugin.slug, font.file);

    laravel::abort_unless(disk.exists(&path).await?, 404)?;

    let content_type = match font.format() {
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "opentype" => "font/otf",
        _ => "font/ttf",
    };

    Ok((
        [
            ("content-type", content_type),
            // The stylesheet names each file with the plugin's version, so a new version is a new URL.
            ("cache-control", "public, max-age=31536000, immutable"),
            ("x-content-type-options", "nosniff"),
        ],
        disk.get(&path).await?.to_vec(),
    )
        .into_response())
}
