pub mod activation;
pub mod preview;
pub mod rollback;
pub mod screens;
pub mod settings;

use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::plugins::install::{self, Package, Repository};
use crate::models::{Plugin, PluginSource, SitePolicy, User};
use crate::support::plugins::Contents;
use crate::support::plugins::archive::MAX_ARCHIVE_BYTES;
use crate::support::trans;

/// A plugin arrives either as an uploaded archive or as a GitHub repository to download.
#[laravel::input]
#[validate(authenticated)]
pub struct PluginPackage {
    #[validate(max_kilobytes(24576))]
    pub file: Option<UploadedFile>,
    #[validate(max_length(200))]
    pub repository: Option<String>,
    #[validate(max_length(100))]
    pub tag: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(SitePolicy::manage_plugins, ()).await?;

    let problems = install::discover().await?;
    let plugins: Vec<Value> = Plugin::query()
        .order_by(Plugin::name)
        .get()
        .await?
        .iter()
        .map(summary)
        .collect();

    Ok(inertia::render("Admin/Plugins/Index", props! { plugins, problems }))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<PluginPackage>,
) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_plugins, ()).await?;

    let (package, source, repository) = fetch(&input, None).await?;
    let plugin = install::install(package, source, repository).await?;

    let message = trans(":name :version installed. Review its permissions and turn it on.");
    inertia::flash("toast", announce(&message, &plugin))?;

    Ok(redirect!(index))
}

/// Update one plugin, from a new archive or by checking its GitHub repository again.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    plugin: Plugin,
    Valid(input): Valid<PluginPackage>,
) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_plugins, ()).await?;

    let (package, source, repository) = fetch(&input, Some(&plugin)).await?;

    if package.manifest.slug != plugin.slug {
        invalid!(plugin => trans("That archive is a different plugin."));
    }

    let was_enabled = plugin.enabled;
    let plugin = install::install(package, source, repository).await?;

    let message = if plugin.needs_approval() {
        trans(":name updated to :version. It asks for new permissions, so it was turned off until you approve them.")
    } else if was_enabled && !plugin.enabled {
        trans(
            ":name updated to :version, but it could not prepare its data, so it was turned off. Turn it on to try again.",
        )
    } else {
        trans(":name updated to :version.")
    };
    inertia::flash("toast", announce(&message, &plugin))?;

    Ok(redirect!(index))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, plugin: Plugin) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_plugins, ()).await?;

    install::uninstall(plugin).await?;

    inertia::flash("toast", trans("Plugin deleted."))?;

    Ok(redirect!(index))
}

pub async fn fetch(
    input: &PluginPackage,
    updating: Option<&Plugin>,
) -> laravel::Result<(Package, PluginSource, Option<String>)> {
    if let Some(file) = &input.file {
        let bytes = file.bytes().await?;

        if bytes.len() > MAX_ARCHIVE_BYTES {
            invalid!(plugin => trans("The archive is too large."));
        }

        let package = install::inspect(&bytes, Contents::Package).await?;

        return Ok((package, PluginSource::Upload, None));
    }

    let named = input.repository.as_deref().filter(|name| !name.trim().is_empty());
    let stored = updating.and_then(|plugin| plugin.repository.as_deref());

    let Some(repository) = named.or(stored).and_then(Repository::parse) else {
        invalid!(plugin => trans("Upload a .zip or .tar.gz archive, or enter a GitHub repository like owner/name."));
    };

    let tag = input.tag.as_deref().map(str::trim).filter(|tag| !tag.is_empty());
    if tag.is_some_and(|tag| !install::tag_is_valid(tag)) {
        invalid!(plugin => trans("That tag name isn't valid."));
    }

    let package = install::fetch_from_github(&repository, tag).await?;

    Ok((package, PluginSource::Github, Some(repository.as_str().to_owned())))
}

fn announce(message: &str, plugin: &Plugin) -> String {
    message
        .replace(":name", &plugin.name)
        .replace(":version", &plugin.version)
}

/// What the Plugins screen shows for one plugin.
pub fn summary(plugin: &Plugin) -> Value {
    let manifest = &plugin.manifest;

    json!({
        "slug": plugin.slug,
        "name": plugin.name,
        "version": plugin.version,
        "author": manifest.author,
        "description": manifest.description,
        "source": plugin.source,
        "repository": plugin.repository,
        "enabled": plugin.enabled,
        "needs_approval": plugin.needs_approval(),
        "permissions": manifest.permissions,
        "hooks": manifest.hooks,
        "blocks": manifest.blocks.iter().map(|block| &block.label).collect::<Vec<_>>(),
        "has_settings": !manifest.settings.is_empty(),
        "mount": plugin.site_prefix(),
        "tables": manifest.tables.len(),
        "routes": manifest.routes.len(),
        "capabilities": manifest.capabilities.iter().map(|capability| &capability.label).collect::<Vec<_>>(),
        "roles": manifest.roles.iter().map(|role| &role.label).collect::<Vec<_>>(),
        "emits": manifest.emits,
        "themes": manifest.themes.iter().map(|theme| &theme.label).collect::<Vec<_>>(),
        "fonts": manifest.fonts.iter().map(|font| &font.family).collect::<Vec<_>>(),
        "icons": manifest.icons.as_ref().map(|icons| &icons.label),
        "passive": manifest.is_passive(),
        "home": manifest.admin_menu.first().filter(|_| plugin.enabled).map(|entry| {
            format!("{}{}", plugin.admin_prefix(), entry.path.trim_end_matches('/'))
        }),
        "previous_version": plugin.previous_version,
    })
}
