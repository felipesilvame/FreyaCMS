//! Navigation menus as nested trees, with each item's URL resolved from the page or post it links to.

use std::collections::HashMap;

use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::models::{Menu, MenuItem, MenuLocation, PostKind};

#[derive(Clone, Debug, Serialize)]
pub struct MenuNode {
    pub id: u64,
    pub label: String,
    pub url: String,
    pub opens_in_new_tab: bool,
    pub children: Vec<MenuNode>,
}

/// Every menu assigned to a theme location, keyed by the location's name.
pub async fn located() -> laravel::Result<HashMap<String, Vec<MenuNode>>> {
    let menus = Menu::query()
        .filter(Menu::location.is_not_null())
        .with(Menu::items.query(|items| items.order_by(MenuItem::sort_order).with(MenuItem::post)))
        .get()
        .await?;

    Ok(menus
        .into_iter()
        .filter_map(|menu| {
            let location = menu.location?;
            Some((location_key(location), tree(&menu.items)))
        })
        .collect())
}

/// The menus a plugin's page names by id, keyed by the location each one stands in for.
pub async fn chosen(wanted: &Value) -> laravel::Result<HashMap<String, Vec<MenuNode>>> {
    let wanted: Vec<(String, u64)> = MenuLocation::ALL
        .into_iter()
        .filter_map(|location| {
            let key = location_key(location);
            let id = wanted.get(&key)?.as_u64()?;
            Some((key, id))
        })
        .collect();

    if wanted.is_empty() {
        return Ok(HashMap::new());
    }

    let menus = Menu::query()
        .filter(Menu::id.is_in(wanted.iter().map(|(_, id)| *id).collect::<Vec<_>>()))
        .with(Menu::items.query(|items| items.order_by(MenuItem::sort_order).with(MenuItem::post)))
        .get()
        .await?;

    Ok(wanted
        .into_iter()
        .filter_map(|(key, id)| {
            let menu = menus.iter().find(|menu| menu.id == id)?;
            Some((key, tree(&menu.items)))
        })
        .collect())
}

pub fn location_key(location: MenuLocation) -> String {
    serde_json::to_value(location)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Nest a flat, ordered list of items under their parents.
pub fn tree(items: &[MenuItem]) -> Vec<MenuNode> {
    fn children_of(parent: Option<u64>, items: &[MenuItem]) -> Vec<MenuNode> {
        items
            .iter()
            .filter(|item| item.parent_id == parent)
            .map(|item| MenuNode {
                id: item.id,
                label: item.label.clone(),
                url: url_for(item),
                opens_in_new_tab: item.opens_in_new_tab,
                children: children_of(Some(item.id), items),
            })
            .collect()
    }

    children_of(None, items)
}

/// Linked pages live at the root and posts under `/blog`, so a renamed slug never breaks the menu.
pub fn url_for(item: &MenuItem) -> String {
    match item.post.try_loaded().and_then(|post| post.as_ref()) {
        Some(post) if post.kind == PostKind::Page => format!("/{}", post.slug),
        Some(post) => format!("/blog/{}", post.slug),
        None => item.url.clone().unwrap_or_else(|| "/".to_owned()),
    }
}
