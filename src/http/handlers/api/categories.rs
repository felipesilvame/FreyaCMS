use laravel::prelude::*;

use crate::models::Category;

pub async fn index() -> laravel::Result<Json<Vec<Category>>> {
    Ok(Json(Category::query().order_by(Category::name).get().await?))
}
