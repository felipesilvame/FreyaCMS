//! Getting plugins onto the site: every upload, GitHub download and folder drop is validated in
//! full before it replaces anything, staged in a temporary folder, and that folder is always removed.

use laravel::http::client;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage::{self, Disk};
use laravel::stream::TryStreamExt;
use serde::Deserialize;

use crate::actions::plugins::{database, fields, rejected};
use crate::jobs::RerenderPluginBlocks;
use crate::models::{Plugin, PluginDatum, PluginSource};
use crate::support::plugins::archive::{self, ALLOWED_FILES, FONTS_FOLDER, MAX_ARCHIVE_BYTES, MAX_FONT_BYTES};
use crate::support::plugins::{Contents, Manifest, PluginFiles, assets, manifest, runtime};
use crate::support::trans;

pub const DISK: &str = "plugins";

/// Folders on the plugins disk that hold work in progress rather than a plugin. Slugs can't contain `_`.
const STAGING: &str = "_staging";
const PREVIOUS: &str = "_previous";

/// A plugin whose files passed every check and are ready to be written.
pub struct Package {
    pub manifest: Manifest,
    files: PluginFiles,
}

/// Validate an uploaded or downloaded archive without writing anything to disk.
pub async fn inspect(bytes: &[u8], contents: Contents) -> laravel::Result<Package> {
    let files = archive::unpack(bytes, contents).map_err(|error| refused(trans(&error.to_string())))?;

    check(files).await
}

async fn check(mut files: PluginFiles) -> laravel::Result<Package> {
    let source = std::str::from_utf8(files.manifest()).map_err(|_| refused("plugin.toml is not valid UTF-8."))?;
    let manifest = Manifest::parse(source).map_err(|error| refused(error.to_string()))?;

    check_module(&manifest, &files).await?;
    check_fonts(&manifest, &files)?;
    clean_icons(&manifest, &mut files)?;

    if files.get("script.js").is_some() && !manifest.permissions.scripts {
        return Err(refused("script.js needs permissions.scripts = true in plugin.toml."));
    }

    if let Some(icon) = files.get("icon.svg") {
        assets::check_svg(icon).map_err(|error| refused(error.to_string()))?;
    }

    if let Some(css) = files.get("style.css") {
        let css = std::str::from_utf8(css).map_err(|_| refused("style.css is not valid UTF-8."))?;
        let scoped = assets::scope_css(css, &manifest.slug).map_err(|error| refused(error.to_string()))?;
        files.0.insert("style.css".into(), scoped.into_bytes());
    }

    Ok(Package { manifest, files })
}

/// A plugin that only carries themes, fonts or icons needs no module. Anything that runs does.
async fn check_module(manifest: &Manifest, files: &PluginFiles) -> laravel::Result<()> {
    let exports = manifest.required_exports();

    let Some(module) = files.module() else {
        if exports.is_empty() {
            return Ok(());
        }

        return Err(refused(format!(
            "The package has no plugin.wasm, which plugin.toml needs for: {}",
            exports.join(", ")
        )));
    };

    let missing = runtime::missing_exports(module.to_vec(), exports)
        .await
        .map_err(|error| refused(error.to_string()))?;
    if !missing.is_empty() {
        return Err(refused(format!(
            "plugin.wasm does not export what plugin.toml declares: {}",
            missing.join(", ")
        )));
    }

    Ok(())
}

/// The fonts folder holds exactly the files the manifest lists, and each is the font it says it is.
fn check_fonts(manifest: &Manifest, files: &PluginFiles) -> laravel::Result<()> {
    for name in manifest.font_files() {
        let Some(font) = files.get(&format!("{FONTS_FOLDER}/{name}")) else {
            return Err(refused(format!(
                "plugin.toml lists fonts/{name}, which the package doesn't contain."
            )));
        };

        assets::check_font(name, font).map_err(|error| refused(error.to_string()))?;
    }

    if let Some(unlisted) = files
        .fonts()
        .find(|name| !manifest.font_files().any(|listed| listed == *name))
    {
        return Err(refused(format!(
            "fonts/{unlisted} isn't listed by any font in plugin.toml."
        )));
    }

    Ok(())
}

/// Replace the icon sprite with a rebuilt one holding only the symbols the manifest maps.
fn clean_icons(manifest: &Manifest, files: &mut PluginFiles) -> laravel::Result<()> {
    let (pack, sprite) = match (&manifest.icons, files.get("icons.svg")) {
        (None, None) => return Ok(()),
        (Some(_), None) => {
            return Err(refused(
                "plugin.toml declares icons, so the package needs an icons.svg.",
            ));
        }
        (None, Some(_)) => return Err(refused("icons.svg needs an [icons] table in plugin.toml.")),
        (Some(pack), Some(sprite)) => (pack, sprite),
    };

    let sprite = std::str::from_utf8(sprite).map_err(|_| refused("icons.svg is not valid UTF-8."))?;
    let sprite = assets::clean_sprite(sprite, |id| pack.map.values().any(|symbol| symbol == id))
        .map_err(|error| refused(error.to_string()))?;

    if let Some((icon, symbol)) = pack.map.iter().find(|(_, symbol)| !sprite.symbols.contains(symbol)) {
        return Err(refused(format!(
            "icons.map: \"{icon}\" points at \"{symbol}\", which icons.svg doesn't have."
        )));
    }

    files.0.insert("icons.svg".into(), sprite.svg.into_bytes());

    Ok(())
}

/// Install a new plugin, or update the installed one with the same slug to a higher version.
pub async fn install(package: Package, source: PluginSource, repository: Option<String>) -> laravel::Result<Plugin> {
    let existing = Plugin::query()
        .filter(Plugin::slug.eq(&package.manifest.slug))
        .first()
        .await?;

    if let Some(plugin) = &existing
        && package.manifest.semver() <= plugin.manifest.semver()
    {
        let message = trans(":name :version is already installed. Upload a higher version to update it.");
        return Err(refused(
            message
                .replace(":name", &plugin.name)
                .replace(":version", &plugin.version),
        ));
    }

    let disk = storage::disk(DISK)?;
    let staging = format!("{STAGING}/{}", laravel::str::random(24).to_lowercase());

    let written = write_files(&disk, &staging, &package, existing.is_some()).await;
    let cleaned = disk.delete_directory(&staging).await;
    written?;
    cleaned?;

    let manifest = package.manifest;

    let plugin = match existing {
        Some(mut plugin) => {
            let still_approved = manifest.permissions.is_covered_by(&plugin.approved_permissions);
            let settings = fields::clean(&manifest.settings, &plugin.settings);
            let previous_version = plugin.version.clone();

            if plugin.enabled && still_approved && manifest.permissions.database {
                database::sync_schema(&manifest).await?;
            }

            update!(plugin {
                name: manifest.name.clone(),
                version: manifest.version.clone(),
                enabled: plugin.enabled && still_approved,
                previous_version: Some(previous_version),
                source,
                repository,
                settings,
                manifest,
            })
            .await?;

            // A plugin never runs on data its new version hasn't prepared. Turning it on tries again...
            if plugin.enabled && super::prepare_data(&mut plugin).await?.is_err() {
                update!(plugin { enabled: false }).await?;
            }

            if plugin.enabled {
                RerenderPluginBlocks { plugin_id: plugin.id }.dispatch().await?;
            }

            plugin
        }
        None => {
            create!(Plugin {
                slug: manifest.slug.clone(),
                name: manifest.name.clone(),
                version: manifest.version.clone(),
                enabled: false,
                approved_permissions: manifest::Permissions::default(),
                settings: fields::defaults(&manifest.settings),
                source,
                repository,
                manifest,
            })
            .await?
        }
    };

    Ok(plugin)
}

/// Write the package to the staging folder, then swap it into place, keeping the version it replaces.
async fn write_files(disk: &Disk, staging: &str, package: &Package, replacing: bool) -> laravel::Result<()> {
    let slug = &package.manifest.slug;

    for (name, data) in &package.files.0 {
        disk.put(&format!("{staging}/{name}"), data.as_slice()).await?;
    }

    if replacing {
        disk.delete_directory(&format!("{PREVIOUS}/{slug}")).await?;
        move_files(disk, slug, &format!("{PREVIOUS}/{slug}")).await?;
    }

    disk.delete_directory(slug).await?;
    move_files(disk, staging, slug).await
}

async fn move_files(disk: &Disk, from: &str, to: &str) -> laravel::Result<()> {
    for (name, _) in ALLOWED_FILES {
        let path = format!("{from}/{name}");

        if disk.exists(&path).await? {
            disk.move_to(&path, &format!("{to}/{name}")).await?;
        }
    }

    for name in font_files(disk, from).await? {
        let font = format!("{FONTS_FOLDER}/{name}");
        disk.move_to(&format!("{from}/{font}"), &format!("{to}/{font}")).await?;
    }

    Ok(())
}

/// The font files in a plugin's folder. Anything else a developer keeps beside them is left alone.
async fn font_files(disk: &Disk, folder: &str) -> laravel::Result<Vec<String>> {
    let fonts = format!("{folder}/{FONTS_FOLDER}");
    let paths: Vec<String> = disk.files(&fonts).try_collect().await?;

    Ok(paths
        .iter()
        .filter_map(|path| path.rsplit('/').next())
        .filter(|name| manifest::is_font_file(name))
        .map(str::to_owned)
        .collect())
}

/// Put back the version an update replaced. Only one step back is kept.
pub async fn roll_back(plugin: &mut Plugin) -> laravel::Result<()> {
    let disk = storage::disk(DISK)?;
    let previous = format!("{PREVIOUS}/{}", plugin.slug);

    if plugin.previous_version.is_none() || !disk.exists(&format!("{previous}/plugin.toml")).await? {
        return Err(refused(trans("There is no earlier version to go back to.")));
    }

    let source = disk.get(&format!("{previous}/plugin.toml")).await?;
    let manifest = Manifest::parse(&String::from_utf8_lossy(&source)).map_err(|error| refused(error.to_string()))?;

    disk.delete_directory(&plugin.slug).await?;
    move_files(&disk, &previous, &plugin.slug).await?;
    disk.delete_directory(&previous).await?;

    let still_approved = manifest.permissions.is_covered_by(&plugin.approved_permissions);
    let settings = fields::clean(&manifest.settings, &plugin.settings);

    update!(plugin {
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        enabled: plugin.enabled && still_approved,
        previous_version: None::<String>,
        settings,
        manifest,
    })
    .await?;

    if plugin.enabled {
        RerenderPluginBlocks { plugin_id: plugin.id }.dispatch().await?;
    }

    Ok(())
}

/// Remove a plugin, its files and everything it stored, its tables included. Blocks it rendered
/// keep their last HTML.
pub async fn uninstall(plugin: Plugin) -> laravel::Result<()> {
    let disk = storage::disk(DISK)?;

    PluginDatum::query()
        .filter(PluginDatum::plugin_id.eq(plugin.id))
        .delete()
        .await?;
    database::drop_tables(&plugin.manifest).await?;

    disk.delete_directory(&plugin.slug).await?;
    disk.delete_directory(&format!("{PREVIOUS}/{}", plugin.slug)).await?;

    plugin.delete().await?;

    Ok(())
}

/// Register plugins a developer dropped straight into the plugins folder. They start turned off,
/// and a folder that fails validation is left alone and reported.
pub async fn discover() -> laravel::Result<Vec<String>> {
    let disk = storage::disk(DISK)?;
    let folders: Vec<String> = disk.directories("").try_collect().await?;
    let installed: Vec<String> = Plugin::query().pluck(Plugin::slug).await?;
    let mut problems = Vec::new();

    for folder in folders {
        let slug = folder.trim_matches('/').to_owned();

        if !manifest::is_slug(&slug) || installed.contains(&slug) {
            continue;
        }

        match read_folder(&disk, &slug).await {
            Ok(package) if package.manifest.slug == slug => {
                install_dropped(&disk, package).await?;
            }
            Ok(package) => problems.push(format!(
                "{slug}: the folder must be named after the plugin's slug ({})",
                package.manifest.slug
            )),
            Err(error) => problems.push(format!("{slug}: {}", describe(&error))),
        }
    }

    Ok(problems)
}

async fn read_folder(disk: &Disk, slug: &str) -> laravel::Result<Package> {
    let mut files = PluginFiles::default();

    for (name, limit) in ALLOWED_FILES {
        let path = format!("{slug}/{name}");

        if !disk.exists(&path).await? {
            continue;
        }
        if disk.size(&path).await? > limit {
            return Err(refused(format!("{name} is larger than allowed.")));
        }

        files.0.insert(name.to_owned(), disk.get(&path).await?.to_vec());
    }

    for name in font_files(disk, slug).await? {
        let path = format!("{slug}/{FONTS_FOLDER}/{name}");

        if disk.size(&path).await? > MAX_FONT_BYTES {
            return Err(refused(format!("fonts/{name} is larger than allowed.")));
        }

        files
            .0
            .insert(format!("{FONTS_FOLDER}/{name}"), disk.get(&path).await?.to_vec());
    }

    if files.manifest().is_empty() {
        return Err(refused("the folder needs a plugin.toml"));
    }

    check(files).await
}

async fn install_dropped(disk: &Disk, package: Package) -> laravel::Result<()> {
    let manifest = package.manifest;

    // The developer's stylesheet and icon sprite are replaced with their checked forms, as an archive install would store them...
    for name in ["style.css", "icons.svg"] {
        if let Some(checked) = package.files.get(name) {
            disk.put(&format!("{}/{name}", manifest.slug), checked).await?;
        }
    }

    create!(Plugin {
        slug: manifest.slug.clone(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        enabled: false,
        approved_permissions: manifest::Permissions::default(),
        settings: fields::defaults(&manifest.settings),
        source: PluginSource::Folder,
        repository: None::<String>,
        manifest,
    })
    .await?;

    Ok(())
}

/// Remove staging folders a crashed install left behind. Finished installs remove their own.
pub async fn sweep_staging() -> laravel::Result<()> {
    let disk = storage::disk(DISK)?;
    let stale_before = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    let folders: Vec<String> = disk.directories(STAGING).try_collect().await?;

    for folder in folders {
        let files: Vec<String> = disk.all_files(&folder).try_collect().await?;
        let mut newest = None;

        for file in &files {
            newest = newest.max(disk.last_modified(file).await?);
        }

        if newest.is_none_or(|modified| modified < stale_before) {
            disk.delete_directory(&folder).await?;
        }
    }

    Ok(())
}

/// A repository on GitHub, as `owner/name`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repository(String);

impl Repository {
    /// Accepts `owner/name` or a github.com URL, and nothing that could point the download elsewhere.
    pub fn parse(input: &str) -> Option<Self> {
        let input = input.trim().trim_end_matches('/');
        let path = input
            .strip_prefix("https://github.com/")
            .or_else(|| input.strip_prefix("http://github.com/"))
            .or_else(|| input.strip_prefix("github.com/"))
            .unwrap_or(input);
        let path = path.strip_suffix(".git").unwrap_or(path);

        let (owner, name) = path.split_once('/')?;
        let valid = |part: &str| {
            (1..=100).contains(&part.len())
                && part != "."
                && part != ".."
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        };

        (valid(owner) && valid(name)).then(|| Self(format!("{owner}/{name}")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
}

/// Download a plugin from a public GitHub repository: the release's packaged archive when it has
/// one, otherwise the repository's files at that tag, which must already contain a built `plugin.wasm`.
pub async fn fetch_from_github(repository: &Repository, tag: Option<&str>) -> laravel::Result<Package> {
    let api = format!("https://api.github.com/repos/{}", repository.as_str());
    let release_url = match tag {
        Some(tag) => format!("{api}/releases/tags/{tag}"),
        None => format!("{api}/releases/latest"),
    };

    let response = github(&release_url).await?;
    let release: Option<Release> = match response.status().as_u16() {
        200 => Some(response.json()?),
        404 => None,
        status => return Err(refused(github_problem(status))),
    };

    let packaged = release.as_ref().and_then(|release| {
        release.assets.iter().find(|asset| {
            asset.name.ends_with(".zip") || asset.name.ends_with(".tar.gz") || asset.name.ends_with(".tgz")
        })
    });

    if let Some(asset) = packaged {
        if asset.size > MAX_ARCHIVE_BYTES as u64 {
            return Err(refused(trans("The archive is too large.")));
        }
        if !asset.browser_download_url.starts_with("https://github.com/") {
            return Err(refused(trans(
                "GitHub returned a download link FreyaCMS doesn't trust.",
            )));
        }

        let bytes = download(&asset.browser_download_url).await?;
        return inspect(&bytes, Contents::Package).await;
    }

    let reference = release.map(|release| release.tag_name).or(tag.map(str::to_owned));
    let tarball = match reference {
        Some(reference) => format!("{api}/tarball/{reference}"),
        None => format!("{api}/tarball"),
    };

    let bytes = download(&tarball).await?;
    inspect(&bytes, Contents::Source).await
}

/// Tags end up in a GitHub URL, so only plain tag names are accepted.
pub fn tag_is_valid(tag: &str) -> bool {
    (1..=100).contains(&tag.len())
        && !tag.contains("..")
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+'))
}

async fn github(url: &str) -> laravel::Result<client::Response> {
    client::get(url)
        .header("user-agent", "FreyaCMS")
        .accept("application/vnd.github+json")
        .timeout(15.seconds())
        .await
        .map_err(|_| refused(trans("GitHub could not be reached. Try again in a moment.")))
}

/// Stream a download into memory, giving up as soon as it passes the size limit.
async fn download(url: &str) -> laravel::Result<Vec<u8>> {
    let unreachable = || refused(trans("GitHub could not be reached. Try again in a moment."));

    let response = client::get(url)
        .header("user-agent", "FreyaCMS")
        .timeout(30.seconds())
        .stream()
        .await
        .map_err(|_| unreachable())?;

    if !response.successful() {
        return Err(refused(github_problem(response.status().as_u16())));
    }

    let mut bytes = Vec::new();
    let mut chunks = response.chunks();

    while let Some(chunk) = chunks.try_next().await.map_err(|_| unreachable())? {
        if bytes.len() + chunk.len() > MAX_ARCHIVE_BYTES {
            return Err(refused(trans("The archive is too large.")));
        }
        bytes.extend_from_slice(&chunk);
    }

    Ok(bytes)
}

fn github_problem(status: u16) -> String {
    match status {
        404 => trans("That repository, release or tag was not found on GitHub. Private repositories aren't supported."),
        403 | 429 => trans("GitHub is limiting requests from this server. Try again later."),
        _ => trans("GitHub could not be reached. Try again in a moment."),
    }
}

fn refused(message: impl Into<String>) -> laravel::Error {
    rejected("plugin", message)
}

/// The reason a package was refused, as plain text for logs and the console.
pub fn describe(error: &laravel::Error) -> String {
    match error.downcast_ref::<laravel::validation::InvalidInput>() {
        Some(invalid) => invalid
            .errors()
            .iter()
            .flat_map(|(_, messages)| messages.iter().cloned())
            .collect::<Vec<_>>()
            .join(" "),
        None => error.to_string(),
    }
}
