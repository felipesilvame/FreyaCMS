//! How errors become responses, where the application differs from the framework.

use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::support::{Locale, lang};

/// Validation failures in the visitor's language. The framework writes its messages in English,
/// so this takes the place of its own rendering and answers the same way: JSON for a JSON request,
/// otherwise a redirect back with the errors and the old input.
pub fn invalid_input(invalid: &InvalidInput, request: &Request, status: StatusCode) -> Option<Response> {
    let locale = Locale::current();
    let invalid = lang::invalid_input(locale, invalid)?;

    if status.is_server_error() {
        return None;
    }

    if request.expects_json() {
        let body = json!({ "message": lang::summary(locale, &invalid), "errors": invalid });

        return Some((status, Json(body)).into_response());
    }

    if status != StatusCode::UNPROCESSABLE_ENTITY || request.session().is_err() {
        return None;
    }

    Some(
        Redirect::back()
            .with_errors(&invalid)
            .with_input(request)
            .into_response(),
    )
}
