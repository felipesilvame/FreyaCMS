use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::actions::{blocks, plugins};
use crate::models::{Comment, CommentStatus, Post, SiteSettings, User};
use crate::support::plugins::PluginEvent;
use crate::support::trans;

#[laravel::input]
#[validate(anyone)]
pub struct StoreComment {
    #[validate(max_length(100))]
    author_name: Option<String>,
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    author_email: Option<String>,
    #[validate(url, max_length(255))]
    author_url: Option<String>,
    #[validate(required, min_length(2), max_length(5000))]
    body: String,
    #[validate(exists(Comment::id))]
    parent_id: Option<u64>,
    /// A honeypot: real visitors never see this field, so bots are the only ones who fill it in.
    #[validate(prohibited)]
    website: Option<String>,
}

pub async fn store(post: Post, input: ValidRequest<StoreComment>) -> laravel::Result<Redirect> {
    let site = SiteSettings::load().await?;
    let (form, request) = input.into_parts();
    let user: Option<User> = request.user().await?;

    laravel::abort_unless(site.comments_enabled && post.comments_enabled && post.is_live(), 404)?;

    let Some(author_name) = user.as_ref().map(|user| user.name.clone()).or(form.author_name) else {
        invalid!(author_name => "Please tell us your name.");
    };

    if user.is_none() && !site.allow_guest_comments {
        laravel::abort!(403, trans("Please log in to comment."));
    }

    if let Some(parent_id) = form.parent_id
        && !Comment::query()
            .filter(Comment::id.eq(parent_id) & Comment::post_id.eq(post.id) & Comment::is_approved())
            .exists()
            .await?
    {
        invalid!(parent_id => "That comment can't be replied to.");
    }

    // Staff comments skip the queue; everyone else waits for moderation when it's turned on.
    let trusted = user.as_ref().is_some_and(|user| user.is_writer());
    let status = if trusted || !site.comment_moderation {
        CommentStatus::Approved
    } else {
        CommentStatus::Pending
    };

    let comment = create!(Comment {
        post: &post,
        user_id: user.as_ref().map(|user| user.id),
        parent_id: form.parent_id,
        author_name,
        author_email: user.as_ref().map(|user| user.email.clone()).or(form.author_email),
        author_url: form
            .author_url
            .as_deref()
            .map(blocks::safe_url)
            .filter(|url| !url.is_empty()),
        body: blocks::clean_inline(&form.body),
        status,
        ip_address: request.ip().to_string(),
    })
    .await?;

    // Plugins hear about the comment, but never the commenter's email or address...
    let payload = json!({
        "id": comment.id,
        "post_id": post.id,
        "post_title": post.title,
        "author_name": comment.author_name,
        "body": comment.body,
        "status": comment.status,
    });
    plugins::announce(PluginEvent::CommentCreated, payload).await;

    let message = match status {
        CommentStatus::Approved => "Thanks! Your comment is live.",
        _ => "Thanks! Your comment is awaiting moderation.",
    };

    inertia::flash("toast", trans(message))?;

    Ok(Redirect::back())
}
