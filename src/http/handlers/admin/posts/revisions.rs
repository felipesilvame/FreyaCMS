use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::posts as workflow;
use crate::http::handlers::admin::{pages, posts};
use crate::models::{Post, PostPolicy, PostRevision, User};
use crate::support::trans;

pub async fn index(Authenticated(user): Authenticated<User>, post: Post) -> laravel::Result<Page> {
    user.authorize(PostPolicy::view, &post).await?;

    let revisions = post
        .revisions()
        .with(PostRevision::user)
        .order_by(PostRevision::id.desc())
        .get()
        .await?;

    Ok(inertia::render(
        "Admin/Posts/Revisions",
        props! {
            post,
            revisions,
            can_restore => user.can(PostPolicy::update, &post).await?,
        },
    ))
}

/// Roll the post back to this revision. The current content is kept as a new revision first.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut post: Post,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::update, &post).await?;

    // The parameter is `{revision}`, so the model is resolved by name instead of by its type.
    let revision: PostRevision = request.model("revision").await?;
    laravel::abort_unless(revision.post_id == post.id, 404)?;

    workflow::restore_revision(&mut post, &revision, &user).await?;

    inertia::flash("toast", trans("Revision restored."))?;

    if post.is_page() {
        Ok(redirect!(pages::edit, &post))
    } else {
        Ok(redirect!(posts::edit, &post))
    }
}
