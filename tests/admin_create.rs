use app::models::{Role, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn admin_create_prompts_for_required_fields(app: Application) -> laravel::Result<()> {
    app.command("admin:create")
        .expects_question("Name", "Ada Admin")
        .expects_question("Email", "ada@example.com")
        .expects_password("Password", "secret-password")
        .await
        .assert_successful()
        .assert_error_output_contains("created.");

    let admin = User::query()
        .filter(User::email.eq("ada@example.com"))
        .first()
        .await?
        .expect("admin");

    assert_eq!(admin.name, "Ada Admin");
    assert_eq!(admin.role, Role::Administrator);
    assert!(admin.email_verified_at.is_some());

    Ok(())
}

#[laravel::test]
async fn admin_create_rejects_a_taken_email(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "taken@example.com" }).await?;

    app.command("admin:create")
        .expects_question("Name", "Ada Admin")
        .expects_question("Email", "taken@example.com")
        .await
        .assert_failed()
        .assert_error_output_contains("already exists");

    Ok(())
}
