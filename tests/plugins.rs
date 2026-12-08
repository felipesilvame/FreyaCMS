use std::io::{Cursor, Write};

use app::models::{Plugin, PluginDatum, PluginSource, Post, User};
use laravel::http::client::{self, Attachment};
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

const MANIFEST: &str = include_str!("fixtures/plugins/probe.toml");
const MODULE: &[u8] = include_bytes!("fixtures/plugins/probe.wasm");

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn tar_gz(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
    for (name, data) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append_data(&mut header, name, *data).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap()
}

fn package(manifest: &str) -> Vec<u8> {
    zip(&[("plugin.toml", manifest.as_bytes()), ("plugin.wasm", MODULE)])
}

async fn upload(app: &Application, admin: &User, archive: Vec<u8>) -> TestResponse {
    app.post("/admin/plugins")
        .acting_as(admin)
        .attach("file", Attachment::from_data(archive, "plugin.zip"))
        .await
}

/// Install the test plugin and turn it on, approving its permissions.
async fn probe(app: &Application, admin: &User) -> laravel::Result<Plugin> {
    upload(app, admin, package(MANIFEST)).await.assert_redirect();
    app.post("/admin/plugins/probe/activation")
        .acting_as(admin)
        .await
        .assert_redirect();

    Ok(Plugin::query().first().await?.expect("plugin"))
}

fn post_with(title: &str, blocks: serde_json::Value) -> serde_json::Value {
    json!({ "title": title, "blocks": blocks, "status": "draft" })
}

fn echo(id: &str, text: &str) -> serde_json::Value {
    json!({ "id": id, "type": "plugin", "plugin": "probe", "block": "echo", "data": { "text": text, "extra": 1 } })
}

async fn stored(key: &str) -> laravel::Result<Option<String>> {
    Ok(PluginDatum::query()
        .filter(PluginDatum::key.eq(key))
        .first()
        .await?
        .map(|datum| datum.value))
}

#[laravel::test]
async fn only_administrators_manage_plugins(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let editor = User::factory().editor().create().await?;
    let admin = User::factory().administrator().create().await?;

    app.get("/admin/plugins").acting_as(&editor).await.assert_forbidden();
    upload(&app, &editor, package(MANIFEST)).await.assert_forbidden();
    assert_eq!(Plugin::query().count().await?, 0);

    app.get("/admin/plugins")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Plugins/Index")
        .has_count("plugins", 0);

    Ok(())
}

#[laravel::test]
async fn an_uploaded_plugin_is_validated_installed_and_left_turned_off(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;

    let archive = tar_gz(&[
        ("probe/plugin.toml", MANIFEST.as_bytes()),
        ("probe/plugin.wasm", MODULE),
        ("probe/style.css", b".probe-box { color: red }"),
    ]);
    upload(&app, &admin, archive).await.assert_redirect();

    let plugin = Plugin::query().first().await?.expect("plugin");
    assert_eq!((plugin.slug.as_str(), plugin.version.as_str()), ("probe", "1.0.0"));
    assert_eq!(plugin.source, PluginSource::Upload);
    assert!(!plugin.enabled);
    assert!(plugin.needs_approval());

    disk.assert_exists("probe/plugin.wasm").await;
    disk.assert_contents("probe/style.css", ".plugin-probe .probe-box{color: red}")
        .await;
    let staging: Vec<String> = storage::disk("plugins")?.all_files("_staging").try_collect().await?;
    assert!(staging.is_empty(), "temporary files were left behind: {staging:?}");

    app.get("/plugins/probe/style.css")
        .await
        .assert_ok()
        .assert_see(".plugin-probe .probe-box");

    Ok(())
}

#[laravel::test]
async fn unsafe_or_broken_archives_are_refused_and_leave_nothing_behind(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    let empty_module: &[u8] = b"\0asm\x01\0\0\0";

    let refused = [
        b"not an archive".to_vec(),
        zip(&[("../plugin.toml", MANIFEST.as_bytes()), ("plugin.wasm", MODULE)]),
        zip(&[
            ("plugin.toml", MANIFEST.as_bytes()),
            ("plugin.wasm", MODULE),
            ("install.sh", b"rm -rf /"),
        ]),
        zip(&[("plugin.toml", MANIFEST.as_bytes())]),
        zip(&[("plugin.toml", b"slug = 'Not Valid'"), ("plugin.wasm", MODULE)]),
        zip(&[("plugin.toml", MANIFEST.as_bytes()), ("plugin.wasm", b"not wasm")]),
        zip(&[("plugin.toml", MANIFEST.as_bytes()), ("plugin.wasm", empty_module)]),
        zip(&[
            ("plugin.toml", MANIFEST.as_bytes()),
            ("plugin.wasm", MODULE),
            ("style.css", b"@import url(https://evil.example/x.css);"),
        ]),
    ];

    for archive in refused {
        upload(&app, &admin, archive)
            .await
            .assert_redirect()
            .assert_invalid(&["plugin"]);
    }

    assert_eq!(Plugin::query().count().await?, 0);
    let files: Vec<String> = storage::disk("plugins")?.all_files("").try_collect().await?;
    assert!(files.is_empty(), "files were left behind: {files:?}");

    Ok(())
}

#[laravel::test]
async fn turning_a_plugin_on_approves_its_permissions(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;

    let mut plugin = probe(&app, &admin).await?;
    assert!(plugin.enabled);
    assert!(plugin.approved_permissions.storage);
    assert!(!plugin.needs_approval());

    app.delete("/admin/plugins/probe/activation")
        .acting_as(&admin)
        .await
        .assert_redirect();
    plugin.refresh().await?;
    assert!(!plugin.enabled);

    Ok(())
}

#[laravel::test]
async fn plugin_blocks_are_rendered_and_sanitized_when_content_is_saved(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    probe(&app, &admin).await?;

    let blocks = json!([
        echo("p1", "Top level"),
        { "id": "c1", "type": "columns", "columns": [
            { "id": "left", "blocks": [echo("p2", "In a column")] },
            { "id": "right", "blocks": [] },
        ] },
    ]);
    app.post("/admin/posts")
        .acting_as(&admin)
        .json(post_with("With plugins", blocks))
        .await
        .assert_redirect();

    let post = Post::query().first().await?.expect("post");
    let top = &post.blocks[0];
    let html = top["html"].as_str().unwrap();

    assert_eq!(
        html,
        r#"<div class="probe-box"><p class="probe-text">Top level</p><a rel="noopener noreferrer">x</a></div>"#
    );
    assert_eq!(top["version"], "1.0.0");
    assert_eq!(top["data"], json!({ "text": "Top level" }));
    assert!(
        post.blocks[1]["columns"][0]["blocks"][0]["html"]
            .as_str()
            .unwrap()
            .contains("In a column")
    );

    Ok(())
}

#[laravel::test]
async fn a_block_that_hangs_or_fails_keeps_its_last_html(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    probe(&app, &admin).await?;

    let blocks = json!([
        { "id": "s1", "type": "plugin", "plugin": "probe", "block": "spin", "html": "<p>Before</p>" },
        { "id": "s2", "type": "plugin", "plugin": "probe", "block": "silent", "html": "<p>Quiet</p>" },
        { "id": "s3", "type": "plugin", "plugin": "removed", "block": "x", "html": "<p>Orphan</p><script>x()</script>" },
    ]);
    app.post("/admin/posts")
        .acting_as(&admin)
        .json(post_with("Resilient", blocks))
        .await
        .assert_redirect();

    let post = Post::query().first().await?.expect("post");
    assert_eq!(post.blocks[0]["html"], "<p>Before</p>");
    assert_eq!(post.blocks[1]["html"], "<p>Quiet</p>");
    assert_eq!(post.blocks[2]["html"], "<p>Orphan</p>");

    Ok(())
}

#[laravel::test]
async fn the_editor_previews_a_block_without_saving_anything(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    let author = User::factory().author().create().await?;
    let subscriber = User::factory().create().await?;
    probe(&app, &admin).await?;

    let preview = json!({ "block": "echo", "data": { "text": "Live" } });

    let response = app
        .post("/admin/plugins/probe/preview")
        .acting_as(&author)
        .json(preview.clone())
        .await;
    response.assert_ok();
    assert!(response.json()["html"].as_str().unwrap().contains("Live"));
    assert!(!response.json()["html"].as_str().unwrap().contains("script"));

    let response = app
        .post("/admin/plugins/probe/preview")
        .acting_as(&author)
        .json(json!({ "block": "spin" }))
        .await;
    response.assert_ok();
    assert!(response.json()["html"].is_null());
    assert!(response.json()["error"].is_string());

    app.post("/admin/plugins/probe/preview")
        .acting_as(&subscriber)
        .json(preview)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_plugin_can_reject_or_adjust_a_post_before_it_is_saved(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    probe(&app, &admin).await?;

    let paragraph = json!([{ "id": "b1", "type": "paragraph", "html": "Hello" }]);

    app.post("/admin/posts")
        .acting_as(&admin)
        .json(post_with("A forbidden title", paragraph.clone()))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("blocks", "Probe: Titles can't say forbidden.")]);
    assert_eq!(Post::query().count().await?, 0);

    app.post("/admin/pages")
        .acting_as(&admin)
        .json(post_with("Please stamp this", paragraph))
        .await
        .assert_redirect();

    let page = Post::query().first().await?.expect("page");
    assert_eq!(
        page.blocks[1],
        json!({ "id": "stamp", "type": "paragraph", "html": "Stamped" })
    );

    Ok(())
}

#[laravel::test]
async fn site_events_reach_plugins_that_subscribed(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    storage::fake("public")?;
    let admin = User::factory().administrator().create().await?;
    probe(&app, &admin).await?;

    let mut post = post_with("Going live", json!([]));
    post["status"] = json!("published");
    app.post("/admin/posts")
        .acting_as(&admin)
        .json(post)
        .await
        .assert_redirect();

    assert_eq!(stored("count:post.published").await?.as_deref(), Some("1"));
    assert!(stored("last").await?.unwrap().contains("Going live"));

    app.post("/admin/media")
        .acting_as(&admin)
        .attach("file", Attachment::fake_image("photo.png", 10, 10))
        .await
        .assert_redirect();
    assert_eq!(stored("count:media.uploaded").await?.as_deref(), Some("1"));

    app.delete("/admin/plugins/probe/activation")
        .acting_as(&admin)
        .await
        .assert_redirect();
    let mut second = post_with("Quietly live", json!([]));
    second["status"] = json!("published");
    app.post("/admin/posts")
        .acting_as(&admin)
        .json(second)
        .await
        .assert_redirect();
    assert_eq!(stored("count:post.published").await?.as_deref(), Some("1"));

    Ok(())
}

#[laravel::test]
async fn settings_follow_the_manifest_and_the_plugin_can_refuse_them(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    let mut plugin = probe(&app, &admin).await?;

    app.post("/admin/posts")
        .acting_as(&admin)
        .json(post_with("Suffixed", json!([echo("p1", "Hi")])))
        .await
        .assert_redirect();

    app.get("/admin/plugins/probe/settings")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Plugins/Settings")
        .has_count("fields", 1);

    app.put("/admin/plugins/probe/settings")
        .acting_as(&admin)
        .json(json!({ "settings": { "suffix": "bad" } }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["settings"]);

    app.put("/admin/plugins/probe/settings")
        .acting_as(&admin)
        .json(json!({ "settings": { "suffix": "!", "unknown": "dropped" } }))
        .await
        .assert_redirect();

    plugin.refresh().await?;
    assert_eq!(plugin.settings, json!({ "suffix": "!" }));

    let post = Post::query().first().await?.expect("post");
    assert!(post.blocks[0]["html"].as_str().unwrap().contains("Hi!"));

    Ok(())
}

#[laravel::test]
async fn updates_need_a_higher_version_and_new_permissions_need_approval(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    let mut plugin = probe(&app, &admin).await?;

    let update = |archive: Vec<u8>| {
        app.put("/admin/plugins/probe")
            .acting_as(&admin)
            .attach("file", Attachment::from_data(archive, "plugin.zip"))
    };

    update(package(MANIFEST))
        .await
        .assert_redirect()
        .assert_invalid(&["plugin"]);
    update(package(&MANIFEST.replace("slug = \"probe\"", "slug = \"other\"")))
        .await
        .assert_redirect()
        .assert_invalid(&["plugin"]);
    assert_eq!(Plugin::query().count().await?, 1);

    update(package(&MANIFEST.replace("1.0.0", "1.1.0")))
        .await
        .assert_redirect();
    plugin.refresh().await?;
    assert_eq!(plugin.version, "1.1.0");
    assert_eq!(plugin.previous_version.as_deref(), Some("1.0.0"));
    assert!(plugin.enabled);
    disk.assert_exists("_previous/probe/plugin.wasm").await;

    let greedy = MANIFEST
        .replace("1.0.0", "2.0.0")
        .replace("storage = true", "storage = true\nhttp = [\"api.example.com\"]");
    update(package(&greedy)).await.assert_redirect();
    plugin.refresh().await?;
    assert_eq!(plugin.version, "2.0.0");
    assert!(!plugin.enabled);
    assert!(plugin.needs_approval());

    app.post("/admin/plugins/probe/rollback")
        .acting_as(&admin)
        .await
        .assert_redirect();
    plugin.refresh().await?;
    assert_eq!(plugin.version, "1.1.0");
    assert_eq!(plugin.previous_version, None);
    disk.assert_missing("_previous/probe/plugin.wasm").await;

    Ok(())
}

#[laravel::test]
async fn a_plugin_prepares_its_data_once_for_each_version(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    let upgrading = MANIFEST
        .replace("api = 1", "api = 2")
        .replace("post_saving = true", "post_saving = true\nupgrade = true");
    let activate = || app.post("/admin/plugins/probe/activation").acting_as(&admin);
    let update = |version: &str| {
        app.put("/admin/plugins/probe").acting_as(&admin).attach(
            "file",
            Attachment::from_data(package(&upgrading.replace("1.0.0", version)), "plugin.zip"),
        )
    };

    // Installing runs nothing. The first step runs when the plugin is turned on, and only then.
    upload(&app, &admin, package(&upgrading)).await.assert_redirect();
    assert_eq!(stored("upgrades").await?, None);

    activate().await.assert_redirect();
    app.delete("/admin/plugins/probe/activation")
        .acting_as(&admin)
        .await
        .assert_redirect();
    activate().await.assert_redirect();
    assert_eq!(stored("upgrades").await?.as_deref(), Some("new>1.0.0;"));

    update("1.1.0").await.assert_redirect();
    let mut plugin = Plugin::query().first().await?.expect("plugin");
    assert_eq!(stored("upgrades").await?.as_deref(), Some("new>1.0.0;1.0.0>1.1.0;"));
    assert_eq!((plugin.enabled, plugin.data_version.as_deref()), (true, Some("1.1.0")));

    // A step that fails keeps nothing it wrote, and the plugin waits turned off until it passes.
    app.put("/admin/plugins/probe/settings")
        .acting_as(&admin)
        .json(json!({ "settings": { "suffix": "fail-upgrade" } }))
        .await
        .assert_redirect();
    update("1.2.0").await.assert_redirect();
    activate().await.assert_invalid(&["plugin"]);

    plugin.refresh().await?;
    assert_eq!(plugin.version, "1.2.0");
    assert_eq!((plugin.enabled, plugin.data_version.as_deref()), (false, Some("1.1.0")));
    assert_eq!(stored("upgrades").await?.as_deref(), Some("new>1.0.0;1.0.0>1.1.0;"));

    app.put("/admin/plugins/probe/settings")
        .acting_as(&admin)
        .json(json!({ "settings": { "suffix": "" } }))
        .await
        .assert_redirect();
    activate().await.assert_redirect();

    plugin.refresh().await?;
    assert_eq!((plugin.enabled, plugin.data_version.as_deref()), (true, Some("1.2.0")));
    assert_eq!(
        stored("upgrades").await?.as_deref(),
        Some("new>1.0.0;1.0.0>1.1.0;1.1.0>1.2.0;")
    );

    // Going back a version runs nothing, and the data stays as the newer version left it.
    app.post("/admin/plugins/probe/rollback")
        .acting_as(&admin)
        .await
        .assert_redirect();
    activate().await.assert_redirect();

    plugin.refresh().await?;
    assert_eq!(
        (plugin.version.as_str(), plugin.data_version.as_deref()),
        ("1.1.0", Some("1.2.0"))
    );
    assert_eq!(
        stored("upgrades").await?.as_deref(),
        Some("new>1.0.0;1.0.0>1.1.0;1.1.0>1.2.0;")
    );

    Ok(())
}

#[laravel::test]
async fn deleting_a_plugin_removes_its_files_and_data_but_not_published_html(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    probe(&app, &admin).await?;

    let mut post = post_with("Keeps its block", json!([echo("p1", "Still here")]));
    post["status"] = json!("published");
    app.post("/admin/posts")
        .acting_as(&admin)
        .json(post)
        .await
        .assert_redirect();
    assert!(PluginDatum::query().count().await? > 0);

    app.delete("/admin/plugins/probe")
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert_eq!(Plugin::query().count().await?, 0);
    assert_eq!(PluginDatum::query().count().await?, 0);
    disk.assert_missing("probe/plugin.wasm").await;
    disk.assert_missing("probe/plugin.toml").await;

    let post = Post::query().first().await?.expect("post");
    app.put(format!("/admin/posts/{}", post.id))
        .acting_as(&admin)
        .json(post_with("Keeps its block", post.blocks.clone()))
        .await
        .assert_redirect();
    let post = Post::query().first().await?.expect("post");
    assert!(post.blocks[0]["html"].as_str().unwrap().contains("Still here"));

    Ok(())
}

#[laravel::test]
async fn plugins_install_from_a_github_release(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;

    let http = client::fake()
        .with(
            "api.github.com/repos/acme/probe/releases/latest",
            json!({
                "tag_name": "v1.0.0",
                "assets": [{
                    "name": "probe.zip",
                    "size": 1000,
                    "browser_download_url": "https://github.com/acme/probe/releases/download/v1.0.0/probe.zip",
                }],
            }),
        )
        .with(
            "github.com/acme/probe/releases/download/*",
            client::response().body(package(MANIFEST)),
        );

    app.post("/admin/plugins")
        .acting_as(&admin)
        .form([("repository", "https://github.com/acme/probe")])
        .await
        .assert_redirect()
        .assert_valid(&["plugin"]);

    let plugin = Plugin::query().first().await?.expect("plugin");
    assert_eq!(plugin.source, PluginSource::Github);
    assert_eq!(plugin.repository.as_deref(), Some("acme/probe"));
    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test]
async fn a_repository_without_a_packaged_release_is_read_from_its_source(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;

    let source = tar_gz(&[
        ("acme-probe-abc123/plugin.toml", MANIFEST.as_bytes()),
        ("acme-probe-abc123/plugin.wasm", MODULE),
        ("acme-probe-abc123/src/lib.rs", b"// source"),
        ("acme-probe-abc123/Cargo.toml", b"[package]"),
    ]);
    let _http = client::fake()
        .with("api.github.com/repos/acme/probe/releases/tags/v2", 404)
        .with(
            "api.github.com/repos/acme/probe/tarball/v2",
            client::response().body(source),
        )
        .with("api.github.com/repos/acme/missing/*", 404);

    app.post("/admin/plugins")
        .acting_as(&admin)
        .form([("repository", "acme/probe"), ("tag", "v2")])
        .await
        .assert_redirect()
        .assert_valid(&["plugin"]);
    assert_eq!(Plugin::query().count().await?, 1);

    for (repository, tag) in [
        ("acme/missing", ""),
        ("https://evil.example/acme/probe", ""),
        ("acme/probe", "../../x"),
    ] {
        app.post("/admin/plugins")
            .acting_as(&admin)
            .form([("repository", repository), ("tag", tag)])
            .await
            .assert_redirect()
            .assert_invalid(&["plugin"]);
    }
    assert_eq!(Plugin::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn plugins_dropped_into_the_folder_are_found_but_not_turned_on(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    let disk = storage::disk("plugins")?;

    disk.put("probe/plugin.toml", MANIFEST).await?;
    disk.put("probe/plugin.wasm", MODULE).await?;
    disk.put("broken/plugin.toml", "slug = 'broken'").await?;
    disk.put("broken/plugin.wasm", MODULE).await?;

    app.get("/admin/plugins")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("plugins", 1)
        .has_count("problems", 1)
        .equals("plugins.0.source", "folder")
        .equals("plugins.0.enabled", false);

    Ok(())
}

#[laravel::test]
async fn the_bundled_callout_example_installs_and_renders(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    let archive = include_bytes!("../plugins-src/callout/dist/callout-1.0.0.zip");

    upload(&app, &admin, archive.to_vec())
        .await
        .assert_redirect()
        .assert_valid(&["plugin"]);
    app.post("/admin/plugins/callout/activation")
        .acting_as(&admin)
        .await
        .assert_redirect();

    let response = app
        .post("/admin/plugins/callout/preview")
        .acting_as(&admin)
        .json(json!({
            "block": "callout",
            "data": { "tone": "warning", "title": "Heads <up>", "body": "<p>Mind the <b>gap</b>.</p>" },
        }))
        .await;

    response.assert_ok();
    assert_eq!(
        response.json()["html"],
        concat!(
            r#"<div class="callout-box callout-warning">"#,
            r#"<p class="callout-title"><span class="callout-icon">⚠</span> <strong>Heads &lt;up&gt;</strong></p>"#,
            r#"<div class="callout-body"><p>Mind the <b>gap</b>.</p></div></div>"#,
        )
    );

    Ok(())
}
