use app::models::{Post, User};
use app::seeders;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_default_seeder_builds_a_working_site(app: Application) -> laravel::Result<()> {
    app.seed(seeders::database).await;

    let admin = User::query()
        .filter(User::email.eq("admin@example.com"))
        .first()
        .await?
        .expect("admin");
    assert!(admin.is_administrator());
    assert!(Post::query().filter(Post::is_published()).exists().await?);

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Site/Blog")
        .has_count("posts.data", 2)
        .equals("posts.data.1.title", "Hello world!");
    app.get("/about")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Site/Post");
    app.get("/").await.assert_inertia().has_count("menus.primary", 4);

    app.post("/login")
        .form([("email", "admin@example.com"), ("password", "password")])
        .await
        .assert_authenticated_as(&admin);
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Dashboard");

    // Seeding twice must not duplicate the sample content.
    app.seed(seeders::content).await;
    assert_eq!(Post::query().filter(Post::title.eq("Hello world!")).count().await?, 1);

    Ok(())
}
