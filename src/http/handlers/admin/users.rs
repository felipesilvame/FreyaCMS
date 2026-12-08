use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::plugins;
use crate::models::{Role, SitePolicy, User};
use crate::support::trans;

#[laravel::query]
#[derive(Serialize)]
pub struct UserFilters {
    pub role: Option<Role>,
    #[default]
    #[validate(max_length(100))]
    pub q: String,
}

#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct StoreUser {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    pub email: String,
    pub role: Role,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_items(50), each(max_length(120)))]
    pub plugin_roles: Vec<String>,
    #[validate(required, password)]
    pub password: Password,
}

#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct UpdateUser {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = route("user")))]
    pub email: String,
    pub role: Role,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_items(50), each(max_length(120)))]
    pub plugin_roles: Vec<String>,
    #[fill(skip)]
    #[validate(password)]
    pub password: Option<Password>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<UserFilters>,
) -> laravel::Result<Page> {
    user.authorize(SitePolicy::manage_users, ()).await?;

    let query = filters.q.trim();

    let users = User::query()
        .filter(filters.role.map(|role| User::role.eq(role)))
        .filter((!query.is_empty()).then(|| User::name.contains(query) | User::email.contains(query)))
        .with_count(User::posts)
        .order_by(User::name)
        .paginate(25)
        .await?
        .with_query_string();

    Ok(inertia::render(
        "Admin/Users/Index",
        props! { users, filters, roles => roles() },
    ))
}

pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(SitePolicy::manage_users, ()).await?;

    Ok(inertia::render(
        "Admin/Users/Edit",
        props! { user => json!(null), roles => roles(), plugin_roles => plugins::roles().await? },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<StoreUser>,
) -> laravel::Result<Redirect> {
    user.authorize(SitePolicy::manage_users, ()).await?;

    let plugin_roles = known_roles(&input.plugin_roles).await?;

    create!(User {
        email_verified_at: laravel::now(),
        plugin_roles,
        ..input
    })
    .await?;

    inertia::flash("toast", trans("User created."))?;

    Ok(redirect!(index))
}

pub async fn edit(Authenticated(user): Authenticated<User>, target: User) -> laravel::Result<Page> {
    user.authorize(SitePolicy::manage_users, ()).await?;

    Ok(inertia::render(
        "Admin/Users/Edit",
        props! { user => target, roles => roles(), plugin_roles => plugins::roles().await? },
    ))
}

pub async fn update(
    Authenticated(actor): Authenticated<User>,
    mut user: User,
    Valid(input): Valid<UpdateUser>,
) -> laravel::Result<Redirect> {
    actor.authorize(SitePolicy::manage_users, ()).await?;

    if user.id == actor.id && input.role != Role::Administrator {
        invalid!(role => "You can't remove your own administrator role.");
    }

    let plugin_roles = known_roles(&input.plugin_roles).await?;
    let mut change = user.update().fill(&input).plugin_roles(plugin_roles);

    if let Some(password) = &input.password {
        change = change.password(password);
    }

    change.await?;

    inertia::flash("toast", trans("User updated."))?;

    Ok(redirect!(index))
}

pub async fn destroy(Authenticated(actor): Authenticated<User>, user: User) -> laravel::Result<Redirect> {
    actor.authorize(SitePolicy::manage_users, ()).await?;

    if user.id == actor.id {
        laravel::abort!(403, trans("You can't delete your own account."));
    }

    user.delete().await?;

    inertia::flash("toast", trans("User deleted."))?;

    Ok(redirect!(index))
}

/// Keeps only roles an enabled plugin declares, so a stale or made-up name is never stored.
async fn known_roles(submitted: &[String]) -> laravel::Result<Option<Value>> {
    let known: Vec<Value> = plugins::roles().await?;
    let kept: Vec<&String> = submitted
        .iter()
        .filter(|role| known.iter().any(|known| known["value"] == role.as_str()))
        .collect();

    Ok((!kept.is_empty()).then(|| json!(kept)))
}

fn roles() -> Vec<Value> {
    Role::ALL
        .iter()
        .map(|role| json!({ "value": role, "label": role.label() }))
        .collect()
}
