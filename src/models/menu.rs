use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Post, User};

/// Where the theme renders a menu. Desktop and mobile may show different menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MenuLocation {
    Primary,
    Mobile,
    Footer,
}

impl MenuLocation {
    pub const ALL: [MenuLocation; 3] = [MenuLocation::Primary, MenuLocation::Mobile, MenuLocation::Footer];
}

#[model]
pub struct Menu {
    pub id: u64,
    pub name: String,
    pub location: Option<MenuLocation>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub items: HasMany<MenuItem>,
}

#[model]
pub struct MenuItem {
    pub id: u64,
    pub menu_id: u64,
    pub parent_id: Option<u64>,
    pub post_id: Option<u64>,
    pub label: String,
    pub url: Option<String>,
    #[default]
    pub opens_in_new_tab: bool,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub menu: BelongsTo<Menu>,
    #[belongs_to]
    pub post: BelongsTo<Option<Post>>,
}

pub struct MenuPolicy;

#[policy]
impl MenuPolicy {
    fn before(user: &User) -> Option<bool> {
        user.is_administrator().then_some(true)
    }

    pub fn view_any(_user: &User) -> bool {
        false
    }

    pub fn create(_user: &User) -> bool {
        false
    }

    pub fn update(_user: &User, _menu: &Menu) -> bool {
        false
    }

    pub fn delete(_user: &User, _menu: &Menu) -> bool {
        false
    }
}

#[factory(Menu)]
pub struct MenuFactory;

impl MenuFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Menu> {
        create!(Menu { name: fake.words(2) })
    }

    pub fn at(self, location: MenuLocation) -> Self {
        self.state(move |menu, _| menu.location(location))
    }
}

#[factory(MenuItem)]
pub struct MenuItemFactory;

impl MenuItemFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<MenuItem> {
        create!(MenuItem {
            menu: Menu::factory(),
            label: fake.word(),
            url: "/",
        })
    }
}
