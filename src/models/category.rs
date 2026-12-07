use laravel::auth::policy;
use laravel::model::{BelongsTo, BelongsToMany, Changes, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{Post, User};

#[model(hooks, route_key = "slug")]
pub struct Category {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub parent: BelongsTo<Option<Category>>,
    #[belongs_to_many]
    pub posts: BelongsToMany<Post>,
}

impl Hooks for Category {
    async fn creating(category: &mut Draft<Self>) -> laravel::Result<()> {
        let slug = match category.get(Category::slug).filter(|slug| !slug.trim().is_empty()) {
            Some(slug) => slug.slug(),
            None => category.get(Category::name).map(|name| name.slug()).unwrap_or_default(),
        };

        category.set(Category::slug, slug);

        Ok(())
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        if changes.has(Category::slug) {
            self.slug = self.slug.slug();
        }

        Ok(())
    }
}

pub struct CategoryPolicy;

#[policy]
impl CategoryPolicy {
    fn before(user: &User) -> Option<bool> {
        user.is_administrator().then_some(true)
    }

    pub fn view_any(user: &User) -> bool {
        user.is_writer()
    }

    pub fn create(user: &User) -> bool {
        user.is_editor()
    }

    pub fn update(user: &User, _category: &Category) -> bool {
        user.is_editor()
    }

    pub fn delete(user: &User, _category: &Category) -> bool {
        user.is_editor()
    }
}

#[factory(Category)]
pub struct CategoryFactory;

impl CategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Category> {
        let name = format!("{} {}", fake.unique().word(), fake.word());

        create!(Category {
            slug: name.slug(),
            name
        })
    }
}
