use laravel::inertia;
use laravel::prelude::*;

use crate::actions::plugins::install;
use crate::http::handlers::admin::plugins;
use crate::models::{Plugin, SitePolicy, User};
use crate::support::trans;

/// Go back to the version the last update replaced.
pub async fn store(Authenticated(user): Authenticated<User>, mut plugin: Plugin) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_plugins, ()).await?;

    install::roll_back(&mut plugin).await?;

    let message = trans(":name is back on version :version.");
    inertia::flash(
        "toast",
        message
            .replace(":name", &plugin.name)
            .replace(":version", &plugin.version),
    )?;

    Ok(redirect!(plugins::index))
}
