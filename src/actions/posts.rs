//! Editorial workflow: saving content with revisions, the publish state machine, and scheduling.

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use serde_json::json;

use crate::actions::blocks::{self, Block};
use crate::actions::plugins::{self, Saving};
use crate::models::{Post, PostKind, PostRevision, PostStatus, Tag, User};
use crate::support::plugins::PluginEvent;

/// The state an editor asks for when saving. Trash is reached only through the trash action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RequestedStatus {
    Draft,
    Pending,
    Scheduled,
    Published,
}

impl RequestedStatus {
    pub fn name(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Pending => "pending",
            Self::Scheduled => "scheduled",
            Self::Published => "published",
        }
    }
}

/// The status and publish time a save ends up with, after applying the user's permissions.
pub struct Publication {
    pub status: PostStatus,
    pub published_at: Option<Timestamp>,
}

/// Contributors can only submit for review, and a publish time in the future means scheduled.
pub fn resolve_publication(
    requested: RequestedStatus,
    published_at: Option<Timestamp>,
    current: Option<&Post>,
    may_publish: bool,
) -> Publication {
    let existing = current.and_then(|post| post.published_at);
    let now = laravel::now().timestamp();

    match requested {
        RequestedStatus::Draft => Publication {
            status: PostStatus::Draft,
            published_at: existing,
        },
        RequestedStatus::Pending => Publication {
            status: PostStatus::Pending,
            published_at: existing,
        },
        RequestedStatus::Published | RequestedStatus::Scheduled if !may_publish => Publication {
            status: PostStatus::Pending,
            published_at,
        },
        RequestedStatus::Published | RequestedStatus::Scheduled => {
            let published_at = published_at.or(existing).unwrap_or(now);
            let status = if published_at > now {
                PostStatus::Scheduled
            } else {
                PostStatus::Published
            };

            Publication {
                status,
                published_at: Some(published_at),
            }
        }
    }
}

/// Validate and sanitize the editor's blocks, reporting problems on the `blocks` field.
pub fn clean_blocks(blocks: serde_json::Value) -> laravel::Result<Vec<Block>> {
    match blocks::sanitize(blocks) {
        Ok(blocks) => Ok(blocks),
        Err(error) => invalid!(blocks => error.to_string()),
    }
}

/// The blocks a save will store: sanitized, checked by plugins' `post_saving` hooks, and with every
/// plugin block rendered by its plugin.
pub async fn prepare_blocks(
    blocks: serde_json::Value,
    kind: PostKind,
    title: &str,
    status: RequestedStatus,
    is_template: bool,
) -> laravel::Result<Vec<Block>> {
    let saving = Saving {
        kind: if kind == PostKind::Page { "page" } else { "post" },
        title,
        status: status.name(),
    };

    let blocks = clean_blocks(blocks)?;
    let blocks = if is_template {
        blocks
    } else {
        blocks::without_slots(blocks)
    };
    let mut blocks = plugins::check_post(&saving, blocks).await?;
    plugins::render_blocks(&mut blocks).await?;

    Ok(blocks)
}

/// Tell plugins about a post that just went live. `before` is the status it had, if it existed.
pub async fn announce_if_published(post: &Post, before: Option<PostStatus>) {
    if post.is_template || post.status != PostStatus::Published || before == Some(PostStatus::Published) {
        return;
    }

    let payload = json!({
        "id": post.id,
        "kind": if post.is_page() { "page" } else { "post" },
        "title": post.title,
        "slug": post.slug,
        "excerpt": post.excerpt,
        "url": laravel::url::to(&if post.is_page() { format!("/{}", post.slug) } else { format!("/blog/{}", post.slug) }),
    });

    plugins::announce(PluginEvent::PostPublished, payload).await;
}

/// Snapshot the post's current content so the save that follows can be rolled back.
pub async fn record_revision(post: &Post, user: &User) -> laravel::Result<()> {
    create!(PostRevision {
        post,
        user,
        title: &post.title,
        excerpt: post.excerpt.clone(),
        blocks: post.blocks.clone(),
    })
    .await?;

    let stale: Vec<u64> = PostRevision::query()
        .filter(PostRevision::post_id.eq(post.id))
        .order_by(PostRevision::id.desc())
        .offset(PostRevision::KEEP)
        .pluck(PostRevision::id)
        .await?;

    if !stale.is_empty() {
        PostRevision::query()
            .filter(PostRevision::id.is_in(stale))
            .delete()
            .await?;
    }

    Ok(())
}

/// Put the post's content back to how it was in the revision, keeping the current state as a revision too.
pub async fn restore_revision(post: &mut Post, revision: &PostRevision, user: &User) -> laravel::Result<()> {
    record_revision(post, user).await?;

    update!(post {
        title: &revision.title,
        excerpt: revision.excerpt.clone(),
        blocks: revision.blocks.clone(),
    })
    .await?;

    Ok(())
}

/// Find each tag by name, creating the ones that don't exist yet, and return their IDs.
pub async fn resolve_tags(names: &[String]) -> laravel::Result<Vec<u64>> {
    let mut ids = Vec::with_capacity(names.len());

    for name in names {
        let name = name.trim();
        let slug = name.slug();

        if slug.is_empty() {
            continue;
        }

        let tag = Tag::first_or_create(Tag::slug.eq(&slug), create!(Tag { name, .. })).await?;

        if !ids.contains(&tag.id) {
            ids.push(tag.id);
        }
    }

    Ok(ids)
}

/// Promote every scheduled post whose time has come. Runs every minute from the scheduler.
pub async fn publish_due_posts() -> laravel::Result<u64> {
    let due = Post::query()
        .filter(Post::status.eq(PostStatus::Scheduled) & Post::published_at.is_past())
        .get()
        .await?;
    let published = due.len() as u64;

    for mut post in due {
        update!(post {
            status: PostStatus::Published
        })
        .await?;

        announce_if_published(&post, Some(PostStatus::Scheduled)).await;
    }

    Ok(published)
}

/// A short summary from the first blocks, used when the author leaves the excerpt empty.
pub fn excerpt_from(blocks: &[Block]) -> Option<String> {
    let text = blocks::plain_text(blocks);

    (!text.is_empty()).then(|| text.words(40))
}
