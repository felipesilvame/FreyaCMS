use laravel::http::IntoResponse;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::images::{self, Crop, ImageEdit, Scale};
use crate::models::{Media, MediaPolicy, User};
use crate::support::trans;

#[laravel::input]
pub struct CropInput {
    #[validate(min_value(0))]
    pub x: u32,
    #[validate(min_value(0))]
    pub y: u32,
    #[validate(required, min_value(1))]
    pub width: u32,
    #[validate(required, min_value(1))]
    pub height: u32,
}

#[laravel::input]
pub struct ScaleInput {
    #[validate(required, min_value(1), max_value(8000))]
    pub width: u32,
    #[validate(required, min_value(1), max_value(8000))]
    pub height: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct EditImage {
    #[serde(default)]
    pub rotate: i32,
    #[serde(default)]
    pub flip_horizontal: bool,
    #[serde(default)]
    pub flip_vertical: bool,
    pub crop: Option<CropInput>,
    pub scale: Option<ScaleInput>,
}

/// Apply rotate, flip, crop, and scale to an image and replace the stored file with the result.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut media: Media,
    input: ValidRequest<EditImage>,
) -> laravel::Result<Response> {
    user.authorize(MediaPolicy::update, &media).await?;

    if !media.is_image() {
        invalid!(file => "Only images can be edited.");
    }

    let (form, request) = input.into_parts();

    let edit = ImageEdit {
        rotate: form.rotate,
        flip_horizontal: form.flip_horizontal,
        flip_vertical: form.flip_vertical,
        crop: form.crop.map(|crop| Crop {
            x: crop.x,
            y: crop.y,
            width: crop.width,
            height: crop.height,
        }),
        scale: form.scale.map(|scale| Scale {
            width: scale.width,
            height: scale.height,
        }),
    };

    let disk = storage::disk(&media.disk)?;
    let original = disk.get(&media.path).await?;

    let edited = tokio::task::spawn_blocking(move || images::apply(&original, &edit))
        .await
        .map_err(|error| laravel::Error::msg(format!("image editing failed: {error}")))?;

    let edited = match edited {
        Ok(edited) => edited,
        Err(error) => invalid!(crop => error.to_string()),
    };

    // A fresh filename means caches and open tabs never show the old pixels under the new URL.
    let directory = media.path.rsplit_once('/').map_or("media", |(dir, _)| dir).to_owned();
    let path = format!(
        "{directory}/{}.{}",
        laravel::str::random(24).to_lowercase(),
        edited.extension
    );

    disk.put(&path, edited.bytes.as_slice()).await?;
    disk.delete(&media.path).await?;

    let file_name = media
        .file_name
        .rsplit_once('.')
        .map_or(media.file_name.clone(), |(stem, _)| {
            format!("{stem}.{}", edited.extension)
        });

    update!(media {
        path,
        file_name,
        mime_type: edited.mime_type,
        size: edited.bytes.len() as u64,
        width: edited.width,
        height: edited.height,
    })
    .await?;

    if request.wants_json() {
        return Ok(Json(media).into_response());
    }

    inertia::flash("toast", trans("Image updated."))?;

    Ok(Redirect::back().into_response())
}
