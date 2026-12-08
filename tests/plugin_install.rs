use std::io::{Cursor, Write};

use app::jobs::RerenderPluginBlocks;
use app::models::{Plugin, PluginSource};
use laravel::http::client;
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;

const CALLOUT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/plugins-src/callout/dist/callout-1.0.0.zip"
);
const MANIFEST: &str = include_str!("fixtures/plugins/probe.toml");
const MODULE: &[u8] = include_bytes!("fixtures/plugins/probe.wasm");

fn package(manifest: &str) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in [("plugin.toml", manifest.as_bytes()), ("plugin.wasm", MODULE)] {
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// A GitHub repository whose `tag` release carries `archive`.
fn release(http: client::HttpFake, tag: &str, archive: Vec<u8>) -> client::HttpFake {
    http.with(
        &format!("api.github.com/repos/acme/probe/releases/tags/{tag}"),
        json!({
            "tag_name": tag,
            "assets": [{
                "name": "probe.zip",
                "size": archive.len(),
                "browser_download_url": format!("https://github.com/acme/probe/releases/download/{tag}/probe.zip"),
            }],
        }),
    )
    .with(
        &format!("github.com/acme/probe/releases/download/{tag}/*"),
        client::response().body(archive),
    )
}

#[laravel::test]
async fn an_archive_on_the_server_is_installed_and_left_turned_off(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("plugins")?;

    app.command(&format!("plugin:install {CALLOUT}"))
        .await
        .assert_successful()
        .assert_error_output_contains("Callout installed at 1.0.0.")
        .assert_error_output_contains("turned off");

    let plugin = Plugin::query().first().await?.expect("plugin");
    assert_eq!(plugin.slug, "callout");
    assert_eq!(plugin.source, PluginSource::Upload);
    assert!(!plugin.enabled);
    disk.assert_exists("callout/plugin.wasm").await;

    Ok(())
}

#[laravel::test]
async fn enable_turns_the_plugin_on_and_approves_its_permissions(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let queue = queue::fake();
    let _http = release(client::fake(), "v1.0.0", package(MANIFEST));

    app.command("plugin:install acme/probe --tag v1.0.0 --enable")
        .await
        .assert_successful()
        .assert_error_output_contains("is turned on.");

    let plugin = Plugin::query().first().await?.expect("plugin");
    assert_eq!(plugin.source, PluginSource::Github);
    assert_eq!(plugin.repository.as_deref(), Some("acme/probe"));
    assert!(plugin.enabled);
    assert!(!plugin.needs_approval());
    assert_eq!(plugin.approved_permissions, plugin.manifest.permissions);
    queue.assert_pushed::<RerenderPluginBlocks>();

    Ok(())
}

#[laravel::test]
async fn installing_a_higher_version_updates_the_plugin(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let newer = MANIFEST.replace("version = \"1.0.0\"", "version = \"1.1.0\"");
    let http = release(client::fake(), "v1.0.0", package(MANIFEST));
    let _http = release(http, "v1.1.0", package(&newer));

    app.command("plugin:install acme/probe --tag v1.0.0")
        .await
        .assert_successful();
    app.command("plugin:install acme/probe --tag v1.1.0")
        .await
        .assert_successful()
        .assert_error_output_contains("updated to 1.1.0.");
    app.command("plugin:install acme/probe --tag v1.0.0")
        .await
        .assert_failed()
        .assert_error_output_contains("already installed");

    let plugin = Plugin::query().first().await?.expect("plugin");
    assert_eq!(plugin.version, "1.1.0");
    assert_eq!(plugin.previous_version.as_deref(), Some("1.0.0"));
    assert_eq!(Plugin::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_source_that_cannot_be_installed_fails_without_installing_anything(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let _http = client::fake().with("api.github.com/*", client::response().status(404));

    app.command("plugin:install ./missing.zip")
        .await
        .assert_failed()
        .assert_error_output_contains("neither a .zip or .tar.gz file");
    app.command("plugin:install acme/missing")
        .await
        .assert_failed()
        .assert_error_output_contains("not found on GitHub");
    app.command(&format!(
        "plugin:install {}",
        concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")
    ))
    .await
    .assert_failed();
    app.command(&format!("plugin:install {CALLOUT} --tag v1"))
        .await
        .assert_failed()
        .assert_error_output_contains("--tag only applies");

    assert_eq!(Plugin::query().count().await?, 0);

    Ok(())
}
