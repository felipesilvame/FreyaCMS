use laravel::auth::policy;
use laravel::model::{BelongsToMany, Changes, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{Post, User};

#[model(hooks, route_key = "slug")]
pub struct Tag {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub posts: BelongsToMany<Post>,
}

impl Hooks for Tag {
    async fn creating(tag: &mut Draft<Self>) -> laravel::Result<()> {
        let slug = match tag.get(Tag::slug).filter(|slug| !slug.trim().is_empty()) {
            Some(slug) => slug.slug(),
            None => tag.get(Tag::name).map(|name| name.slug()).unwrap_or_default(),
        };

        tag.set(Tag::slug, slug);

        Ok(())
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        if changes.has(Tag::slug) {
            self.slug = self.slug.slug();
        }

        Ok(())
    }
}

pub struct TagPolicy;

#[policy]
impl TagPolicy {
    fn before(user: &User) -> Option<bool> {
        user.is_administrator().then_some(true)
    }

    pub fn view_any(user: &User) -> bool {
        user.is_writer()
    }

    /// Authors may coin new tags while writing, as in WordPress.
    pub fn create(user: &User) -> bool {
        user.can_publish()
    }

    pub fn update(user: &User, _tag: &Tag) -> bool {
        user.is_editor()
    }

    pub fn delete(user: &User, _tag: &Tag) -> bool {
        user.is_editor()
    }
}

#[factory(Tag)]
pub struct TagFactory;

impl TagFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Tag> {
        let name = fake.unique().word();

        create!(Tag {
            slug: name.slug(),
            name
        })
    }
}
