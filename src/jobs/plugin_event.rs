use laravel::queue::{Queueable, job};
use serde_json::{Value, json};

use crate::actions::plugins::{self, EVENT_LIMIT};
use crate::models::Plugin;

/// Hand a site event to one plugin's `on_event` export, off the request that caused it.
#[derive(Queueable)]
pub struct RunPluginEvent {
    pub plugin_id: u64,
    pub event: String,
    pub payload: Value,
}

#[job(tries = 3, backoff = [30.seconds(), 5.minutes()])]
impl RunPluginEvent {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(plugin) = Plugin::find(self.plugin_id).await? else {
            return Ok(());
        };

        if !plugin.enabled || !plugin.manifest.subscribes_to(&self.event) {
            return Ok(());
        }

        let input = json!({
            "event": self.event,
            "payload": self.payload,
            "settings": plugin.settings,
            "plugin": plugins::context(&plugin),
        });

        plugins::call(&plugin, "on_event", &input, EVENT_LIMIT)
            .await?
            .map_err(|error| laravel::Error::msg(format!("{} failed on {}: {error}", plugin.slug, self.event)))?;

        Ok(())
    }
}
