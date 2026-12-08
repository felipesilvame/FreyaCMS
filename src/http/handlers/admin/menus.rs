use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::{blocks, plugins};
use crate::models::{Category, Menu, MenuItem, MenuLocation, MenuPolicy, Post, PostStatus, User};
use crate::support::trans;

#[laravel::input(fills = Menu)]
#[validate(authenticated)]
pub struct StoreMenu {
    #[validate(required, max_length(100))]
    pub name: String,
    pub location: Option<MenuLocation>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateMenu {
    #[validate(required, max_length(100))]
    pub name: String,
    pub location: Option<MenuLocation>,
    #[serde(default)]
    #[validate(max_items(200))]
    pub items: Vec<MenuItemInput>,
}

/// Items arrive as a flat list; `key` and `parent_key` are client-side ids that describe the tree.
#[laravel::input]
pub struct MenuItemInput {
    #[validate(required, max_length(64))]
    pub key: String,
    #[validate(max_length(64))]
    pub parent_key: Option<String>,
    #[validate(required, max_length(100))]
    pub label: String,
    #[validate(max_length(2000))]
    pub url: Option<String>,
    #[validate(exists(Post::id))]
    pub post_id: Option<u64>,
    #[serde(default)]
    pub opens_in_new_tab: bool,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(MenuPolicy::view_any, ()).await?;

    let menus = Menu::query()
        .with(Menu::items.query(|items| items.order_by(MenuItem::sort_order)))
        .order_by(Menu::name)
        .get()
        .await?;

    let pages = Post::query()
        .filter(Post::status.ne(PostStatus::Trash) & Post::is_template.eq(false))
        .order_by(Post::kind)
        .order_by(Post::title)
        .get()
        .await?
        .into_iter()
        .map(|post| json!({ "id": post.id, "title": post.title, "kind": post.kind, "slug": post.slug }))
        .collect::<Vec<_>>();

    let categories = Category::query().order_by(Category::name).get().await?;

    Ok(inertia::render(
        "Admin/Menus/Index",
        props! {
            menus,
            pages,
            categories,
            plugin_links => plugins::menu_links().await?,
            locations => MenuLocation::ALL,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<StoreMenu>,
) -> laravel::Result<Redirect> {
    user.authorize(MenuPolicy::create, ()).await?;

    if let Some(location) = input.location {
        release_location(location, None).await?;
    }

    create!(Menu { ..input }).await?;

    inertia::flash("toast", trans("Menu created."))?;

    Ok(Redirect::back())
}

/// Save the menu's name, location, and its whole item tree in one go.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut menu: Menu,
    Valid(input): Valid<UpdateMenu>,
) -> laravel::Result<Redirect> {
    user.authorize(MenuPolicy::update, &menu).await?;

    for (index, item) in input.items.iter().enumerate() {
        if item.post_id.is_none() && item.url.as_deref().is_none_or(|url| blocks::safe_url(url).is_empty()) {
            invalid!(format!("items.{index}.url") => "Enter a link or choose a page.");
        }
    }

    if let Some(location) = input.location {
        release_location(location, Some(menu.id)).await?;
    }

    update!(menu {
        name: &input.name,
        location: input.location
    })
    .await?;

    MenuItem::query().filter(MenuItem::menu_id.eq(menu.id)).delete().await?;

    let mut ids: HashMap<&str, u64> = HashMap::new();

    for (index, item) in input.items.iter().enumerate() {
        let parent_id = item.parent_key.as_deref().and_then(|key| ids.get(key).copied());

        let created = create!(MenuItem {
            menu: &menu,
            parent_id,
            post_id: item.post_id,
            label: &item.label,
            url: item.url.as_deref().map(blocks::safe_url).filter(|url| !url.is_empty()),
            opens_in_new_tab: item.opens_in_new_tab,
            sort_order: index as i32,
        })
        .await?;

        ids.insert(&item.key, created.id);
    }

    inertia::flash("toast", trans("Menu saved."))?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, menu: Menu) -> laravel::Result<Redirect> {
    user.authorize(MenuPolicy::delete, &menu).await?;

    menu.delete().await?;

    inertia::flash("toast", trans("Menu deleted."))?;

    Ok(Redirect::back())
}

/// Only one menu may occupy a location, so taking it clears the previous occupant.
async fn release_location(location: MenuLocation, keep: Option<u64>) -> laravel::Result<()> {
    let occupied = Menu::query()
        .filter(Menu::location.eq(location))
        .filter(keep.map(|id| Menu::id.ne(id)));

    update!(occupied {
        location: None::<MenuLocation>
    })
    .await?;

    Ok(())
}
