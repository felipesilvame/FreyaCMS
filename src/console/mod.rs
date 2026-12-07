mod admin_create;
mod inspire;

use laravel::schedule::{self, Schedule};

use crate::actions::posts::publish_due_posts;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.call(publish_scheduled_posts).every_minute();
}

/// Promote scheduled posts whose publish time has passed.
pub async fn publish_scheduled_posts() -> laravel::Result<()> {
    publish_due_posts().await?;

    Ok(())
}
