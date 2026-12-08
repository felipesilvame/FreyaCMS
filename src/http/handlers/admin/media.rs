pub mod edits;

use laravel::http::{IntoResponse, UploadedFile};
use laravel::inertia::{self, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;
use serde_json::json;

use crate::actions::{images, plugins};
use crate::models::{Media, MediaKind, MediaPolicy, User};
use crate::support::plugins::PluginEvent;
use crate::support::trans;

#[laravel::query]
#[derive(Serialize)]
pub struct MediaFilters {
    pub kind: Option<MediaKind>,
    #[default]
    #[validate(max_length(100))]
    pub q: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UploadMedia {
    #[validate(required, max_kilobytes(20480))]
    pub file: UploadedFile,
    #[validate(max_length(255))]
    pub title: Option<String>,
    #[validate(max_length(255))]
    pub alt: Option<String>,
}

#[laravel::input(fills = Media)]
#[validate(authenticated)]
pub struct MediaDetails {
    #[validate(max_length(255))]
    pub title: Option<String>,
    #[validate(max_length(255))]
    pub alt: Option<String>,
    #[validate(max_length(1000))]
    pub caption: Option<String>,
}

/// The file types the library accepts, by the MIME type Laravel sniffs from the contents.
const ALLOWED_TYPES: [&str; 20] = [
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/bmp",
    "audio/mpeg",
    "audio/wav",
    "audio/x-wav",
    "audio/ogg",
    "audio/flac",
    "video/mp4",
    "video/webm",
    "video/quicktime",
    "application/pdf",
    "application/zip",
    "application/msword",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.ms-excel",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
];

/// Plain-text formats carry no signature, so they're recognized by extension instead.
const TEXT_EXTENSIONS: [&str; 4] = ["txt", "csv", "md", "json"];

/// The library screen, or the raw paginator as JSON for the editor's media picker.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<MediaFilters>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(MediaPolicy::view_any, ()).await?;

    let query = filters.q.trim();

    let media = Media::query()
        .filter(filters.kind.map(|kind| Media::kind.eq(kind)))
        .filter(
            (!query.is_empty())
                .then(|| Media::file_name.contains(query) | Media::title.contains(query) | Media::alt.contains(query)),
        )
        .with(Media::user)
        .order_by(Media::created_at.desc())
        .paginate(40)
        .await?
        .with_query_string();

    if request.wants_json() {
        return Ok(Json(media).into_response());
    }

    Ok(inertia::render(
        "Admin/Media/Index",
        props! {
            media,
            filters,
            can_upload => user.can(MediaPolicy::create, ()).await?,
        },
    )
    .into_response())
}

/// Store one upload. The editor's media picker sends JSON requests and gets the new file back as JSON.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<UploadMedia>,
) -> laravel::Result<Response> {
    user.authorize(MediaPolicy::create, ()).await?;

    let (form, request) = input.into_parts();
    let (mime_type, extension) = detect_type(&form.file)?;
    let kind = MediaKind::from_mime(&mime_type);

    let directory = format!("media/{}", laravel::now().format("%Y/%m"));
    let name = format!("{}.{extension}", laravel::str::random(24).to_lowercase());
    let bytes = form.file.bytes().await?;
    let (width, height) = match kind {
        MediaKind::Image => images::dimensions(&bytes).map_or((None, None), |(w, h)| (Some(w), Some(h))),
        _ => (None, None),
    };

    let path = form.file.store_as(&directory, &name).disk("public").await?;
    let file_name = sanitize_file_name(form.file.client_name(), &extension);

    let media = create!(Media {
        user: &user,
        disk: "public",
        path,
        file_name: &file_name,
        mime_type,
        kind,
        size: bytes.len() as u64,
        width,
        height,
        title: form.title.clone().or_else(|| Some(
            file_name
                .rsplit_once('.')
                .map_or(file_name.clone(), |(stem, _)| stem.to_owned())
        )),
        alt: form.alt,
    })
    .await?;

    let payload = json!({
        "id": media.id,
        "kind": media.kind,
        "mime_type": media.mime_type,
        "file_name": media.file_name,
        "url": laravel::url::to(&media.url()),
    });
    plugins::announce(PluginEvent::MediaUploaded, payload).await;

    if request.wants_json() {
        return Ok(Json(media).into_response());
    }

    inertia::flash("toast", trans("File uploaded."))?;

    Ok(Redirect::back().into_response())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut media: Media,
    Valid(input): Valid<MediaDetails>,
) -> laravel::Result<Redirect> {
    user.authorize(MediaPolicy::update, &media).await?;

    update!(media { ..input }).await?;

    inertia::flash("toast", trans("Details saved."))?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, media: Media) -> laravel::Result<Redirect> {
    user.authorize(MediaPolicy::delete, &media).await?;

    storage::disk(&media.disk)?.delete(&media.path).await?;
    media.delete().await?;

    inertia::flash("toast", trans("File deleted."))?;

    Ok(Redirect::back())
}

fn detect_type(file: &UploadedFile) -> laravel::Result<(String, String)> {
    if let Some(mime) = file.content_type()
        && ALLOWED_TYPES.contains(&mime)
    {
        let extension = file.extension().unwrap_or("bin").to_owned();

        return Ok((mime.to_owned(), extension));
    }

    let client_extension = file
        .client_name()
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());

    if file.content_type().is_none()
        && let Some(extension) = client_extension.filter(|ext| TEXT_EXTENSIONS.contains(&ext.as_str()))
    {
        return Ok(("text/plain".to_owned(), extension));
    }

    invalid!(file => "That file type isn't allowed. Upload an image, audio, video, PDF, Office document, text file, or ZIP.")
}

/// Keep the user's filename for display only, so no path or control character ever reaches a disk.
fn sanitize_file_name(name: &str, extension: &str) -> String {
    let stem = name
        .rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
        .take(120)
        .collect::<String>()
        .trim()
        .to_owned();

    let stem = if stem.is_empty() { "file".to_owned() } else { stem };

    format!("{stem}.{extension}")
}
