pub mod activation;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::plugins::install;
use crate::actions::themes::{self, Catalog, Theme};
use crate::actions::{self, plugins::rejected};
use crate::http::handlers::admin::plugins::{PluginPackage, fetch};
use crate::models::{SitePolicy, SiteSettings, User};
use crate::support::design::Design;
use crate::support::trans;

/// The tokens the owner sets for one theme. A token left empty keeps the theme's own value.
#[laravel::input]
#[validate(authenticated)]
pub struct Customization {
    #[serde(default)]
    pub design: Value,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(SitePolicy::manage_appearance, ()).await?;

    let plugins = actions::plugins::enabled().await?;
    let catalog = Catalog::of(&plugins);
    let site = SiteSettings::load().await?;
    let active = &catalog.active(&site).id;

    let themes: Vec<Value> = catalog
        .themes()
        .iter()
        .map(|theme| {
            let customized = site
                .customizations
                .get(&theme.id)
                .is_some_and(|design| !design.is_empty());

            json!({
                "theme": theme,
                "look": catalog.look(theme, &site),
                "active": &theme.id == active,
                "customized": customized,
            })
        })
        .collect();

    Ok(inertia::render(
        "Admin/Themes/Index",
        props! {
            themes,
            icon_sets => themes::icon_sets(&plugins),
            icon_pack => themes::icon_set(&plugins, &site).map(|set| set.plugin),
            can_install => user.can(SitePolicy::manage_plugins, ()).await?,
        },
    ))
}

/// Install a package of themes, fonts or icons. One that runs no code and asks for no permission
/// has nothing to review, so it is turned on right away.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<PluginPackage>,
) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_plugins, ()).await?;

    let (package, source, repository) = fetch(&input, None).await?;

    if !package.manifest.has_appearance() {
        invalid!(plugin => trans("That package has no themes, fonts or icons. Install it under Plugins."));
    }

    let mut plugin = install::install(package, source, repository).await?;

    let message = if plugin.enabled {
        trans(":name :version installed.")
    } else if plugin.manifest.is_passive() {
        actions::plugins::turn_on(&mut plugin).await?;
        trans(":name :version installed.")
    } else {
        trans(":name :version installed. It also runs code, so review it and turn it on under Plugins.")
    };
    inertia::flash(
        "toast",
        message
            .replace(":name", &plugin.name)
            .replace(":version", &plugin.version),
    )?;

    Ok(redirect!(index))
}

pub async fn edit(Authenticated(user): Authenticated<User>, Params(id): Params<String>) -> laravel::Result<Page> {
    user.authorize(SitePolicy::manage_appearance, ()).await?;

    let catalog = Catalog::load().await?;
    let site = SiteSettings::load().await?;
    let theme = find(&catalog, &id)?;

    Ok(inertia::render(
        "Admin/Themes/Edit",
        props! {
            // Not `theme`: that name is the shared prop every page draws the site's look from...
            editing => theme,
            defaults => catalog.defaults(theme),
            customization => site.customizations.get(&theme.id).cloned().unwrap_or_default(),
            fonts => catalog.fonts(),
            active => catalog.active(&site).id == theme.id,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(input): Valid<Customization>,
) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_appearance, ()).await?;

    let catalog = Catalog::load().await?;
    let theme = find(&catalog, &id)?;

    let design: Design = serde_json::from_value(input.design)
        .map_err(|_| rejected("design", trans("Those theme options could not be read.")))?;
    design
        .validate(|font| catalog.knows_font(font))
        .map_err(|error| rejected(error.field, trans(&format!("This {}.", error.problem))))?;

    let mut settings = SiteSettings::load().await?;

    if design.is_empty() {
        settings.customizations.remove(&theme.id);
    } else {
        settings.customizations.insert(theme.id.clone(), design);
    }

    settings.save().await?;

    inertia::flash("toast", trans("Theme saved."))?;

    Ok(Redirect::back())
}

fn find<'a>(catalog: &'a Catalog, id: &str) -> laravel::Result<&'a Theme> {
    catalog.theme(id).ok_or_else(|| laravel::abort(404))
}
