//! Outgoing webhooks: telling other systems (an ERP, an invoicing service, a chat room) about what
//! happens on the site, whether the site itself or a plugin announced it.

use hmac::{Hmac, KeyInit, Mac};
use serde_json::Value;
use sha2::Sha256;

use crate::jobs::DeliverWebhook;
use crate::models::Webhook;

/// Queue a delivery to every enabled webhook that listens for this event. A failure here never
/// breaks the request that caused the event.
pub async fn announce(event: &str, payload: &Value) {
    let webhooks = match Webhook::query().filter(Webhook::enabled.eq(true)).get().await {
        Ok(webhooks) => webhooks,
        Err(error) => {
            tracing::warn!(%error, "could not load webhooks for an event");
            return;
        }
    };

    for webhook in webhooks.into_iter().filter(|webhook| webhook.listens_for(event)) {
        let job = DeliverWebhook {
            webhook_id: webhook.id,
            event: event.to_owned(),
            payload: payload.clone(),
            sent_at: laravel::now().timestamp().as_second(),
        };

        if let Err(error) = job.dispatch().await {
            tracing::warn!(webhook = webhook.id, event, %error, "webhook delivery could not be queued");
        }
    }
}

/// The value of the `X-Freya-Signature` header: an HMAC-SHA256 of the exact body, keyed with the
/// webhook's secret, so the receiver can check who sent it and that nothing changed on the way.
pub fn signature(secret: &str, body: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
    mac.update(body.as_bytes());

    let digest: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();

    format!("sha256={digest}")
}

/// Webhooks go to public HTTPS addresses. Plain HTTP is accepted only while developing.
pub fn url_is_allowed(url: &str) -> bool {
    let insecure = laravel::config().app.debug && url.starts_with("http://");

    (url.starts_with("https://") || insecure)
        && url.len() <= 500
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
        && url
            .split("://")
            .nth(1)
            .is_some_and(|rest| !rest.starts_with('/') && !rest.is_empty())
}
