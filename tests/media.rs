use app::http::handlers::admin::media;
use app::models::{Media, MediaKind, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn authors_upload_images_into_the_library(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let author = User::factory().author().create().await?;

    app.post("/admin/media")
        .acting_as(&author)
        .attach("file", Attachment::fake_image("Holiday Photo.png", 640, 480))
        .form([("alt", "A beach")])
        .await
        .assert_redirect();

    let media = Media::query().first().await?.expect("media");
    assert_eq!(media.kind, MediaKind::Image);
    assert_eq!(media.mime_type, "image/png");
    assert_eq!((media.width, media.height), (Some(640), Some(480)));
    assert_eq!(media.file_name, "Holiday Photo.png");
    assert_eq!(media.title.as_deref(), Some("Holiday Photo"));
    assert_eq!(media.alt.as_deref(), Some("A beach"));
    assert_eq!(media.user_id, Some(author.id));
    assert!(media.path.starts_with("media/"));
    disk.assert_exists(&media.path).await;

    Ok(())
}

#[laravel::test]
async fn the_editor_gets_json_back_from_an_upload(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let author = User::factory().author().create().await?;

    let response = app
        .post("/admin/media")
        .acting_as(&author)
        .header("accept", "application/json")
        .attach("file", Attachment::fake_image("inline.png", 10, 10))
        .await;

    response.assert_ok();
    assert_eq!(response.json()["kind"], "image");
    assert!(response.json()["path"].as_str().unwrap().ends_with(".png"));

    Ok(())
}

#[laravel::test]
async fn contributors_cannot_upload_and_unknown_types_are_refused(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let contributor = User::factory().contributor().create().await?;
    let author = User::factory().author().create().await?;

    app.post("/admin/media")
        .acting_as(&contributor)
        .attach("file", Attachment::fake_image("x.png", 10, 10))
        .await
        .assert_forbidden();

    app.post("/admin/media")
        .acting_as(&author)
        .from("/admin/media")
        .attach("file", Attachment::fake("virus.exe", 12))
        .await
        .assert_redirect_back_with_errors(&["file"]);

    app.assert_database_empty("media").await;

    Ok(())
}

#[laravel::test]
async fn owners_and_editors_edit_details_and_delete_files(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let owner = User::factory().author().create().await?;
    let other = User::factory().author().create().await?;
    let editor = User::factory().editor().create().await?;
    let media = create!(Media::factory() { user: &owner, path: "media/photo.png" }).await?;
    disk.put("media/photo.png", b"png".as_slice()).await?;

    app.put(route!(media::update, &media)?)
        .acting_as(&other)
        .form([("alt", "Hacked")])
        .await
        .assert_forbidden();
    app.put(route!(media::update, &media)?)
        .acting_as(&owner)
        .form([("alt", "Sunset"), ("caption", "Golden hour")])
        .await
        .assert_redirect();
    app.assert_database_has(
        "media",
        json!({ "id": media.id, "alt": "Sunset", "caption": "Golden hour" }),
    )
    .await;

    app.delete(route!(media::destroy, &media)?)
        .acting_as(&editor)
        .await
        .assert_redirect();
    app.assert_model_missing(&media).await;
    disk.assert_missing("media/photo.png").await;

    Ok(())
}

#[laravel::test]
async fn images_can_be_rotated_cropped_and_scaled(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let author = User::factory().author().create().await?;

    app.post("/admin/media")
        .acting_as(&author)
        .attach("file", Attachment::fake_image("photo.png", 40, 20))
        .await
        .assert_redirect();

    let media = Media::query().first().await?.expect("media");
    let original_path = media.path.clone();

    app.post(route!(media::edits::store, &media)?)
        .acting_as(&author)
        .json(json!({ "rotate": 90, "scale": { "width": 10, "height": 20 } }))
        .await
        .assert_ok();

    let media = Media::find_or_fail(media.id).await?;
    assert_eq!((media.width, media.height), (Some(10), Some(20)));
    assert_ne!(media.path, original_path);
    disk.assert_exists(&media.path).await;
    disk.assert_missing(&original_path).await;

    app.post(route!(media::edits::store, &media)?)
        .acting_as(&author)
        .json(json!({ "crop": { "x": 5, "y": 0, "width": 20, "height": 5 } }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["crop"]);

    Ok(())
}

#[laravel::test]
async fn the_library_filters_by_kind(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    Media::factory().count(2).for_(Media::user, &editor).create().await?;
    Media::factory().document().for_(Media::user, &editor).create().await?;

    app.get("/admin/media")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Media/Index")
        .has_count("media.data", 3);
    app.get("/admin/media?kind=document")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("media.data", 1);

    Ok(())
}
