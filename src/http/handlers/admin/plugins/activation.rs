use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::admin::plugins;
use crate::jobs::RerenderPluginBlocks;
use crate::models::{Plugin, SitePolicy, User};
use crate::support::trans;

/// Turn the plugin on. Doing so approves the permissions its manifest asks for.
pub async fn store(Authenticated(user): Authenticated<User>, mut plugin: Plugin) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_plugins, ()).await?;

    let approved_permissions = plugin.manifest.permissions.clone();
    update!(plugin {
        enabled: true,
        approved_permissions
    })
    .await?;

    RerenderPluginBlocks { plugin_id: plugin.id }.dispatch().await?;

    inertia::flash("toast", trans("Plugin turned on."))?;

    Ok(redirect!(plugins::index))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, mut plugin: Plugin) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_plugins, ()).await?;

    update!(plugin { enabled: false }).await?;

    inertia::flash("toast", trans("Plugin turned off."))?;

    Ok(redirect!(plugins::index))
}
