use app::http::handlers::admin::users;
use app::models::{Role, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn administrators_manage_users_and_roles(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let editor = User::factory().editor().create().await?;

    app.get("/admin/users").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Users/Index")
        .has_count("users.data", 2);

    app.post("/admin/users")
        .acting_as(&admin)
        .form([
            ("name", "New Author"),
            ("email", "author@example.com"),
            ("role", "author"),
            ("password", "secret-password-123"),
        ])
        .await
        .assert_redirect_to(route!(users::index)?);

    let author = User::query()
        .filter(User::email.eq("author@example.com"))
        .first()
        .await?
        .expect("user");
    assert_eq!(author.role, Role::Author);

    app.put(route!(users::update, &author)?)
        .acting_as(&admin)
        .form([
            ("name", "Promoted"),
            ("email", "author@example.com"),
            ("role", "editor"),
        ])
        .await
        .assert_redirect();
    assert_eq!(User::find_or_fail(author.id).await?.role, Role::Editor);

    app.post("/login")
        .form([("email", "author@example.com"), ("password", "secret-password-123")])
        .await
        .assert_authenticated();

    app.delete(route!(users::destroy, &author)?)
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.assert_model_missing(&author).await;

    Ok(())
}

#[laravel::test]
async fn administrators_cannot_lock_themselves_out(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;

    app.put(route!(users::update, &admin)?)
        .acting_as(&admin)
        .json(json!({ "name": &admin.name, "email": &admin.email, "role": "subscriber" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["role"]);

    app.delete(route!(users::destroy, &admin)?)
        .acting_as(&admin)
        .await
        .assert_forbidden();

    assert_eq!(User::find_or_fail(admin.id).await?.role, Role::Administrator);

    Ok(())
}

#[laravel::test]
async fn everyone_edits_their_own_profile(app: Application) -> laravel::Result<()> {
    let subscriber = User::factory().create().await?;

    app.get("/admin/profile")
        .acting_as(&subscriber)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Profile/Show");

    app.put("/admin/profile")
        .acting_as(&subscriber)
        .form([
            ("name", "Renamed"),
            ("email", subscriber.email.as_str()),
            ("bio", "Hi!"),
        ])
        .await
        .assert_redirect();
    app.assert_database_has("users", json!({ "id": subscriber.id, "name": "Renamed", "bio": "Hi!" }))
        .await;

    app.put("/admin/profile/password")
        .acting_as(&subscriber)
        .from("/admin/profile")
        .form([
            ("current_password", "wrong"),
            ("password", "new-secret-password"),
            ("password_confirmation", "new-secret-password"),
        ])
        .await
        .assert_redirect_back_with_errors(&["current_password"]);

    app.put("/admin/profile/password")
        .acting_as(&subscriber)
        .form([
            ("current_password", "password"),
            ("password", "new-secret-password"),
            ("password_confirmation", "new-secret-password"),
        ])
        .await
        .assert_redirect();

    app.post("/login")
        .form([
            ("email", subscriber.email.as_str()),
            ("password", "new-secret-password"),
        ])
        .await
        .assert_authenticated();

    Ok(())
}
