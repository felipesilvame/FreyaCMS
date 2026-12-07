use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde_json::json;

use crate::models::{Post, User};

/// A snapshot of a post's editable content, taken before each save so it can be rolled back.
#[model]
pub struct PostRevision {
    pub id: u64,
    pub post_id: u64,
    pub user_id: Option<u64>,
    pub title: String,
    pub excerpt: Option<String>,
    pub blocks: serde_json::Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub post: BelongsTo<Post>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl PostRevision {
    pub const KEEP: u64 = 25;
}

#[factory(PostRevision)]
pub struct PostRevisionFactory;

impl PostRevisionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PostRevision> {
        let paragraph = fake.paragraph();

        create!(PostRevision {
            post: Post::factory(),
            title: fake.sentence(),
            blocks: json!([{ "id": "b1", "type": "paragraph", "html": paragraph }]),
        })
    }
}
