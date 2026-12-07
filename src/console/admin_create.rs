use laravel::console::{Console, command};
use laravel::model::create;

use crate::models::{Role, User};

/// Create a new administrator user...
#[command("admin:create")]
async fn create_admin(console: &mut Console) -> laravel::Result<u8> {
    let name = console.ask("Name").required(true).await?;

    let email = console
        .ask("Email")
        .placeholder("you@example.com")
        .required(true)
        .validate(|email: &String| {
            if email.contains('@') {
                Ok(())
            } else {
                Err("Enter an email address.")
            }
        })
        .await?;

    if User::query().filter(User::email.eq(&email)).first().await?.is_some() {
        console.error(format!("A user with the email `{email}` already exists."));

        return Ok(1);
    }

    let password = console
        .password("Password")
        .required(true)
        .validate(|password: &String| {
            if password.len() >= 8 {
                Ok(())
            } else {
                Err("Use at least eight characters.")
            }
        })
        .await?;

    create!(User {
        name: &name,
        email: &email,
        role: Role::Administrator,
        email_verified_at: laravel::now(),
        password: &password,
    })
    .await?;

    console.success(format!("Administrator `{email}` created."));

    Ok(0)
}
