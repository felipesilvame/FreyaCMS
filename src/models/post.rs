use laravel::auth::policy;
use laravel::db::Condition;
use laravel::model::{
    BelongsTo, BelongsToMany, Changes, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model,
};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::models::{Category, Comment, Media, PostRevision, Tag, User};

/// Posts are time-ordered blog entries; pages are static content such as About or Contact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PostKind {
    Post,
    Page,
}

impl PostKind {
    pub fn label(self) -> &'static str {
        match self {
            PostKind::Post => "post",
            PostKind::Page => "page",
        }
    }
}

/// The editorial state machine: draft → pending → scheduled → published, with trash as a holding bin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PostStatus {
    Draft,
    Pending,
    Scheduled,
    Published,
    Trash,
}

/// How wide a page's content runs: a readable column, a wider one for side-by-side layouts, or the full window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ContentWidth {
    #[default]
    Normal,
    Wide,
    Full,
}

#[model(hooks)]
pub struct Post {
    pub id: u64,
    pub author_id: u64,
    pub featured_media_id: Option<u64>,
    #[default]
    pub kind: PostKind,
    #[default]
    pub status: PostStatus,
    pub title: String,
    pub slug: String,
    pub excerpt: Option<String>,
    pub blocks: serde_json::Value,
    #[default]
    pub show_header: bool,
    #[default]
    pub show_navigation: bool,
    #[default]
    pub show_footer: bool,
    #[default]
    pub show_title: bool,
    #[default]
    pub content_width: ContentWidth,
    #[default]
    pub is_template: bool,
    pub template_id: Option<u64>,
    pub meta_title: Option<String>,
    pub meta_description: Option<String>,
    #[default]
    pub comments_enabled: bool,
    #[default]
    pub menu_order: i32,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub author: BelongsTo<User>,
    #[belongs_to]
    pub featured_media: BelongsTo<Option<Media>>,
    #[belongs_to]
    pub template: BelongsTo<Option<Post>>,
    #[belongs_to_many]
    pub categories: BelongsToMany<Category>,
    #[belongs_to_many]
    pub tags: BelongsToMany<Tag>,
    #[has_many]
    pub comments: HasMany<Comment>,
    #[has_many]
    pub revisions: HasMany<PostRevision>,
}

impl Post {
    pub fn of_kind(kind: PostKind) -> Condition {
        Post::kind.eq(kind)
    }

    /// Published content whose publish time has arrived. Templates only show through the content that uses them.
    pub fn is_published() -> Condition {
        Post::status.eq(PostStatus::Published) & Post::published_at.is_past() & Post::is_template.eq(false)
    }

    pub fn is_live(&self) -> bool {
        !self.is_template
            && self.status == PostStatus::Published
            && self.published_at.is_some_and(|published_at| published_at.is_past())
    }

    /// Pages that posts and pages may inherit from.
    pub fn is_usable_template() -> Condition {
        Post::of_kind(PostKind::Page) & Post::is_template.eq(true) & Post::status.ne(PostStatus::Trash)
    }

    pub fn by(user: &User) -> Condition {
        Post::author_id.eq(user.id)
    }

    pub fn is_page(&self) -> bool {
        self.kind == PostKind::Page
    }
}

impl Hooks for Post {
    async fn creating(post: &mut Draft<Self>) -> laravel::Result<()> {
        let slug = match post.get(Post::slug).filter(|slug| !slug.trim().is_empty()) {
            Some(slug) => slug.slug(),
            None => post.get(Post::title).map(|title| title.slug()).unwrap_or_default(),
        };

        post.set(Post::slug, fallback_slug(slug));

        Ok(())
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        if changes.has(Post::slug) {
            self.slug = fallback_slug(self.slug.slug());
        }

        Ok(())
    }
}

/// A title made only of punctuation slugs to nothing, which would break the post's URL.
fn fallback_slug(slug: String) -> String {
    if slug.is_empty() {
        format!("untitled-{}", laravel::now().timestamp().as_second())
    } else {
        slug
    }
}

pub struct PostPolicy;

#[policy]
impl PostPolicy {
    fn before(user: &User) -> Option<bool> {
        user.is_administrator().then_some(true)
    }

    pub fn view_any(user: &User) -> bool {
        user.is_writer()
    }

    pub fn view(user: &User, post: &Post) -> bool {
        user.is_editor() || Self::owns(user, post)
    }

    pub fn create(user: &User) -> bool {
        user.is_writer()
    }

    pub fn create_page(user: &User) -> bool {
        user.is_editor()
    }

    pub fn update(user: &User, post: &Post) -> bool {
        if user.is_editor() {
            return true;
        }

        if post.is_page() || !Self::owns(user, post) {
            return false;
        }

        user.can_publish() || !post.is_live()
    }

    pub fn delete(user: &User, post: &Post) -> bool {
        Self::update(user, post)
    }

    /// Contributors may only submit for review; authors publish their own posts.
    pub fn publish(user: &User, post: &Post) -> bool {
        user.is_editor() || (user.can_publish() && !post.is_page() && Self::owns(user, post))
    }
}

impl PostPolicy {
    fn owns(user: &User, post: &Post) -> bool {
        user.id == post.author_id
    }
}

#[factory(Post)]
pub struct PostFactory;

impl PostFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Post> {
        let paragraph = fake.paragraph();

        create!(Post {
            author: User::factory().author(),
            kind: PostKind::Post,
            status: PostStatus::Draft,
            title: fake.sentence(),
            excerpt: fake.sentence(),
            blocks: json!([{ "id": "b1", "type": "paragraph", "html": paragraph }]),
        })
    }

    pub fn page(self) -> Self {
        self.state(|post, _| post.kind(PostKind::Page))
    }

    pub fn template(self) -> Self {
        self.state(|post, _| post.kind(PostKind::Page).is_template(true))
    }

    pub fn published(self) -> Self {
        self.state(|post, _| {
            post.status(PostStatus::Published)
                .published_at(laravel::now().minus(1.hour()))
        })
    }

    pub fn scheduled(self) -> Self {
        self.state(|post, _| {
            post.status(PostStatus::Scheduled)
                .published_at(laravel::now().plus(1.day()))
        })
    }

    pub fn pending(self) -> Self {
        self.state(|post, _| post.status(PostStatus::Pending))
    }

    pub fn trashed(self) -> Self {
        self.state(|post, _| post.status(PostStatus::Trash))
    }
}
