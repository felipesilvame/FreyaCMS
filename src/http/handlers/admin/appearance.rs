use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::{plugins, themes};
use crate::models::{ErrorPages, PageChrome, SitePolicy, SiteSettings, User};
use crate::support::trans;

/// What surrounds every theme: the footer, the frame of error pages, and the admin's icons.
#[laravel::input]
#[validate(authenticated)]
pub struct UpdateAppearance {
    #[validate(max_length(500))]
    pub footer_text: Option<String>,
    pub error_pages: Option<ErrorPagesInput>,
    /// The plugin whose icons the admin draws with. Empty goes back to the built-in set.
    #[validate(max_length(64))]
    pub icon_pack: Option<String>,
}

#[laravel::input]
pub struct ErrorPagesInput {
    pub client: PageChromeInput,
    pub server: PageChromeInput,
}

#[laravel::input]
pub struct PageChromeInput {
    #[serde(default)]
    pub show_header: bool,
    #[serde(default)]
    pub show_navigation: bool,
    #[serde(default)]
    pub show_footer: bool,
}

impl From<PageChromeInput> for PageChrome {
    fn from(input: PageChromeInput) -> Self {
        Self {
            show_header: input.show_header,
            show_navigation: input.show_navigation,
            show_footer: input.show_footer,
        }
    }
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<UpdateAppearance>,
) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_appearance, ()).await?;

    if let Some(pack) = &input.icon_pack {
        let offered = themes::icon_sets(&plugins::enabled().await?);

        if !offered.iter().any(|set| &set.plugin == pack) {
            invalid!(icon_pack => trans("That icon set isn't installed, or its plugin is turned off."));
        }
    }

    let mut settings = SiteSettings::load().await?;

    settings.footer_text = input.footer_text.unwrap_or_default();
    settings.icon_pack = input.icon_pack;

    if let Some(error_pages) = input.error_pages {
        settings.error_pages = ErrorPages {
            client: error_pages.client.into(),
            server: error_pages.server.into(),
        };
    }

    settings.save().await?;

    inertia::flash("toast", trans("Appearance saved."))?;

    Ok(Redirect::back())
}
