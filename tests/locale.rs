use app::models::{Category, SiteSettings, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn pages_default_to_english(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_see("<html lang=\"en\">")
        .assert_inertia()
        .equals("locale", "en");
}

#[laravel::test]
async fn the_browser_language_picks_the_locale(app: Application) {
    app.get("/login")
        .header("accept-language", "fr-FR,es-MX;q=0.9,en;q=0.8")
        .await
        .assert_see("<html lang=\"es\">")
        .assert_inertia()
        .equals("locale", "es");

    app.get("/login")
        .header("accept-language", "de,fr;q=0.9")
        .await
        .assert_inertia()
        .equals("locale", "en");
}

#[laravel::test]
async fn visitors_can_switch_language(app: Application) {
    let switched = app.put("/locale").from("/login").json(json!({ "locale": "es" })).await;

    switched.assert_redirect_to("/login").assert_cookie("locale", "es");

    app.get("/login")
        .with_cookies_from(&switched)
        .await
        .assert_inertia()
        .equals("locale", "es");
}

#[laravel::test]
async fn a_saved_language_outranks_the_browser_language(app: Application) {
    app.get("/login")
        .cookie("locale", "en")
        .header("accept-language", "es")
        .await
        .assert_inertia()
        .equals("locale", "en");
}

#[laravel::test]
async fn unsupported_languages_are_rejected(app: Application) {
    app.put("/locale")
        .json(json!({ "locale": "fr" }))
        .await
        .assert_unprocessable()
        .assert_cookie_missing("locale");
}

#[laravel::test]
async fn validation_errors_are_translated(app: Application) {
    app.post("/login")
        .cookie("locale", "es")
        .json(json!({ "email": "", "password": "" }))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "El campo correo electrónico es obligatorio. (y 1 error más)")
        .assert_json_path("errors.email.0", "El campo correo electrónico es obligatorio.")
        .assert_json_path("errors.password.0", "El campo contraseña es obligatorio.");

    app.post("/login")
        .json(json!({ "email": "", "password": "" }))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "The email field is required. (and 1 more error)")
        .assert_json_path("errors.email.0", "The email field is required.");
}

#[laravel::test]
async fn translated_errors_redirect_back_with_the_old_input(app: Application) {
    app.post("/login")
        .from("/login")
        .cookie("locale", "es")
        .form([("email", "not-an-email"), ("password", "secret")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_invalid_messages(&[("email", "debe ser una dirección de correo electrónico válida")])
        .assert_session_has_input("email", "not-an-email")
        .assert_session_missing_input("password");
}

#[laravel::test]
async fn failed_logins_are_explained_in_the_visitors_language(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .from("/login")
        .cookie("locale", "es")
        .form([("email", user.email.as_str()), ("password", "wrong-password")])
        .await
        .assert_invalid_messages(&[("email", "Estas credenciales no coinciden con nuestros registros.")]);

    Ok(())
}

#[laravel::test]
async fn the_apps_own_validation_messages_are_translated(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    create!(Category::factory() { slug: "rust-tips" }).await?;

    app.post("/admin/categories")
        .acting_as(&editor)
        .from("/admin/categories")
        .cookie("locale", "es")
        .form([("name", "Other"), ("slug", "rust-tips")])
        .await
        .assert_invalid_messages(&[("slug", "Ese slug ya está en uso.")]);

    Ok(())
}

#[laravel::test]
async fn tab_titles_are_translated(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    app.get("/login").cookie("locale", "es").await.assert_see(">Acceder · ");
    app.get("/login").await.assert_see(">Log in · ");

    app.get("/admin")
        .acting_as(&editor)
        .cookie("locale", "es")
        .await
        .assert_head()
        .title("Escritorio · Admin");

    let mut settings = SiteSettings::load().await?;
    settings.site_title = "Rusty Blog".to_owned();
    settings.save().await?;

    app.get("/blog?q=ferris")
        .cookie("locale", "es")
        .await
        .assert_head()
        .title("Búsqueda: ferris · Rusty Blog");

    Ok(())
}

#[laravel::test]
async fn toasts_are_translated(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    app.post("/admin/categories")
        .acting_as(&editor)
        .from("/admin/categories")
        .cookie("locale", "es")
        .form([("name", "Rust Tips")])
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Categoría añadida.");

    Ok(())
}
