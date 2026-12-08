use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::plugins;
use crate::models::{Plugin, PostPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct BlockPreview {
    #[validate(required, max_length(64))]
    pub block: String,
    #[serde(default)]
    pub data: Value,
}

/// Render one plugin block for the editor's live preview. Nothing is stored.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    plugin: Plugin,
    Valid(input): Valid<BlockPreview>,
) -> laravel::Result<Json<Value>> {
    user.authorize(PostPolicy::view_any, ()).await?;
    laravel::abort_unless(plugin.enabled, 404)?;

    let preview = match plugins::render(&plugin, &input.block, &input.data).await? {
        Ok(rendered) => json!({ "html": rendered.html, "data": rendered.data, "error": null }),
        Err(error) => json!({ "html": null, "data": null, "error": error.to_string() }),
    };

    Ok(Json(preview))
}
