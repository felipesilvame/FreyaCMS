mod content;

use laravel::db::seeder;
use laravel::model::create;

pub use content::content;

use crate::models::{Role, User};

/// Seed the application's database with an administrator and sample content.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    User::first_or_create(
        User::email.eq("admin@example.com"),
        create!(User::factory() { name: "Site Admin", email: "admin@example.com", role: Role::Administrator }),
    )
    .await?;

    content().await?;

    Ok(())
}
