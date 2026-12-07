use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Tag, TagPolicy, User};
use crate::support::trans;

#[laravel::input(fills = Tag)]
#[validate(authenticated)]
pub struct TagInput {
    #[validate(required, max_length(50))]
    pub name: String,
    #[fill(skip)]
    #[validate(max_length(50))]
    pub slug: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(TagPolicy::view_any, ()).await?;

    let tags = Tag::query().with_count(Tag::posts).order_by(Tag::name).get().await?;

    Ok(inertia::render(
        "Admin/Tags/Index",
        props! {
            tags,
            can_manage => user.is_editor(),
            can_create => user.can(TagPolicy::create, ()).await?,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<TagInput>,
) -> laravel::Result<Redirect> {
    user.authorize(TagPolicy::create, ()).await?;

    let slug = slug_for(&input, None).await?;

    create!(Tag { slug, ..&input }).await?;

    inertia::flash("toast", trans("Tag added."))?;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut tag: Tag,
    Valid(input): Valid<TagInput>,
) -> laravel::Result<Redirect> {
    user.authorize(TagPolicy::update, &tag).await?;

    let slug = slug_for(&input, Some(tag.id)).await?;

    update!(tag { slug, ..&input }).await?;

    inertia::flash("toast", trans("Tag updated."))?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, tag: Tag) -> laravel::Result<Redirect> {
    user.authorize(TagPolicy::delete, &tag).await?;

    tag.delete().await?;

    inertia::flash("toast", trans("Tag deleted."))?;

    Ok(Redirect::back())
}

async fn slug_for(input: &TagInput, ignore: Option<u64>) -> laravel::Result<String> {
    let slug = input.slug.as_deref().unwrap_or(&input.name).slug();

    if slug.is_empty() {
        invalid!(slug => "The slug must contain letters or numbers.");
    }

    let taken = Tag::query()
        .filter(Tag::slug.eq(&slug))
        .filter(ignore.map(|id| Tag::id.ne(id)))
        .exists()
        .await?;

    if taken {
        invalid!(slug => "That slug is already in use.");
    }

    Ok(slug)
}
