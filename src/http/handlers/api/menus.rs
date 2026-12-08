use laravel::prelude::*;

use crate::models::{Menu, MenuItem};

/// Every menu with its items, in order. `parent_id` describes the tree.
pub async fn index() -> laravel::Result<Json<Vec<Menu>>> {
    let menus = Menu::query()
        .with(Menu::items.query(|items| items.order_by(MenuItem::sort_order)))
        .order_by(Menu::name)
        .get()
        .await?;

    Ok(Json(menus))
}
