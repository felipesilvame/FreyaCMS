use laravel::http::client;
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use serde_json::{Value, json};

use crate::actions::webhooks;
use crate::models::Webhook;

/// A webhook that keeps failing is turned off, so a dead address doesn't fill the queue forever.
const MAX_FAILURES: i32 = 20;

/// Post one event to one webhook, signed with its secret.
#[derive(Queueable)]
pub struct DeliverWebhook {
    pub webhook_id: u64,
    pub event: String,
    pub payload: Value,
    pub sent_at: i64,
}

#[job(tries = 4, backoff = [30.seconds(), 5.minutes(), 30.minutes()])]
impl DeliverWebhook {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(mut webhook) = Webhook::find(self.webhook_id).await? else {
            return Ok(());
        };

        if !webhook.enabled {
            return Ok(());
        }

        let body = json!({ "event": self.event, "sent_at": self.sent_at, "payload": self.payload }).to_string();
        let signature = webhooks::signature(&webhook.secret, &body);

        let response = client::post(&webhook.url)
            .header("user-agent", "FreyaCMS-Webhook")
            .header("x-freya-event", &self.event)
            .header("x-freya-signature", &signature)
            .body(body, "application/json")
            .timeout(10.seconds())
            .await;

        let status = response
            .as_ref()
            .ok()
            .map(|response| i32::from(response.status().as_u16()));
        let delivered = response.as_ref().is_ok_and(|response| response.successful());
        let failures = if delivered { 0 } else { webhook.failures + 1 };

        update!(webhook {
            last_status: status,
            last_delivered_at: laravel::now(),
            failures,
            enabled: failures < MAX_FAILURES,
        })
        .await?;

        if delivered {
            return Ok(());
        }

        Err(laravel::Error::msg(format!(
            "webhook {} answered {} for {}",
            webhook.id,
            status.map_or("nothing".to_owned(), |status| status.to_string()),
            self.event
        )))
    }
}
