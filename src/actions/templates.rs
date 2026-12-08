//! Template inheritance: a page marked as a template lends its blocks and layout to the posts and
//! pages that pick it, much as a Blade layout does for the views that extend it.

use serde_json::{Value, json};

use crate::actions::blocks::{self, Block};
use crate::models::Post;

/// The templates an editor can pick, with the layout each one imposes.
pub async fn choices() -> laravel::Result<Vec<Value>> {
    let templates = Post::query()
        .filter(Post::is_usable_template())
        .order_by(Post::title)
        .get()
        .await?
        .into_iter()
        .map(|template| {
            json!({
                "id": template.id,
                "title": template.title,
                "show_header": template.show_header,
                "show_navigation": template.show_navigation,
                "show_footer": template.show_footer,
                "show_title": template.show_title,
                "content_width": template.content_width,
            })
        })
        .collect();

    Ok(templates)
}

/// The template with this id, unless it was trashed or is no longer a template.
pub async fn find(id: u64) -> laravel::Result<Option<Post>> {
    Post::query()
        .filter(Post::id.eq(id) & Post::is_usable_template())
        .first()
        .await
}

/// Give the post the look of its template for rendering. Nothing here is saved: the post keeps its
/// own blocks, so a later change to the template reaches everything that inherits from it.
pub async fn inherit(post: &mut Post) -> laravel::Result<()> {
    let Some(template_id) = post.template_id.filter(|_| !post.is_template) else {
        return Ok(());
    };

    let Some(template) = find(template_id).await? else {
        return Ok(());
    };

    let frame: Vec<Block> = serde_json::from_value(template.blocks)?;
    let content: Vec<Block> = serde_json::from_value(post.blocks.take())?;

    post.blocks = serde_json::to_value(blocks::compose(frame, content))?;
    post.show_header = template.show_header;
    post.show_navigation = template.show_navigation;
    post.show_footer = template.show_footer;
    post.show_title = template.show_title;
    post.content_width = template.content_width;

    Ok(())
}
