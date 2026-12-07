use laravel::cookie::Cookie;
use laravel::inertia;
use laravel::prelude::*;

use crate::support::Locale;

#[laravel::input]
#[validate(anyone)]
pub struct UpdateLocale {
    pub locale: Locale,
}

pub async fn update(Valid(input): Valid<UpdateLocale>) -> laravel::Result<Redirect> {
    // Pages kept in the browser's history still hold the old language, so the back button must refetch them...
    inertia::clear_history()?;

    Ok(Redirect::back().with_cookie(Cookie::new(Locale::COOKIE, input.locale.code()).forever()))
}
