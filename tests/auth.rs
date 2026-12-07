use app::models::{Role, SiteSettings, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_login_page_renders(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Login")
        .has("can_register");
}

#[laravel::test]
async fn users_can_log_in_and_land_on_the_dashboard(app: Application) -> laravel::Result<()> {
    let user = User::factory().editor().create().await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/admin")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn wrong_passwords_are_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .from("/login")
        .form([("email", user.email.as_str()), ("password", "nope")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn visitors_register_as_subscribers(app: Application) -> laravel::Result<()> {
    app.post("/register")
        .form([
            ("name", "New Reader"),
            ("email", "Reader@Example.com"),
            ("password", "secret-password-123"),
            ("password_confirmation", "secret-password-123"),
        ])
        .await
        .assert_redirect_to("/admin")
        .assert_authenticated();

    let user = User::query()
        .filter(User::email.eq("reader@example.com"))
        .first()
        .await?
        .expect("user");
    assert_eq!(user.role, Role::Subscriber);

    Ok(())
}

#[laravel::test]
async fn registration_can_be_turned_off(app: Application) -> laravel::Result<()> {
    let mut settings = SiteSettings::load().await?;
    settings.registration_enabled = false;
    settings.save().await?;

    app.get("/register").await.assert_not_found();
    app.post("/register")
        .form([
            ("name", "X"),
            ("email", "x@example.com"),
            ("password", "secret-password-123"),
            ("password_confirmation", "secret-password-123"),
        ])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn users_can_log_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/admin").await.assert_redirect_to("/login");
}
