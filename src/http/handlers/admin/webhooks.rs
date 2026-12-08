use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::{plugins, webhooks};
use crate::models::{SitePolicy, User, Webhook};
use crate::support::plugins::PluginEvent;
use crate::support::trans;

#[laravel::input]
#[validate(authenticated)]
pub struct WebhookInput {
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(required, max_length(500))]
    pub url: String,
    #[validate(min_items(1), max_items(50), each(required, max_length(120)))]
    pub events: Vec<String>,
    #[serde(default)]
    pub enabled: bool,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(SitePolicy::manage_settings, ()).await?;

    let webhooks: Vec<Value> = Webhook::query()
        .order_by(Webhook::name)
        .get()
        .await?
        .iter()
        .map(|webhook| {
            json!({
                "id": webhook.id,
                "name": webhook.name,
                "url": webhook.url,
                "secret": webhook.secret,
                "events": webhook.events,
                "enabled": webhook.enabled,
                "last_status": webhook.last_status,
                "last_delivered_at": webhook.last_delivered_at,
                "failures": webhook.failures,
            })
        })
        .collect();

    Ok(inertia::render(
        "Admin/Webhooks/Index",
        props! { webhooks, events => known_events().await? },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<WebhookInput>,
) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_settings, ()).await?;
    ensure_reachable(&input)?;

    create!(Webhook {
        name: &input.name,
        url: input.url.trim(),
        secret: laravel::str::random(40),
        events: json!(input.events),
        enabled: input.enabled,
    })
    .await?;

    inertia::flash("toast", trans("Webhook added."))?;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut webhook: Webhook,
    Valid(input): Valid<WebhookInput>,
) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_settings, ()).await?;
    ensure_reachable(&input)?;

    update!(webhook {
        name: &input.name,
        url: input.url.trim(),
        events: json!(input.events),
        enabled: input.enabled,
        failures: 0,
    })
    .await?;

    inertia::flash("toast", trans("Webhook updated."))?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, webhook: Webhook) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_settings, ()).await?;

    webhook.delete().await?;

    inertia::flash("toast", trans("Webhook deleted."))?;

    Ok(Redirect::back())
}

fn ensure_reachable(input: &WebhookInput) -> laravel::Result<()> {
    if !webhooks::url_is_allowed(input.url.trim()) {
        invalid!(url => trans("Enter a full https:// address."));
    }

    Ok(())
}

/// The events worth offering: the site's own, and every one an enabled plugin says it announces.
async fn known_events() -> laravel::Result<Vec<String>> {
    let mut events: Vec<String> = PluginEvent::ALL.iter().map(|event| event.name().to_owned()).collect();

    for plugin in plugins::enabled().await? {
        events.extend(
            plugin
                .manifest
                .emits
                .iter()
                .map(|event| format!("{}.{event}", plugin.slug)),
        );
    }

    Ok(events)
}
