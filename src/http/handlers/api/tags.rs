use laravel::prelude::*;

use crate::models::Tag;

pub async fn index() -> laravel::Result<Json<Vec<Tag>>> {
    Ok(Json(Tag::query().order_by(Tag::name).get().await?))
}
