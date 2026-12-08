use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::{menus, plugins};
use crate::models::{CategoryPolicy, CommentPolicy, MediaPolicy, PostPolicy, SitePolicy, SiteSettings, User};
use crate::support::Locale;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let site = SiteSettings::load().await?;
        let menus = menus::located().await?;

        let can = json!({
            "posts": request.can(PostPolicy::view_any, ()).await?,
            "create_posts": request.can(PostPolicy::create, ()).await?,
            "pages": request.can(PostPolicy::create_page, ()).await?,
            "media": request.can(MediaPolicy::view_any, ()).await?,
            "upload": request.can(MediaPolicy::create, ()).await?,
            "terms": request.can(CategoryPolicy::create, ()).await?,
            "comments": request.can(CommentPolicy::view_any, ()).await?,
            "settings": request.can(SitePolicy::manage_settings, ()).await?,
            "appearance": request.can(SitePolicy::manage_appearance, ()).await?,
            "users": request.can(SitePolicy::manage_users, ()).await?,
            "plugins": request.can(SitePolicy::manage_plugins, ()).await?,
        });
        let extensions = json!({
            "menus": plugins::admin_menu(user.as_ref()).await?,
            "scripts": plugins::scripts(user.as_ref()).await?,
        });

        Ok(props! {
            auth => json!({ "user": user, "can": can }),
            site,
            menus,
            plugins => extensions,
            locale => Locale::of(request),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}
