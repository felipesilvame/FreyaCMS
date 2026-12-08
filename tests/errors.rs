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

#[laravel::test]
async fn error_pages_show_the_site_frame_chosen_for_their_class(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;

    app.get("/no/such/page")
        .await
        .assert_inertia()
        .equals("site.error_pages.client.show_header", true)
        .equals("site.error_pages.server.show_footer", true);

    app.put("/admin/theme")
        .acting_as(&admin)
        .json(json!({
            "theme": "classic",
            "accent_color": "#2563eb",
            "font": "sans",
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
