use app::models::{SiteSettings, User};
use app::support::design::Design;
use laravel::testing::prelude::*;

#[laravel::test]
async fn unknown_urls_render_the_error_page_in_the_sites_theme(app: Application) -> laravel::Result<()> {
    let mut accented = Design::default();
    accented.colors.accent = Some("#e11d48".into());

    let mut site = SiteSettings::load().await?;
    site.theme = "midnight".into();
    site.customizations.insert("midnight".into(), accented);
    site.save().await?;

    app.get("/no/such/page")
        .await
        .assert_not_found()
        .assert_inertia()
        .component("Error")
        .equals("error.status", 404)
        .equals("theme.theme", "midnight")
        .equals("theme.colors.background", "#0f172a")
        .equals("theme.colors.accent", "#e11d48");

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

#[laravel::test]
async fn error_pages_show_the_site_frame_chosen_for_their_class(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;

    app.get("/no/such/page")
        .await
        .assert_inertia()
        .equals("site.error_pages.client.show_header", true)
        .equals("site.error_pages.server.show_footer", true);

    app.put("/admin/appearance")
        .acting_as(&admin)
        .json(json!({
            "error_pages": {
                "client": { "show_header": true, "show_navigation": false, "show_footer": true },
                "server": { "show_header": false, "show_navigation": false, "show_footer": false },
            },
        }))
        .await
        .assert_redirect();

    let error_pages = SiteSettings::load().await?.error_pages;
    assert!(error_pages.client.show_header && !error_pages.client.show_navigation);
    assert!(!error_pages.server.show_header && !error_pages.server.show_footer);

    app.get("/no/such/page")
        .await
        .assert_not_found()
        .assert_inertia()
        .equals("site.error_pages.client.show_navigation", false)
        .equals("site.error_pages.server.show_header", false);

    Ok(())
}
