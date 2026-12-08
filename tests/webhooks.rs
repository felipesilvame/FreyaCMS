use app::actions::webhooks;
use app::models::{User, Webhook};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn only_administrators_manage_webhooks(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let editor = User::factory().editor().create().await?;
    let hook =
        json!({ "name": "Chat", "url": "https://chat.example.com/in", "events": ["post.published"], "enabled": true });

    app.get("/admin/webhooks").await.assert_redirect_to("/login");
    app.get("/admin/webhooks").acting_as(&editor).await.assert_forbidden();
    app.post("/admin/webhooks")
        .acting_as(&editor)
        .json(hook.clone())
        .await
        .assert_forbidden();

    app.post("/admin/webhooks")
        .acting_as(&admin)
        .json(hook)
        .await
        .assert_redirect();
    app.post("/admin/webhooks")
        .acting_as(&admin)
        .json(json!({ "name": "Nothing", "url": "https://chat.example.com/in", "events": [] }))
        .await
        .assert_invalid(&["events"]);

    let webhook = Webhook::query().first().await?.expect("a webhook");
    assert_eq!(webhook.secret.len(), 40);

    app.get("/admin/webhooks")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Webhooks/Index")
        .equals("webhooks.0.name", "Chat")
        .equals("webhooks.0.secret", &webhook.secret)
        .contains("events", "user.registered");

    app.put(format!("/admin/webhooks/{}", webhook.id))
        .acting_as(&admin)
        .json(json!({ "name": "Chat room", "url": "https://chat.example.com/in", "events": ["*"], "enabled": false }))
        .await
        .assert_redirect();
    let webhook = Webhook::find_or_fail(webhook.id).await?;
    assert_eq!((webhook.name.as_str(), webhook.enabled), ("Chat room", false));

    app.delete(format!("/admin/webhooks/{}", webhook.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(Webhook::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn site_events_are_delivered_signed_to_the_webhooks_that_listen(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let listening = create!(Webhook {
        name: "CRM",
        url: "https://crm.example.com/hook",
        secret: "top-secret",
        events: json!(["user.*"]),
        enabled: true,
    })
    .await?;
    for (name, events, enabled) in [
        ("Other events", json!(["post.published"]), true),
        ("Turned off", json!(["*"]), false),
    ] {
        create!(Webhook {
            name,
            url: "https://elsewhere.example.com/hook",
            secret: "another-secret",
            events,
            enabled,
        })
        .await?;
    }

    app.post("/register")
        .form([
            ("name", "New Reader"),
            ("email", "reader@example.com"),
            ("password", "secret-password-123"),
            ("password_confirmation", "secret-password-123"),
        ])
        .await
        .assert_redirect();

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        let body = String::from_utf8_lossy(request.body()).into_owned();

        request.url() == "https://crm.example.com/hook"
            && request.header("x-freya-event") == Some("user.registered")
            && request.header("x-freya-signature") == Some(webhooks::signature("top-secret", &body).as_str())
            && body.contains(r#""name":"New Reader""#)
            && !body.contains("reader@example.com")
    });

    let delivered = Webhook::find_or_fail(listening.id).await?;
    assert_eq!((delivered.last_status, delivered.failures), (Some(200), 0));

    Ok(())
}

#[laravel::test]
async fn signatures_depend_on_the_secret_and_the_body(_app: Application) {
    let signature = webhooks::signature("key", "The quick brown fox jumps over the lazy dog");

    assert_eq!(
        signature,
        "sha256=f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
    );
    assert_ne!(
        signature,
        webhooks::signature("other", "The quick brown fox jumps over the lazy dog")
    );
}
