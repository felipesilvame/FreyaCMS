//! Basic image editing for the media library: rotate, flip, crop, and scale.

use std::io::Cursor;

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scale {
    pub width: u32,
    pub height: u32,
}

/// The edits to apply, in the order a user sees them: rotate, flip, crop, then scale.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageEdit {
    pub rotate: i32,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
    pub crop: Option<Crop>,
    pub scale: Option<Scale>,
}

pub struct EditedImage {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub mime_type: &'static str,
    pub extension: &'static str,
}

#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    #[error("The file is not an image this editor can read.")]
    Unreadable(#[from] image::ImageError),
    #[error("The crop area falls outside the image.")]
    CropOutOfBounds,
    #[error("The scaled size must be between 1 and 8000 pixels on each side.")]
    BadScale,
    #[error("Rotation must be a multiple of 90 degrees.")]
    BadRotation,
}

pub const MAX_DIMENSION: u32 = 8000;

pub fn apply(bytes: &[u8], edit: &ImageEdit) -> Result<EditedImage, ImageError> {
    let format = image::guess_format(bytes)?;
    let mut img = image::load_from_memory(bytes)?;

    img = match edit.rotate.rem_euclid(360) {
        0 => img,
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        _ => return Err(ImageError::BadRotation),
    };

    if edit.flip_horizontal {
        img = img.fliph();
    }

    if edit.flip_vertical {
        img = img.flipv();
    }

    if let Some(crop) = &edit.crop {
        let fits = crop.width > 0
            && crop.height > 0
            && crop.x.checked_add(crop.width).is_some_and(|right| right <= img.width())
            && crop
                .y
                .checked_add(crop.height)
                .is_some_and(|bottom| bottom <= img.height());

        if !fits {
            return Err(ImageError::CropOutOfBounds);
        }

        img = img.crop_imm(crop.x, crop.y, crop.width, crop.height);
    }

    if let Some(scale) = &edit.scale {
        let valid = |side: u32| (1..=MAX_DIMENSION).contains(&side);

        if !valid(scale.width) || !valid(scale.height) {
            return Err(ImageError::BadScale);
        }

        img = img.resize_exact(scale.width, scale.height, FilterType::Lanczos3);
    }

    // Animated GIFs lose their frames when edited, so a still PNG is the honest output.
    let format = match format {
        ImageFormat::Jpeg => ImageFormat::Jpeg,
        ImageFormat::WebP => ImageFormat::WebP,
        _ => ImageFormat::Png,
    };

    let img = match format {
        ImageFormat::Jpeg => DynamicImage::ImageRgb8(img.to_rgb8()),
        _ => img,
    };

    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, format)?;

    let (mime_type, extension) = match format {
        ImageFormat::Jpeg => ("image/jpeg", "jpg"),
        ImageFormat::WebP => ("image/webp", "webp"),
        _ => ("image/png", "png"),
    };

    Ok(EditedImage {
        bytes: out.into_inner(),
        width: img.width(),
        height: img.height(),
        mime_type,
        extension,
    })
}

/// The pixel size of an image, or `None` when the bytes aren't an image.
pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;

    reader.into_dimensions().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let img = DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(40, 20, image::Rgba([10, 20, 30, 255])));
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn rotating_swaps_the_dimensions() {
        let edited = apply(
            &sample(),
            &ImageEdit {
                rotate: 90,
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!((edited.width, edited.height), (20, 40));
        assert_eq!(edited.mime_type, "image/png");
    }

    #[test]
    fn cropping_and_scaling_resize_the_image() {
        let edit = ImageEdit {
            crop: Some(Crop {
                x: 0,
                y: 0,
                width: 20,
                height: 10,
            }),
            scale: Some(Scale { width: 10, height: 5 }),
            ..Default::default()
        };

        let edited = apply(&sample(), &edit).unwrap();

        assert_eq!((edited.width, edited.height), (10, 5));
        assert_eq!(dimensions(&edited.bytes), Some((10, 5)));
    }

    #[test]
    fn crops_outside_the_image_are_rejected() {
        let edit = ImageEdit {
            crop: Some(Crop {
                x: 30,
                y: 0,
                width: 20,
                height: 10,
            }),
            ..Default::default()
        };

        assert!(matches!(apply(&sample(), &edit), Err(ImageError::CropOutOfBounds)));
    }
}
