mod admin_create;
mod inspire;
mod plugin_install;

use laravel::schedule::{self, Schedule};

use crate::actions::plugins::{self, install};
use crate::actions::posts::publish_due_posts;
use crate::support::plugins::Frequency;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.call(publish_scheduled_posts).every_minute();
    schedule.call(install::sweep_staging).hourly();
    schedule.call(run_hourly_plugin_tasks).hourly();
    schedule.call(run_daily_plugin_tasks).daily();
}

/// Plugins' own recurring work, like reminding shoppers of the cart they left behind.
pub async fn run_hourly_plugin_tasks() -> laravel::Result<()> {
    plugins::run_schedule(Frequency::Hourly).await
}

pub async fn run_daily_plugin_tasks() -> laravel::Result<()> {
    plugins::run_schedule(Frequency::Daily).await
}

/// Promote scheduled posts whose publish time has passed.
pub async fn publish_scheduled_posts() -> laravel::Result<()> {
    publish_due_posts().await?;

    Ok(())
}
