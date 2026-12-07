use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Image,
    Audio,
    Video,
    Document,
}

impl MediaKind {
    pub fn from_mime(mime: &str) -> Self {
        match mime.split('/').next().unwrap_or_default() {
            "image" => MediaKind::Image,
            "audio" => MediaKind::Audio,
            "video" => MediaKind::Video,
            _ => MediaKind::Document,
        }
    }
}

#[model(table = "media")]
pub struct Media {
    pub id: u64,
    pub user_id: Option<u64>,
    #[default]
    pub disk: String,
    pub path: String,
    pub file_name: String,
    pub mime_type: String,
    pub kind: MediaKind,
    pub size: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub title: Option<String>,
    pub alt: Option<String>,
    pub caption: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl Media {
    pub fn is_image(&self) -> bool {
        self.kind == MediaKind::Image
    }

    /// The path the public disk serves this file from.
    pub fn url(&self) -> String {
        format!("/storage/{}", self.path)
    }
}

pub struct MediaPolicy;

#[policy]
impl MediaPolicy {
    fn before(user: &User) -> Option<bool> {
        user.is_administrator().then_some(true)
    }

    pub fn view_any(user: &User) -> bool {
        user.is_writer()
    }

    /// Contributors can't upload files, matching WordPress's defaults.
    pub fn create(user: &User) -> bool {
        user.can_publish()
    }

    pub fn update(user: &User, media: &Media) -> bool {
        user.is_editor() || media.user_id == Some(user.id)
    }

    pub fn delete(user: &User, media: &Media) -> bool {
        Self::update(user, media)
    }
}

#[factory(Media)]
pub struct MediaFactory;

impl MediaFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Media> {
        let name = fake.unique().slug();

        create!(Media {
            user: User::factory().author(),
            disk: "public",
            path: format!("media/{name}.png"),
            file_name: format!("{name}.png"),
            mime_type: "image/png",
            kind: MediaKind::Image,
            size: 1024u64,
            width: 640u32,
            height: 480u32,
            alt: fake.sentence(),
        })
    }

    pub fn document(self) -> Self {
        self.state(|media, fake| {
            let name = fake.unique().slug();
            media
                .path(format!("media/{name}.pdf"))
                .file_name(format!("{name}.pdf"))
                .mime_type("application/pdf")
                .kind(MediaKind::Document)
                .width(None::<u32>)
                .height(None::<u32>)
        })
    }
}
