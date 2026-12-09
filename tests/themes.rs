use std::io::{Cursor, Write};

use app::models::{Plugin, Post, Setting, SiteSettings, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

const PROBE: &str = include_str!("fixtures/plugins/probe.toml");
const PROBE_MODULE: &[u8] = include_bytes!("fixtures/plugins/probe.wasm");

/// A package of looks and nothing else: two themes, a font of its own, and an icon set.
const AURORA: &str = r##"
    slug = "aurora"
    name = "Aurora"
    version = "1.0.0"
    api = 3

    [[fonts]]
    name = "grotesk"
    family = "Space Grotesk"
    files = [{ file = "space-grotesk.woff2", weight = [300, 700] }]

    [[themes]]
    name = "night"
    label = "Aurora Night"
    description = "Deep blues."

    [themes.colors]
    background = "#0b1020"
    text = "#e6e9f5"
    accent = "#7c5cff"

    [themes.typography]
    body_font = "grotesk"
    heading_font = "serif"
    base_size = 17
    heading_weight = 700

    [themes.layout]
    blog = "grid"

    [[themes]]
    name = "day"
    label = "Aurora Day"

    [icons]
    label = "Aurora icons"

    [icons.map]
    dashboard = "house"
    log-out = "door"
"##;

/// The packages `plugins-src/build.sh` made from the two sample plugins.
const AURORA_PACKAGE: &[u8] = include_bytes!("../plugins-src/aurora/dist/aurora-1.0.0.zip");
const FONT_AWESOME_PACKAGE: &[u8] = include_bytes!("../plugins-src/fontawesome/dist/fontawesome-1.0.0.zip");

const FONT: &[u8] = b"wOF2\0\x01\0\0 a font, as far as its first bytes say";

const SPRITE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)">
    <symbol id="house" viewBox="0 0 24 24"><title>House</title><path d="M3 12l9-9 9 9" onclick="alert(2)"/></symbol>
    <symbol id="door" viewBox="0 0 24 24" fill="none" stroke="currentColor"><rect x="4" y="2" width="16" height="20"/></symbol>
    <symbol id="unmapped" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/></symbol>
</svg>"##;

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

fn aurora(manifest: &str) -> Vec<u8> {
    zip(&[
        ("plugin.toml", manifest.as_bytes()),
        ("fonts/space-grotesk.woff2", FONT),
        ("icons.svg", SPRITE.as_bytes()),
    ])
}

async fn install(app: &Application, user: &User, archive: Vec<u8>) -> TestResponse {
    app.post("/admin/themes")
        .acting_as(user)
        .from("/admin/themes")
        .attach("file", Attachment::from_data(archive, "theme.zip"))
        .await
}

#[laravel::test]
async fn the_themes_screen_lists_the_built_in_themes(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let editor = User::factory().editor().create().await?;

    app.get("/admin/themes").acting_as(&editor).await.assert_forbidden();

    app.get("/admin/themes")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Themes/Index")
        .has_count("themes", 4)
        .equals("themes.0.theme.id", "classic")
        .equals("themes.0.active", true)
        .equals("themes.0.customized", false)
        .equals("themes.3.look.colors.background", "#0f172a")
        .has_count("icon_sets", 0)
        .equals("icon_pack", json!(null));

    Ok(())
}

#[laravel::test]
async fn activating_a_theme_changes_the_look_without_touching_content(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let editor = User::factory().editor().create().await?;
    let post = create!(Post::factory().published() { author: &editor, title: "Unchanged" }).await?;

    app.post("/admin/themes/editorial/activation")
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.post("/admin/themes/neon/activation")
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.post("/admin/themes/editorial/activation")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/themes");

    assert_eq!(SiteSettings::load().await?.theme, "editorial");

    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_inertia()
        .equals("site.theme", "editorial")
        .equals("theme.theme", "editorial")
        .equals("theme.colors.background", "#f4f1ea")
        .equals("theme.colors.accent", "#2563eb")
        .equals("theme.layout.blog", "grid")
        .equals("theme.layout.reading_width", "wide")
        .equals("theme.stacks.body", "var(--font-sans)")
        .has_count("theme.stylesheets", 0)
        .missing("site.customizations")
        .equals("post.title", "Unchanged");

    Ok(())
}

#[laravel::test]
async fn an_owner_customizes_each_theme_on_its_own(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let editor = User::factory().editor().create().await?;
    let changes = json!({ "design": {
        "colors": { "accent": "#ff8800", "background": null },
        "typography": { "body_font": "serif", "base_size": 18, "heading_style": "italic", "heading_scale": 1.25 },
        "layout": { "blog": "centered" },
    }});

    app.get("/admin/themes/classic/edit")
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.put("/admin/themes/classic")
        .acting_as(&editor)
        .json(changes.clone())
        .await
        .assert_forbidden();
    app.get("/admin/themes/neon/edit")
        .acting_as(&admin)
        .await
        .assert_not_found();

    app.get("/admin/themes/classic/edit")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Themes/Edit")
        .equals("editing.id", "classic")
        .equals("theme.theme", "classic")
        .equals("active", true)
        .equals("defaults.colors.accent", "#2563eb")
        .equals("defaults.typography.base_size", 16)
        .equals("customization.colors.accent", json!(null))
        .has_count("fonts", 3);

    app.put("/admin/themes/classic")
        .acting_as(&admin)
        .json(changes)
        .await
        .assert_redirect();

    app.get("/")
        .await
        .assert_inertia()
        .equals("theme.colors.accent", "#ff8800")
        .equals("theme.colors.background", "#ffffff")
        .equals("theme.typography.base_size", 18)
        .equals("theme.typography.heading_style", "italic")
        .equals("theme.typography.heading_scale", 1.25)
        .equals("theme.typography.heading_weight", 600)
        .equals("theme.stacks.body", "var(--font-serif)")
        .equals("theme.stacks.heading", "var(--font-serif)")
        .equals("theme.layout.blog", "centered");

    // Another theme starts from its own look, and Classic keeps what was changed in it.
    app.post("/admin/themes/midnight/activation")
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.get("/")
        .await
        .assert_inertia()
        .equals("theme.colors.accent", "#2563eb")
        .equals("theme.typography.base_size", 16);
    app.get("/admin/themes")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("themes.0.customized", true)
        .equals("themes.0.active", false)
        .equals("themes.0.look.colors.accent", "#ff8800")
        .equals("themes.3.active", true);

    // Leaving every token alone goes back to the theme as it ships.
    app.put("/admin/themes/classic")
        .acting_as(&admin)
        .json(json!({ "design": { "colors": { "accent": null }, "typography": { "body_font": "" } } }))
        .await
        .assert_redirect();
    assert!(!SiteSettings::load().await?.customizations.contains_key("classic"));

    Ok(())
}

#[laravel::test]
async fn theme_options_outside_their_range_are_refused(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;

    for (design, field) in [
        (json!({ "colors": { "accent": "red" } }), "colors.accent"),
        (
            json!({ "colors": { "background": "#fff; } body { display: none" } }),
            "colors.background",
        ),
        (json!({ "typography": { "base_size": 60 } }), "typography.base_size"),
        (
            json!({ "typography": { "line_height": 0.2 } }),
            "typography.line_height",
        ),
        (
            json!({ "typography": { "heading_weight": 450 } }),
            "typography.heading_weight",
        ),
        (
            json!({ "typography": { "body_font": "comic-sans" } }),
            "typography.body_font",
        ),
        (
            json!({ "typography": { "heading_font": "missing:font" } }),
            "typography.heading_font",
        ),
        (json!({ "layout": { "blog": "masonry" } }), "design"),
        (json!({ "spacing": { "gap": 4 } }), "design"),
    ] {
        app.put("/admin/themes/classic")
            .acting_as(&admin)
            .json(json!({ "design": design }))
            .await
            .assert_unprocessable()
            .assert_invalid(&[field]);
    }

    assert!(SiteSettings::load().await?.customizations.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_theme_package_installs_without_any_code_and_is_ready_at_once(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    let editor = User::factory().editor().create().await?;

    install(&app, &editor, aurora(AURORA)).await.assert_forbidden();
    assert_eq!(Plugin::query().count().await?, 0);

    install(&app, &admin, aurora(AURORA))
        .await
        .assert_redirect_to("/admin/themes")
        .assert_valid(&["plugin"]);

    let plugin = Plugin::query().first().await?.expect("plugin");
    assert_eq!((plugin.slug.as_str(), plugin.version.as_str()), ("aurora", "1.0.0"));
    assert!(plugin.enabled && !plugin.needs_approval());
    disk.assert_exists("aurora/fonts/space-grotesk.woff2").await;
    disk.assert_missing("aurora/plugin.wasm").await;

    app.get("/admin/themes")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("themes", 6)
        .equals("themes.4.theme.id", "aurora:night")
        .equals("themes.4.theme.label", "Aurora Night")
        .equals("themes.4.theme.plugin.name", "Aurora")
        .equals("themes.4.active", false)
        .equals("themes.4.look.colors.background", "#0b1020")
        .equals("themes.4.look.colors.muted", "#6b6a66")
        .equals(
            "themes.4.look.stacks.body",
            "\"plugin-aurora-grotesk\", ui-sans-serif, system-ui, sans-serif",
        )
        .equals("themes.4.look.stacks.heading", "var(--font-serif)")
        .equals(
            "themes.4.look.stylesheets",
            json!(["/plugins/aurora/fonts.css?v=1.0.0"]),
        )
        .equals("themes.5.theme.id", "aurora:day");

    app.get("/plugins/aurora/fonts.css")
        .await
        .assert_ok()
        .assert_header("content-type", "text/css; charset=utf-8")
        .assert_see("font-family:\"plugin-aurora-grotesk\"")
        .assert_see("url(\"/plugins/aurora/fonts/space-grotesk.woff2?v=1.0.0\") format(\"woff2\")")
        .assert_see("font-weight:300 700");
    app.get("/plugins/aurora/fonts/space-grotesk.woff2")
        .await
        .assert_ok()
        .assert_header("content-type", "font/woff2");
    app.get("/plugins/aurora/fonts/plugin.toml").await.assert_not_found();

    app.post("/admin/themes/aurora:night/activation")
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.get("/")
        .await
        .assert_inertia()
        .equals("theme.theme", "aurora:night")
        .equals("theme.colors.accent", "#7c5cff")
        .equals("theme.typography.base_size", 17)
        .equals("theme.typography.body_font", "aurora:grotesk")
        .equals("theme.layout.blog", "grid");

    // Its fonts are there for any theme, once the package is installed.
    app.put("/admin/themes/classic")
        .acting_as(&admin)
        .json(json!({ "design": { "typography": { "heading_font": "aurora:grotesk" } } }))
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn a_site_falls_back_to_the_default_theme_when_its_themes_plugin_is_gone(
    app: Application,
) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;

    install(&app, &admin, aurora(AURORA)).await.assert_redirect();
    app.post("/admin/themes/aurora:night/activation")
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.put("/admin/themes/classic")
        .acting_as(&admin)
        .json(json!({ "design": { "typography": { "body_font": "aurora:grotesk" } } }))
        .await
        .assert_redirect();

    app.delete("/admin/plugins/aurora/activation")
        .acting_as(&admin)
        .await
        .assert_redirect();

    // The choice is kept for when the plugin comes back; what is shown is Classic, in a font that exists.
    app.get("/")
        .await
        .assert_inertia()
        .equals("site.theme", "aurora:night")
        .equals("theme.theme", "classic")
        .equals("theme.stacks.body", "var(--font-sans)")
        .has_count("theme.stylesheets", 0);
    app.get("/plugins/aurora/fonts.css").await.assert_not_found();
    app.get("/plugins/aurora/fonts/space-grotesk.woff2")
        .await
        .assert_not_found();
    app.get("/admin/themes")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("themes", 4)
        .equals("themes.0.active", true);

    app.post("/admin/plugins/aurora/activation")
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.get("/")
        .await
        .assert_inertia()
        .equals("theme.theme", "aurora:night");

    Ok(())
}

#[laravel::test]
async fn packages_are_checked_before_any_look_is_installed(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    let manifest = AURORA.as_bytes();
    let sprite = SPRITE.as_bytes();
    let with_block = format!("{AURORA}\n[[blocks]]\ntype = \"hero\"\nlabel = \"Hero\"\n");

    let refused = [
        // A plugin that adds nothing to look at belongs on the Plugins screen.
        zip(&[("plugin.toml", PROBE.as_bytes()), ("plugin.wasm", PROBE_MODULE)]),
        // The fonts folder holds exactly the fonts the manifest lists.
        zip(&[("plugin.toml", manifest), ("icons.svg", sprite)]),
        zip(&[
            ("plugin.toml", manifest),
            ("icons.svg", sprite),
            ("fonts/space-grotesk.woff2", FONT),
            ("fonts/extra.woff2", FONT),
        ]),
        zip(&[
            ("plugin.toml", manifest),
            ("icons.svg", sprite),
            ("fonts/space-grotesk.woff2", b"<html>not a font</html>"),
        ]),
        zip(&[
            ("plugin.toml", manifest),
            ("icons.svg", sprite),
            ("fonts/space-grotesk.woff2", FONT),
            ("fonts/readme.txt", b"hello"),
        ]),
        // An icon set needs its sprite, every symbol it maps, and nothing but shapes.
        zip(&[("plugin.toml", manifest), ("fonts/space-grotesk.woff2", FONT)]),
        aurora(&AURORA.replace("\"door\"", "\"window\"")),
        zip(&[
            ("plugin.toml", manifest),
            ("fonts/space-grotesk.woff2", FONT),
            (
                "icons.svg",
                SPRITE
                    .replace("<title>House</title>", "<script>alert(1)</script>")
                    .as_bytes(),
            ),
        ]),
        zip(&[
            ("plugin.toml", manifest),
            ("fonts/space-grotesk.woff2", FONT),
            ("icons.svg", b"<html></html>"),
        ]),
        // What runs still needs a module.
        aurora(&with_block),
        aurora(&AURORA.replace("#0b1020", "url(evil)")),
        aurora(&AURORA.replace("api = 3", "api = 2")),
    ];

    for archive in refused {
        install(&app, &admin, archive)
            .await
            .assert_redirect_back_with_errors(&["plugin"]);
    }

    assert_eq!(Plugin::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_icon_pack_replaces_the_admins_icons(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    let editor = User::factory().editor().create().await?;

    install(&app, &admin, aurora(AURORA)).await.assert_redirect();

    // The stored sprite was rebuilt: only mapped symbols, shapes, and the attributes that draw them.
    disk.assert_contents(
        "aurora/icons.svg",
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg">"##,
            r##"<symbol id="house" viewBox="0 0 24 24"><path d="M3 12l9-9 9 9"/></symbol>"##,
            r##"<symbol id="door" viewBox="0 0 24 24" fill="none" stroke="currentColor">"##,
            r##"<rect x="4" y="2" width="16" height="20"/></symbol></svg>"##,
        ),
    )
    .await;
    app.get("/plugins/aurora/icons.svg")
        .await
        .assert_ok()
        .assert_header("content-type", "image/svg+xml")
        .assert_see("<symbol id=\"house\"")
        .assert_dont_see("alert");

    app.get("/admin/themes")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("icon_sets", 1)
        .equals("icon_sets.0.label", "Aurora icons")
        .equals("icon_pack", json!(null))
        .equals("icons", json!(null));

    app.put("/admin/appearance")
        .acting_as(&editor)
        .json(json!({ "icon_pack": "aurora" }))
        .await
        .assert_forbidden();
    app.put("/admin/appearance")
        .acting_as(&admin)
        .json(json!({ "icon_pack": "fontawesome" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["icon_pack"]);
    app.put("/admin/appearance")
        .acting_as(&admin)
        .json(json!({ "icon_pack": "aurora", "footer_text": "Made with Rust" }))
        .await
        .assert_redirect();

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("icons.sprite", "/plugins/aurora/icons.svg?v=1.0.0")
        .equals("icons.map.dashboard", "house")
        .equals("icons.map.log-out", "door")
        .equals("site.footer_text", "Made with Rust");
    app.get("/").await.assert_inertia().equals("icons", json!(null));

    // With the plugin turned off the admin draws its own icons again.
    app.delete("/admin/plugins/aurora/activation")
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("icons", json!(null));
    app.get("/plugins/aurora/icons.svg").await.assert_not_found();

    app.put("/admin/appearance")
        .acting_as(&admin)
        .json(json!({ "icon_pack": null }))
        .await
        .assert_redirect();
    assert_eq!(SiteSettings::load().await?.icon_pack, None);

    Ok(())
}

#[laravel::test]
async fn updating_and_going_back_carry_the_fonts_along(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    let newer = AURORA
        .replace("version = \"1.0.0\"", "version = \"1.1.0\"")
        .replace("space-grotesk.woff2", "space-grotesk-v2.woff2");

    install(&app, &admin, aurora(AURORA)).await.assert_redirect();
    install(
        &app,
        &admin,
        zip(&[
            ("plugin.toml", newer.as_bytes()),
            ("fonts/space-grotesk-v2.woff2", FONT),
            ("icons.svg", SPRITE.as_bytes()),
        ]),
    )
    .await
    .assert_redirect()
    .assert_valid(&["plugin"]);

    let plugin = Plugin::query().first().await?.expect("plugin");
    assert_eq!(plugin.version, "1.1.0");
    assert!(plugin.enabled);
    disk.assert_exists("aurora/fonts/space-grotesk-v2.woff2").await;
    disk.assert_missing("aurora/fonts/space-grotesk.woff2").await;
    disk.assert_exists("_previous/aurora/fonts/space-grotesk.woff2").await;
    app.get("/plugins/aurora/fonts.css")
        .await
        .assert_see("space-grotesk-v2.woff2?v=1.1.0");

    app.post("/admin/plugins/aurora/rollback")
        .acting_as(&admin)
        .await
        .assert_redirect();

    disk.assert_exists("aurora/fonts/space-grotesk.woff2").await;
    disk.assert_missing("aurora/fonts/space-grotesk-v2.woff2").await;
    app.get("/plugins/aurora/fonts/space-grotesk.woff2").await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_theme_dropped_into_the_plugins_folder_is_found(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    let disk = storage::disk("plugins")?;

    disk.put("aurora/plugin.toml", AURORA).await?;
    disk.put("aurora/fonts/space-grotesk.woff2", FONT).await?;
    disk.put("aurora/icons.svg", SPRITE).await?;

    app.get("/admin/plugins")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("plugins", 1)
        .has_count("problems", 0)
        .equals("plugins.0.enabled", false)
        .equals("plugins.0.passive", true)
        .equals("plugins.0.themes", json!(["Aurora Night", "Aurora Day"]))
        .equals("plugins.0.fonts", json!(["Space Grotesk"]))
        .equals("plugins.0.icons", "Aurora icons");

    let sprite = String::from_utf8(disk.get("aurora/icons.svg").await?.to_vec())?;
    assert!(!sprite.contains("alert") && !sprite.contains("unmapped"), "{sprite}");

    // Like any plugin, it shows up among the themes once it is turned on.
    app.get("/admin/themes")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("themes", 4);
    app.post("/admin/plugins/aurora/activation")
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.get("/admin/themes")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("themes", 6);

    Ok(())
}

#[laravel::test]
async fn a_package_with_looks_and_code_waits_for_approval(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;
    let manifest = format!(
        "{}\n[[themes]]\nname = \"plain\"\nlabel = \"Plain\"\n",
        PROBE.replace("api = 1", "api = 3").replace("api = 2", "api = 3")
    );

    install(
        &app,
        &admin,
        zip(&[("plugin.toml", manifest.as_bytes()), ("plugin.wasm", PROBE_MODULE)]),
    )
    .await
    .assert_redirect()
    .assert_valid(&["plugin"]);

    let plugin = Plugin::query().first().await?.expect("plugin");
    assert!(!plugin.enabled);
    app.get("/admin/themes")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("themes", 4);

    Ok(())
}

#[laravel::test]
async fn sites_keep_the_accent_and_font_they_chose_before_themes_had_options(app: Application) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    for (key, value) in [
        ("theme", json!("midnight")),
        ("accent_color", json!("#e11d48")),
        ("font", json!("serif")),
    ] {
        create!(Setting {
            key: key.to_owned(),
            value,
            created_at: now,
            updated_at: now,
        })
        .await?;
    }

    app.get("/")
        .await
        .assert_inertia()
        .equals("theme.theme", "midnight")
        .equals("theme.colors.accent", "#e11d48")
        .equals("theme.stacks.body", "var(--font-serif)");

    // Saving anything stores the look in its new place, and it stays what the owner chose.
    let admin = User::factory().administrator().create().await?;
    app.put("/admin/appearance")
        .acting_as(&admin)
        .json(json!({ "footer_text": "Hello" }))
        .await
        .assert_redirect();

    let customization = &SiteSettings::load().await?.customizations["midnight"];
    assert_eq!(customization.colors.accent.as_deref(), Some("#e11d48"));
    assert_eq!(customization.typography.body_font.as_deref(), Some("serif"));

    Ok(())
}

#[laravel::test]
async fn the_api_describes_the_active_theme(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;

    app.post("/admin/themes/midnight/activation")
        .acting_as(&admin)
        .await
        .assert_redirect();

    app.get("/api/v1/site")
        .await
        .assert_ok()
        .assert_json_path("theme", "midnight")
        .assert_json_path("accent_color", "#2563eb")
        .assert_json_path("colors.background", "#0f172a")
        .assert_json_path("typography.base_size", 16)
        .assert_json_path("layout.blog", "sidebar");

    Ok(())
}

#[laravel::test]
async fn the_sample_theme_and_icon_packages_install(app: Application) -> laravel::Result<()> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;

    for package in [AURORA_PACKAGE, FONT_AWESOME_PACKAGE] {
        install(&app, &admin, package.to_vec())
            .await
            .assert_redirect_to("/admin/themes")
            .assert_valid(&["plugin"]);
    }

    app.get("/admin/themes")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("themes", 6)
        .equals("themes.4.theme.id", "aurora:night")
        .equals("themes.5.theme.id", "aurora:paper")
        .equals(
            "themes.5.look.stacks.heading",
            "\"plugin-aurora-fraunces\", ui-serif, Georgia, serif",
        )
        .has_count("icon_sets", 1)
        .equals("icon_sets.0.plugin", "fontawesome")
        .equals("icon_sets.0.map.dashboard", "gauge-high");

    app.get("/plugins/aurora/fonts.css")
        .await
        .assert_ok()
        .assert_see("fraunces-latin-400-italic.woff2?v=1.0.0")
        .assert_see("font-style:italic");
    app.get("/plugins/fontawesome/icons.svg")
        .await
        .assert_ok()
        .assert_see("<symbol id=\"gauge-high\" viewBox=\"0 0 512 512\">");

    Ok(())
}
