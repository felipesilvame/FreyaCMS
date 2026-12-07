use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::models::{Comment, CommentPolicy, CommentStatus, User};
use crate::support::trans;

#[laravel::query]
#[derive(Serialize)]
pub struct CommentFilters {
    pub status: Option<CommentStatus>,
    #[default]
    #[validate(max_length(100))]
    pub q: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ModerateComment {
    pub status: CommentStatus,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<CommentFilters>,
) -> laravel::Result<Page> {
    user.authorize(CommentPolicy::view_any, ()).await?;

    let query = filters.q.trim();

    let comments = Comment::query()
        .filter(match filters.status {
            Some(status) => Comment::status.eq(status),
            None => Comment::status.ne(CommentStatus::Spam) & Comment::status.ne(CommentStatus::Trash),
        })
        .filter((!query.is_empty()).then(|| Comment::body.contains(query) | Comment::author_name.contains(query)))
        .with((Comment::post, Comment::user))
        .order_by(Comment::created_at.desc())
        .paginate(25)
        .await?
        .with_query_string();

    let mut counts = serde_json::Map::new();
    for status in [
        CommentStatus::Pending,
        CommentStatus::Approved,
        CommentStatus::Spam,
        CommentStatus::Trash,
    ] {
        let count = Comment::query().filter(Comment::status.eq(status)).count().await?;
        counts.insert(
            serde_json::to_value(status)?.as_str().unwrap_or_default().to_owned(),
            json!(count),
        );
    }

    Ok(inertia::render(
        "Admin/Comments/Index",
        props! { comments, filters, counts => serde_json::Value::Object(counts) },
    ))
}

/// Approve, hold, mark as spam, or trash a comment.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut comment: Comment,
    Valid(input): Valid<ModerateComment>,
) -> laravel::Result<Redirect> {
    user.authorize(CommentPolicy::moderate, &comment).await?;

    update!(comment { status: input.status }).await?;

    let message = match input.status {
        CommentStatus::Approved => "Comment approved.",
        CommentStatus::Pending => "Comment held for moderation.",
        CommentStatus::Spam => "Comment marked as spam.",
        CommentStatus::Trash => "Comment moved to trash.",
    };

    inertia::flash("toast", trans(message))?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, comment: Comment) -> laravel::Result<Redirect> {
    user.authorize(CommentPolicy::delete, &comment).await?;

    comment.delete().await?;

    inertia::flash("toast", trans("Comment deleted permanently."))?;

    Ok(Redirect::back())
}
