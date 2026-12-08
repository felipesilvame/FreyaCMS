use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::Value;

use crate::actions::plugins;
use crate::http::handlers::admin::plugins::summary;
use crate::jobs::RerenderPluginBlocks;
use crate::models::{Plugin, SitePolicy, User};
use crate::support::trans;

#[laravel::input]
#[validate(authenticated)]
pub struct PluginSettings {
    #[serde(default)]
    pub settings: Value,
}

pub async fn edit(Authenticated(user): Authenticated<User>, plugin: Plugin) -> laravel::Result<Page> {
    user.authorize(SitePolicy::manage_plugins, ()).await?;
    laravel::abort_if(plugin.manifest.settings.is_empty(), 404)?;

    Ok(inertia::render(
        "Admin/Plugins/Settings",
        props! {
            plugin => summary(&plugin),
            fields => &plugin.manifest.settings,
            settings => &plugin.settings,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut plugin: Plugin,
    Valid(input): Valid<PluginSettings>,
) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_plugins, ()).await?;
    laravel::abort_if(plugin.manifest.settings.is_empty(), 404)?;

    let settings = plugins::check_settings(&plugin, &input.settings).await?;
    update!(plugin { settings }).await?;

    if plugin.enabled {
        RerenderPluginBlocks { plugin_id: plugin.id }.dispatch().await?;
    }

    inertia::flash("toast", trans("Plugin settings saved."))?;

    Ok(redirect!(edit, &plugin))
}
