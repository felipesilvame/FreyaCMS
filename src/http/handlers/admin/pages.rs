use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use crate::actions::posts::{self as workflow, RequestedStatus};
use crate::actions::{plugins, templates};
use crate::http::handlers::admin::posts::{PostFilters, listing, status_counts, unique_slug};
use crate::models::{ContentWidth, Media, Post, PostKind, PostPolicy, User};
use crate::support::trans;

#[laravel::input(fills = Post)]
#[validate(authenticated)]
pub struct PageInput {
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
    #[serde(default)]
    #[validate(min_value(0), max_value(9999))]
    pub menu_order: i32,
    #[serde(default = "shown")]
    pub show_header: bool,
    #[serde(default = "shown")]
    pub show_navigation: bool,
    #[serde(default = "shown")]
    pub show_footer: bool,
    #[serde(default = "shown")]
    pub show_title: bool,
    #[serde(default)]
    pub content_width: ContentWidth,
    #[serde(default)]
    pub is_template: bool,
    #[fill(skip)]
    #[validate(exists(Post::id, filter = Post::is_usable_template()))]
    pub template_id: Option<u64>,
    #[fill(skip)]
    pub status: RequestedStatus,
    #[fill(skip)]
    pub published_at: Option<Timestamp>,
}

impl PageInput {
    /// Templates are one level deep: a template never inherits from another.
    fn inherited_template(&self) -> Option<u64> {
        self.template_id.filter(|_| !self.is_template)
    }
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<PostFilters>,
) -> laravel::Result<Page> {
    user.authorize(PostPolicy::create_page, ()).await?;

    let posts = listing(&user, PostKind::Page, &filters).await?;
    let counts = status_counts(&user, PostKind::Page).await?;

    Ok(inertia::render(
        "Admin/Posts/Index",
        props! { posts, counts, filters, kind => "page" },
    ))
}

pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(PostPolicy::create_page, ()).await?;

    Ok(inertia::render(
        "Admin/Posts/Edit",
        props! {
            post => json!(null),
            kind => "page",
            categories => json!([]),
            tags => json!([]),
            can => json!({ "publish": true, "delete": false }),
            revisions_count => 0,
            plugin_blocks => plugins::block_types().await?,
            templates => templates::choices().await?,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<PageInput>,
) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::create_page, ()).await?;

    let blocks = workflow::prepare_blocks(
        input.blocks.clone(),
        PostKind::Page,
        &input.title,
        input.status,
        input.is_template,
    )
    .await?;
    let publication = workflow::resolve_publication(input.status, input.published_at, None, true);
    let slug = unique_slug(PostKind::Page, input.slug.as_deref().unwrap_or(&input.title), None).await?;
    let excerpt = input.excerpt.clone().or_else(|| workflow::excerpt_from(&blocks));

    let page = create!(Post {
        author: &user,
        kind: PostKind::Page,
        status: publication.status,
        published_at: publication.published_at,
        slug,
        excerpt,
        blocks: serde_json::to_value(&blocks)?,
        template_id: input.inherited_template(),
        ..&input
    })
    .await?;

    workflow::announce_if_published(&page, None).await;

    inertia::flash("toast", trans("Page created."))?;

    Ok(redirect!(edit, &page))
}

pub async fn edit(Authenticated(user): Authenticated<User>, mut post: Post) -> laravel::Result<Page> {
    user.authorize(PostPolicy::view, &post).await?;
    laravel::abort_unless(post.is_page(), 404)?;

    post.load((Post::featured_media, Post::author)).await?;

    let revisions_count = post.revisions().count().await?;
    let can = json!({
        "publish": user.can(PostPolicy::publish, &post).await?,
        "delete": user.can(PostPolicy::delete, &post).await?,
    });

    Ok(inertia::render(
        "Admin/Posts/Edit",
        props! {
            post,
            kind => "page",
            categories => json!([]),
            tags => json!([]),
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
    Valid(input): Valid<PageInput>,
) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::update, &post).await?;
    laravel::abort_unless(post.is_page(), 404)?;

    let blocks = workflow::prepare_blocks(
        input.blocks.clone(),
        PostKind::Page,
        &input.title,
        input.status,
        input.is_template,
    )
    .await?;
    let blocks = serde_json::to_value(&blocks)?;
    let may_publish = user.can(PostPolicy::publish, &post).await?;
    let publication = workflow::resolve_publication(input.status, input.published_at, Some(&post), may_publish);
    let slug = unique_slug(
        PostKind::Page,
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
        template_id: input.inherited_template(),
        ..&input
    })
    .await?;

    workflow::announce_if_published(&post, Some(before)).await;

    inertia::flash("toast", trans("Page saved."))?;

    Ok(redirect!(edit, &post))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, post: Post) -> laravel::Result<Redirect> {
    user.authorize(PostPolicy::delete, &post).await?;
    laravel::abort_unless(post.is_page(), 404)?;

    post.delete().await?;

    inertia::flash("toast", trans("Page deleted permanently."))?;

    Ok(redirect!(index))
}

fn shown() -> bool {
    true
}
