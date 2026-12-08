pub mod preview;
pub mod publication;
pub mod revisions;
pub mod trash;

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use crate::actions::posts::{self as workflow, RequestedStatus};
use crate::actions::{plugins, templates};
use crate::models::{Category, Media, Post, PostKind, PostPolicy, PostStatus, Tag, User};
use crate::support::trans;

#[laravel::query]
#[derive(Serialize)]
pub struct PostFilters {
    pub status: Option<PostStatus>,
    #[default]
    #[validate(max_length(100))]
    pub q: String,
}

#[laravel::input(fills = Post)]
#[validate(authenticated)]
pub struct PostInput {
    #[validate(required, max_length(255))]
    pub title: String,
    #[fill(skip)]
    #[validate(max_length(255))]
    pub slug: Option<String>,
    #[validate(max_length(1000))]
    pub excerpt: Option<String>,
    #[fill(skip)]
    pub blocks: serde_json::Value,
    #[validate(max_length(255))]
    pub meta_title: Option<String>,
    #[validate(max_length(320))]
    pub meta_description: Option<String>,
    #[serde(default)]
    pub comments_enabled: bool,
    #[validate(exists(Media::id))]
    pub featured_media_id: Option<u64>,
    #[validate(exists(Post::id, filter = Post::is_usable_template()))]
    pub template_id: Option<u64>,
    #[fill(skip)]
    pub status: RequestedStatus,
    #[fill(skip)]
    pub published_at: Option<Timestamp>,
    #[fill(skip)]
    #[serde(default)]
    #[validate(bail, max_items(50), each(exists(Category::id)))]
    pub category_ids: Vec<u64>,
    #[fill(skip)]
    #[serde(default)]
    #[validate(max_items(30), each(required, max_length(50)))]
    pub tags: Vec<String>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<PostFilters>,
) -> laravel::Result<Page> {
    user.authorize(PostPolicy::view_any, ()).await?;

    let posts = listing(&user, PostKind::Post, &filters).await?;
    let counts = status_counts(&user, PostKind::Post).await?;

    Ok(inertia::render(
        "Admin/Posts/Index",
        props! { posts, counts, filters, kind => "post" },
    ))
}

pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(PostPolicy::create, ()).await?;

    Ok(inertia::render(
        "Admin/Posts/Edit",
        props! {
            post => json!(null),
            kind => "post",
            categories => Category::query().order_by(Category::name).get().await?,
            tags => Tag::query().order_by(Tag::name).get().await?,
            can => json!({ "publish": user.can_publish(), "delete": false }),
            revisions_count => 0,
            plugin_blocks => plugins::block_types().await?,
            templates => templates::choices().await?,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<PostInput>,
) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::create, ()).await?;

    let blocks =
        workflow::prepare_blocks(input.blocks.clone(), PostKind::Post, &input.title, input.status, false).await?;
    let publication = workflow::resolve_publication(input.status, input.published_at, None, user.can_publish());
    let slug = unique_slug(PostKind::Post, input.slug.as_deref().unwrap_or(&input.title), None).await?;
    let excerpt = input.excerpt.clone().or_else(|| workflow::excerpt_from(&blocks));

    let post = create!(Post {
        author: &user,
        kind: PostKind::Post,
        status: publication.status,
        published_at: publication.published_at,
        slug,
        excerpt,
        blocks: serde_json::to_value(&blocks)?,
        ..&input
    })
    .await?;

    post.categories().sync(&input.category_ids).await?;
    post.tags().sync(&workflow::resolve_tags(&input.tags).await?).await?;
    workflow::announce_if_published(&post, None).await;

    inertia::flash("toast", trans("Post created."))?;

    Ok(redirect!(edit, &post))
}

pub async fn edit(Authenticated(user): Authenticated<User>, mut post: Post) -> laravel::Result<Page> {
    user.authorize(PostPolicy::view, &post).await?;
    laravel::abort_if(post.is_page(), 404)?;

    post.load((Post::categories, Post::tags, Post::featured_media, Post::author))
        .await?;
    post.load(Post::revisions.query(|revisions| revisions.limit(0))).await?;

    let revisions_count = post.revisions().count().await?;
    let can = json!({
        "publish": user.can(PostPolicy::publish, &post).await?,
        "delete": user.can(PostPolicy::delete, &post).await?,
    });

    Ok(inertia::render(
        "Admin/Posts/Edit",
        props! {
            post,
            kind => "post",
            categories => Category::query().order_by(Category::name).get().await?,
            tags => Tag::query().order_by(Tag::name).get().await?,
            can,
            revisions_count,
            plugin_blocks => plugins::block_types().await?,
            templates => templates::choices().await?,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut post: Post,
    Valid(input): Valid<PostInput>,
) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::update, &post).await?;
    laravel::abort_if(post.is_page(), 404)?;

    let blocks =
        workflow::prepare_blocks(input.blocks.clone(), PostKind::Post, &input.title, input.status, false).await?;
    let blocks = serde_json::to_value(&blocks)?;
    let may_publish = user.can(PostPolicy::publish, &post).await?;
    let publication = workflow::resolve_publication(input.status, input.published_at, Some(&post), may_publish);
    let slug = unique_slug(
        PostKind::Post,
        input.slug.as_deref().unwrap_or(&post.slug),
        Some(post.id),
    )
    .await?;

    if post.title != input.title || post.blocks != blocks || post.excerpt != input.excerpt {
        workflow::record_revision(&post, &user).await?;
    }

    let before = post.status;

    update!(post {
        status: publication.status,
        published_at: publication.published_at,
        slug,
        blocks,
        ..&input
    })
    .await?;

    post.categories().sync(&input.category_ids).await?;
    post.tags().sync(&workflow::resolve_tags(&input.tags).await?).await?;
    workflow::announce_if_published(&post, Some(before)).await;

    inertia::flash("toast", trans("Post saved."))?;

    Ok(redirect!(edit, &post))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, post: Post) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::delete, &post).await?;
    laravel::abort_if(post.is_page(), 404)?;

    post.delete().await?;

    inertia::flash("toast", trans("Post deleted permanently."))?;

    Ok(redirect!(index))
}

/// The admin list for either kind of content, scoped to the user's own work unless they're an editor.
pub async fn listing(
    user: &User,
    kind: PostKind,
    filters: &PostFilters,
) -> laravel::Result<laravel::pagination::Paginator<Post>> {
    let query = filters.q.trim();

    let posts = Post::query()
        .filter(Post::of_kind(kind))
        .filter((!user.is_editor()).then(|| Post::by(user)))
        .filter(match filters.status {
            Some(status) => Post::status.eq(status),
            None => Post::status.ne(PostStatus::Trash),
        })
        .filter((!query.is_empty()).then(|| Post::title.contains(query)))
        .with((Post::author, Post::categories))
        .with_count(Post::comments)
        .order_by(Post::updated_at.desc())
        .paginate(20)
        .await?
        .with_query_string();

    Ok(posts)
}

/// How many items sit in each status, for the WordPress-style tabs above the list.
pub async fn status_counts(user: &User, kind: PostKind) -> laravel::Result<serde_json::Value> {
    let mut counts = serde_json::Map::new();
    let mut all = 0;

    for status in [
        PostStatus::Published,
        PostStatus::Scheduled,
        PostStatus::Pending,
        PostStatus::Draft,
        PostStatus::Trash,
    ] {
        let count = Post::query()
            .filter(Post::of_kind(kind) & Post::status.eq(status))
            .filter((!user.is_editor()).then(|| Post::by(user)))
            .count()
            .await?;

        if status != PostStatus::Trash {
            all += count;
        }

        counts.insert(
            serde_json::to_value(status)?.as_str().unwrap_or_default().to_owned(),
            json!(count),
        );
    }

    counts.insert("all".to_owned(), json!(all));

    Ok(serde_json::Value::Object(counts))
}

/// Slugs are unique per kind, so a clash gets a numeric suffix as WordPress does.
pub async fn unique_slug(kind: PostKind, candidate: &str, ignore: Option<u64>) -> laravel::Result<String> {
    let base = candidate.slug();
    let base = if base.is_empty() { "untitled".to_owned() } else { base };

    for attempt in 0..100u32 {
        let slug = if attempt == 0 {
            base.clone()
        } else {
            format!("{base}-{}", attempt + 1)
        };

        let taken = Post::query()
            .filter(Post::of_kind(kind) & Post::slug.eq(&slug))
            .filter(ignore.map(|id| Post::id.ne(id)))
            .exists()
            .await?;

        if !taken {
            return Ok(slug);
        }
    }

    Ok(format!("{base}-{}", laravel::str::random(6).to_lowercase()))
}
