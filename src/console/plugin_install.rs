use std::path::Path;

use laravel::console::{Console, command};
use laravel::validation::InvalidInput;

use crate::actions::plugins::install::{self, Package, Repository};
use crate::actions::plugins::{rejected, turn_on};
use crate::models::{Plugin, PluginSource};
use crate::support::plugins::Contents;
use crate::support::plugins::archive::MAX_ARCHIVE_BYTES;

/// Install or update a plugin from a packaged archive or a public GitHub repository...
#[command("plugin:install")]
async fn install_plugin(
    /// A .zip or .tar.gz file on this server, or a GitHub repository like owner/name.
    source: String,
    /// The GitHub release or tag to install instead of the latest release.
    #[arg(long)]
    tag: Option<String>,
    /// Turn the plugin on, approving the permissions it asks for.
    #[arg(long)]
    enable: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let (mut plugin, updating, was_enabled) = match install_from(&source, tag.as_deref()).await {
        Ok(installed) => installed,
        // A refused package is the operator's to fix, not an application error worth reporting.
        Err(error) if error.downcast_ref::<InvalidInput>().is_some() => {
            console.error(install::describe(&error));

            return Ok(1);
        }
        Err(error) => return Err(error),
    };

    let verb = if updating { "updated to" } else { "installed at" };
    console.success(format!("{} {verb} {}.", plugin.name, plugin.version));

    if enable {
        let permissions = &plugin.manifest.permissions;
        for host in &permissions.http {
            console.info(format!("Approved: calling {host}."));
        }
        if permissions.storage {
            console.info("Approved: storing its own data.");
        }

        turn_on(&mut plugin).await?;
        console.success(format!("{} is turned on.", plugin.name));
    } else if plugin.needs_approval() && updating {
        console.warn("It asks for new permissions, so it is turned off. Pass --enable to approve them.");
    } else if was_enabled && !plugin.enabled {
        console.warn("It could not prepare its data, so it is turned off. Pass --enable to try again.");
    } else if !plugin.enabled {
        console.info("It is turned off. Pass --enable, or review its permissions under Plugins in the admin.");
    }

    Ok(0)
}

/// Returns the plugin, whether it replaced a version that was already installed, and whether that
/// version was turned on.
async fn install_from(source: &str, tag: Option<&str>) -> laravel::Result<(Plugin, bool, bool)> {
    let (package, origin, repository) = fetch(source, tag).await?;
    let installed = Plugin::query()
        .filter(Plugin::slug.eq(&package.manifest.slug))
        .first()
        .await?;
    let was_enabled = installed.as_ref().is_some_and(|plugin| plugin.enabled);

    Ok((
        install::install(package, origin, repository).await?,
        installed.is_some(),
        was_enabled,
    ))
}

async fn fetch(source: &str, tag: Option<&str>) -> laravel::Result<(Package, PluginSource, Option<String>)> {
    let refused = |message: &str| rejected("plugin", message);

    if Path::new(source).is_file() {
        if tag.is_some() {
            return Err(refused("--tag only applies to a GitHub repository."));
        }
        if tokio::fs::metadata(source).await?.len() > MAX_ARCHIVE_BYTES as u64 {
            return Err(refused("The archive is too large."));
        }

        let bytes = tokio::fs::read(source).await?;
        let package = install::inspect(&bytes, Contents::Package).await?;

        return Ok((package, PluginSource::Upload, None));
    }

    let Some(repository) = Repository::parse(source) else {
        return Err(refused(&format!(
            "`{source}` is neither a .zip or .tar.gz file on this server nor a GitHub repository like owner/name."
        )));
    };

    if tag.is_some_and(|tag| !install::tag_is_valid(tag)) {
        return Err(refused("That tag name isn't valid."));
    }

    let package = install::fetch_from_github(&repository, tag).await?;

    Ok((package, PluginSource::Github, Some(repository.as_str().to_owned())))
}
