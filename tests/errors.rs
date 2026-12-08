use app::models::{SiteSettings, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn unknown_urls_render_the_error_page_in_the_sites_theme(app: Application) -> laravel::Result<()> {
    let mut site = SiteSettings::load().await?;
    site.theme = "midnight".into();
    site.accent_color = "#e11d48".into();
    site.save().await?;

    app.get("/no/such/page")
        .await
        .assert_not_found()
        .assert_inertia()
        .component("Error")
        .equals("error.status", 404)
        .equals("site.theme", "midnight")
        .equals("site.accent_color", "#e11d48");

    Ok(())
}

#[laravel::test]
async fn forbidden_requests_render_the_error_page(app: Application) -> laravel::Result<()> {
    let author = User::factory().author().create().await?;

    app.get("/admin/users")
        .acting_as(&author)
        .await
        .assert_forbidden()
        .assert_inertia()
        .component("Error")
        .equals("error.status", 403);

    Ok(())
}
