use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::plugins;

use crate::http::handlers::admin::dashboard;
use crate::models::{Role, SiteSettings, User};
use crate::support::plugins::PluginEvent;
use crate::support::trans;

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn create() -> laravel::Result<Page> {
    ensure_registration_enabled().await?;

    head::merge(Head::new().title(trans("Register")));

    Ok(inertia::render("Auth/Register", props! {}))
}

/// New accounts are subscribers; an administrator promotes them from the users screen.
pub async fn store(auth: Auth<User>, Valid(form): Valid<Register>) -> laravel::Result<Redirect> {
    ensure_registration_enabled().await?;

    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
        role: Role::Subscriber,
    })
    .await?;

    auth.login(&user).await?;

    let payload = json!({ "id": user.id, "name": user.name, "role": user.role });
    plugins::announce(PluginEvent::UserRegistered, payload).await;

    Ok(redirect!(dashboard::show))
}

async fn ensure_registration_enabled() -> laravel::Result<()> {
    let site = SiteSettings::load().await?;

    laravel::abort_unless(site.registration_enabled, 404)
}
