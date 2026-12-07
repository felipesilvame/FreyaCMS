use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Category, CategoryPolicy, User};
use crate::support::trans;

#[laravel::input(fills = Category)]
#[validate(authenticated)]
pub struct CategoryInput {
    #[validate(required, max_length(100))]
    pub name: String,
    #[fill(skip)]
    #[validate(max_length(100))]
    pub slug: Option<String>,
    #[validate(max_length(1000))]
    pub description: Option<String>,
    #[validate(exists(Category::id))]
    pub parent_id: Option<u64>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(CategoryPolicy::view_any, ()).await?;

    let categories = Category::query()
        .with_count(Category::posts)
        .order_by(Category::name)
        .get()
        .await?;

    Ok(inertia::render(
        "Admin/Categories/Index",
        props! {
            categories,
            can_manage => user.can(CategoryPolicy::create, ()).await?,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<CategoryInput>,
) -> laravel::Result<Redirect> {
    user.authorize(CategoryPolicy::create, ()).await?;

    let slug = slug_for(&input, None).await?;

    create!(Category { slug, ..&input }).await?;

    inertia::flash("toast", trans("Category added."))?;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut category: Category,
    Valid(input): Valid<CategoryInput>,
) -> laravel::Result<Redirect> {
    user.authorize(CategoryPolicy::update, &category).await?;

    if input.parent_id == Some(category.id) {
        invalid!(parent_id => "A category can't be its own parent.");
    }

    let slug = slug_for(&input, Some(category.id)).await?;

    update!(category { slug, ..&input }).await?;

    inertia::flash("toast", trans("Category updated."))?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, category: Category) -> laravel::Result<Redirect> {
    user.authorize(CategoryPolicy::delete, &category).await?;

    category.delete().await?;

    inertia::flash("toast", trans("Category deleted."))?;

    Ok(Redirect::back())
}

async fn slug_for(input: &CategoryInput, ignore: Option<u64>) -> laravel::Result<String> {
    let slug = input.slug.as_deref().unwrap_or(&input.name).slug();

    if slug.is_empty() {
        invalid!(slug => "The slug must contain letters or numbers.");
    }

    let taken = Category::query()
        .filter(Category::slug.eq(&slug))
        .filter(ignore.map(|id| Category::id.ne(id)))
        .exists()
        .await?;

    if taken {
        invalid!(slug => "That slug is already in use.");
    }

    Ok(slug)
}
