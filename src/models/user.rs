use laravel::auth::{Authenticatable, RememberToken, policy};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{Comment, Media, Post};

/// The WordPress-style roles, from most to least privileged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Administrator,
    Editor,
    Author,
    Contributor,
    Subscriber,
}

impl Role {
    pub const ALL: [Role; 5] = [
        Role::Administrator,
        Role::Editor,
        Role::Author,
        Role::Contributor,
        Role::Subscriber,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Role::Administrator => "Administrator",
            Role::Editor => "Editor",
            Role::Author => "Author",
            Role::Contributor => "Contributor",
            Role::Subscriber => "Subscriber",
        }
    }
}

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
    #[default]
    pub role: Role,
    pub bio: Option<String>,
    /// Roles plugins added, each as `<plugin slug>:<role>`, held alongside the site role.
    pub plugin_roles: Option<Value>,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many(foreign_key = "author_id")]
    pub posts: HasMany<Post>,
    #[has_many]
    pub media: HasMany<Media>,
    #[has_many]
    pub comments: HasMany<Comment>,
}

impl User {
    pub fn is_administrator(&self) -> bool {
        self.role == Role::Administrator
    }

    /// Editors and administrators manage every piece of content on the site.
    pub fn is_editor(&self) -> bool {
        matches!(self.role, Role::Administrator | Role::Editor)
    }

    /// Anyone who may write content, whether or not they may publish it.
    pub fn is_writer(&self) -> bool {
        matches!(
            self.role,
            Role::Administrator | Role::Editor | Role::Author | Role::Contributor
        )
    }

    pub fn held_plugin_roles(&self) -> Vec<String> {
        self.plugin_roles
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|role| role.as_str().map(str::to_owned))
            .collect()
    }

    /// Authors and above may publish posts without review.
    pub fn can_publish(&self) -> bool {
        matches!(self.role, Role::Administrator | Role::Editor | Role::Author)
    }
}

pub struct UserPolicy;

#[policy]
impl UserPolicy {
    fn before(user: &User) -> Option<bool> {
        user.is_administrator().then_some(true)
    }

    pub fn view_any(_user: &User) -> bool {
        false
    }

    pub fn create(_user: &User) -> bool {
        false
    }

    pub fn update(user: &User, target: &User) -> bool {
        user.id == target.id
    }

    pub fn delete(_user: &User, _target: &User) -> bool {
        false
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            role: Role::Subscriber,
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn with_role(self, role: Role) -> Self {
        self.state(move |user, _| user.role(role))
    }

    pub fn administrator(self) -> Self {
        self.with_role(Role::Administrator)
    }

    pub fn editor(self) -> Self {
        self.with_role(Role::Editor)
    }

    pub fn author(self) -> Self {
        self.with_role(Role::Author)
    }

    pub fn contributor(self) -> Self {
        self.with_role(Role::Contributor)
    }
}
