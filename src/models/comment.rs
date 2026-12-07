use laravel::auth::policy;
use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Post, User};

/// Moderation states: `pending` is WordPress's "hold".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CommentStatus {
    Pending,
    Approved,
    Spam,
    Trash,
}

#[model]
pub struct Comment {
    pub id: u64,
    pub post_id: u64,
    pub user_id: Option<u64>,
    pub parent_id: Option<u64>,
    pub author_name: String,
    pub author_email: Option<String>,
    pub author_url: Option<String>,
    pub body: String,
    #[default]
    pub status: CommentStatus,
    pub ip_address: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub post: BelongsTo<Post>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub parent: BelongsTo<Option<Comment>>,
    #[has_many(foreign_key = "parent_id")]
    pub replies: HasMany<Comment>,
}

impl Comment {
    pub fn is_approved() -> Condition {
        Comment::status.eq(CommentStatus::Approved)
    }
}

pub struct CommentPolicy;

#[policy]
impl CommentPolicy {
    fn before(user: &User) -> Option<bool> {
        user.is_administrator().then_some(true)
    }

    pub fn view_any(user: &User) -> bool {
        user.is_editor()
    }

    pub fn moderate(user: &User, _comment: &Comment) -> bool {
        user.is_editor()
    }

    pub fn delete(user: &User, _comment: &Comment) -> bool {
        user.is_editor()
    }
}

#[factory(Comment)]
pub struct CommentFactory;

impl CommentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Comment> {
        create!(Comment {
            post: Post::factory().published(),
            author_name: fake.name(),
            author_email: fake.unique().email(),
            body: fake.paragraph(),
            status: CommentStatus::Pending,
        })
    }

    pub fn approved(self) -> Self {
        self.state(|comment, _| comment.status(CommentStatus::Approved))
    }

    pub fn spam(self) -> Self {
        self.state(|comment, _| comment.status(CommentStatus::Spam))
    }
}
