use laravel::inertia;
use laravel::prelude::*;

use crate::actions::themes::Catalog;
use crate::http::handlers::admin::themes;
use crate::models::{SitePolicy, SiteSettings, User};
use crate::support::trans;

/// Switch the site to this theme. Content is untouched, and so is what the owner customized in any theme.
pub async fn store(Authenticated(user): Authenticated<User>, Params(id): Params<String>) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_appearance, ()).await?;

    let catalog = Catalog::load().await?;
    let Some(theme) = catalog.theme(&id) else {
        return Err(laravel::abort(404));
    };

    let mut settings = SiteSettings::load().await?;
    settings.theme = theme.id.clone();
    settings.save().await?;

    inertia::flash(
        "toast",
        trans(":name is now the site's theme.").replace(":name", &theme.label),
    )?;

    Ok(redirect!(themes::index))
}
