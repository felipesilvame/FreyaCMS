use laravel::queue::{Queueable, job};
use serde_json::json;

use crate::actions::plugins::{self, SCHEDULE_LIMIT};
use crate::models::Plugin;

/// Run one plugin's `on_schedule` export for a frequency it asked for: `hourly` or `daily`.
#[derive(Queueable)]
pub struct RunPluginSchedule {
    pub plugin_id: u64,
    pub task: String,
}

#[job]
impl RunPluginSchedule {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(plugin) = Plugin::find(self.plugin_id).await? else {
            return Ok(());
        };

        if !plugin.enabled {
            return Ok(());
        }

        let input = json!({
            "task": self.task,
            "settings": plugin.settings,
            "plugin": plugins::context(&plugin),
        });

        plugins::call(&plugin, "on_schedule", &input, SCHEDULE_LIMIT)
            .await?
            .map_err(|error| {
                laravel::Error::msg(format!("{} failed on its {} task: {error}", plugin.slug, self.task))
            })?;

        Ok(())
    }
}
