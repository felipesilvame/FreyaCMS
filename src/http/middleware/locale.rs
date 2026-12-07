use laravel::http::{Next, Request, Response, middleware};

use crate::support::Locale;

/// Resolves the visitor's language once, so `trans()` works anywhere in the request.
#[middleware]
pub async fn set_locale(request: Request, next: Next) -> Response {
    Locale::of(&request).set_current();

    next.run(request).await
}
