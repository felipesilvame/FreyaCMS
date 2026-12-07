pub mod password;

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;

use crate::models::User;
use crate::support::trans;

#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct UpdateProfile {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = user))]
    pub email: String,
    #[validate(max_length(1000))]
    pub bio: Option<String>,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> Page {
    inertia::render("Admin/Profile/Show", props! { profile => user })
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<UpdateProfile>,
) -> laravel::Result<Redirect> {
    update!(user { ..input }).await?;

    inertia::flash("toast", trans("Profile saved."))?;

    Ok(Redirect::back())
}
