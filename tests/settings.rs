use app::models::{Post, SiteSettings, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn administrators_change_site_settings(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let editor = User::factory().editor().create().await?;
    let home = create!(Post::factory().page().published() { author: &admin }).await?;

    app.get("/admin/settings").acting_as(&editor).await.assert_forbidden();

    app.get("/admin/settings")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Settings/Show")
        .has("pages");

    app.put("/admin/settings")
        .acting_as(&admin)
        .json(json!({
            "site_title": "My Rust Blog",
            "tagline": "Fast and friendly",
            "posts_per_page": 5,
            "comments_enabled": true,
            "comment_moderation": false,
            "allow_guest_comments": true,
            "registration_enabled": false,
            "show_author": true,
            "front_page_id": home.id,
        }))
        .await
        .assert_redirect();

    let settings = SiteSettings::load().await?;
    assert_eq!(settings.site_title, "My Rust Blog");
    assert_eq!(settings.posts_per_page, 5);
    assert!(settings.comments_enabled);
    assert!(!settings.comment_moderation);
    assert_eq!(settings.front_page_id, Some(home.id));

    app.get("/")
        .await
        .assert_inertia()
        .equals("site.site_title", "My Rust Blog");

    app.put("/admin/settings")
        .acting_as(&admin)
        .json(json!({ "site_title": "", "posts_per_page": 500 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["site_title", "posts_per_page"]);

    Ok(())
}

#[laravel::test]
async fn themes_change_the_look_without_touching_content(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let editor = User::factory().editor().create().await?;
    let post = create!(Post::factory().published() { author: &editor, title: "Unchanged" }).await?;

    app.get("/admin/theme").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/theme")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Theme/Show")
        .has_count("themes", 4);

    app.put("/admin/theme")
        .acting_as(&admin)
        .form([
            ("theme", "midnight"),
            ("accent_color", "#ff8800"),
            ("font", "serif"),
            ("footer_text", "Made with Rust"),
        ])
        .await
        .assert_redirect();

    let settings = SiteSettings::load().await?;
    assert_eq!(settings.theme, "midnight");
    assert_eq!(settings.accent_color, "#ff8800");

    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_inertia()
        .equals("site.theme", "midnight")
        .equals("site.font", "serif")
        .equals("post.title", "Unchanged");

    app.put("/admin/theme")
        .acting_as(&admin)
        .from("/admin/theme")
        .form([("theme", "neon"), ("accent_color", "red"), ("font", "serif")])
        .await
        .assert_redirect_back_with_errors(&["theme", "accent_color"]);

    Ok(())
}
