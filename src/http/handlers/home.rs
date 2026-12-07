use laravel::inertia::Page;
use laravel::prelude::*;

use crate::http::handlers::{blog, pages};
use crate::models::{Post, SiteSettings};

/// The front page shows a static page when the site owner picked one, and the blog otherwise.
pub async fn show(Query(filters): Query<blog::BlogFilters>) -> laravel::Result<Page> {
    let site = SiteSettings::load().await?;

    if let Some(front_page_id) = site.front_page_id
        && let Some(page) = Post::find(front_page_id).await?
        && page.is_page()
        && page.is_live()
    {
        return pages::render(page, &site).await;
    }

    blog::listing(filters, &site).await
}
