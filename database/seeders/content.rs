use laravel::db::seeder;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;

use crate::models::{
    Category, Comment, Menu, MenuItem, MenuLocation, Post, PostKind, PostStatus, Role, SiteSettings, Tag, User,
};

/// Sample posts, pages, taxonomies, menus, and settings, so a fresh install has something to show.
#[seeder(without_events)]
pub async fn content() -> laravel::Result<()> {
    if Post::query().exists().await? {
        return Ok(());
    }

    let admin = User::first_or_create(
        User::email.eq("admin@example.com"),
        create!(User::factory() { name: "Site Admin", role: Role::Administrator, .. }),
    )
    .await?;

    let editor =
        create!(User::factory() { name: "Erin Editor", email: "editor@example.com", role: Role::Editor }).await?;
    let author =
        create!(User::factory() { name: "Alex Author", email: "author@example.com", role: Role::Author }).await?;
    create!(User::factory() { name: "Casey Contributor", email: "contributor@example.com", role: Role::Contributor })
        .await?;
    create!(User::factory() { name: "Sam Subscriber", email: "subscriber@example.com", role: Role::Subscriber })
        .await?;

    let news = create!(Category {
        name: "News",
        slug: "news",
        description: "What's happening."
    })
    .await?;
    let tutorials = create!(Category {
        name: "Tutorials",
        slug: "tutorials",
        description: "Step-by-step guides."
    })
    .await?;
    let rust = create!(Tag {
        name: "Rust",
        slug: "rust"
    })
    .await?;
    let laravel = create!(Tag {
        name: "Laravel",
        slug: "laravel"
    })
    .await?;

    let hello = create!(Post {
        author: &admin,
        kind: PostKind::Post,
        status: PostStatus::Published,
        title: "Hello world!",
        slug: "hello-world",
        excerpt: "Welcome to your new site. This is your first post.",
        blocks: json!([
            { "id": "b1", "type": "paragraph", "html": "Welcome to your new site. This is your first post. Edit or delete it, then start writing!" },
            { "id": "b2", "type": "heading", "level": 2, "text": "What you can do here" },
            { "id": "b3", "type": "list", "ordered": false, "items": [
                "Write posts with the <strong>block editor</strong>",
                "Schedule posts for later and roll back to earlier revisions",
                "Upload images, crop them, and drop them into your content"
            ] },
            { "id": "b4", "type": "quote", "text": "The best way to get started is to begin.", "cite": "Someone wise" }
        ]),
        published_at: laravel::now().minus(2.days()),
    })
    .await?;
    hello.categories().attach(&news).await?;
    hello.tags().attach([&rust, &laravel]).await?;

    let guide = create!(Post {
        author: &author,
        kind: PostKind::Post,
        status: PostStatus::Published,
        title: "Writing your first post",
        slug: "writing-your-first-post",
        excerpt: "A quick tour of the editor, drafts, scheduling, and revisions.",
        blocks: json!([
            { "id": "b1", "type": "paragraph", "html": "Open <em>Posts → Add new</em>, give your post a title, and add blocks with the plus button." },
            { "id": "b2", "type": "heading", "level": 2, "text": "Drafts and scheduling" },
            { "id": "b3", "type": "paragraph", "html": "Save as a draft as often as you like. Pick a future date to schedule the post; it goes live on its own." },
            { "id": "b4", "type": "code", "language": "rust", "code": "fn main() {\n    println!(\"Hello, blog!\");\n}" }
        ]),
        published_at: laravel::now().minus(1.day()),
    })
    .await?;
    guide.categories().attach(&tutorials).await?;
    guide.tags().attach(&rust).await?;

    create!(Post {
        author: &editor,
        kind: PostKind::Post,
        status: PostStatus::Scheduled,
        title: "Coming soon: a scheduled post",
        slug: "coming-soon",
        blocks: json!([{ "id": "b1", "type": "paragraph", "html": "This post was scheduled and published automatically." }]),
        published_at: laravel::now().plus(7.days()),
    })
    .await?;

    create!(Post {
        author: &author,
        kind: PostKind::Post,
        status: PostStatus::Draft,
        title: "An unfinished draft",
        slug: "an-unfinished-draft",
        blocks: json!([{ "id": "b1", "type": "paragraph", "html": "Still working on this one." }]),
    })
    .await?;

    let about = create!(Post {
        author: &admin,
        kind: PostKind::Page,
        status: PostStatus::Published,
        title: "About",
        slug: "about",
        excerpt: "A little about this site.",
        blocks: json!([
            { "id": "b1", "type": "paragraph", "html": "This site runs on a small CMS built with Laravel for Rust, React, and Inertia." },
            { "id": "b2", "type": "separator" },
            { "id": "b3", "type": "button", "text": "Read the blog", "url": "/blog" }
        ]),
        comments_enabled: false,
        published_at: laravel::now().minus(3.days()),
    })
    .await?;

    let contact = create!(Post {
        author: &admin,
        kind: PostKind::Page,
        status: PostStatus::Published,
        title: "Contact",
        slug: "contact",
        blocks: json!([
            { "id": "b1", "type": "paragraph", "html": "Say hello at <a href=\"mailto:hello@example.com\">hello@example.com</a>." }
        ]),
        comments_enabled: false,
        published_at: laravel::now().minus(3.days()),
    })
    .await?;

    create!(Comment {
        post: &hello,
        author_name: "First Visitor",
        author_email: "visitor@example.com",
        body: "Great first post, looking forward to more!",
        status: crate::models::CommentStatus::Approved,
    })
    .await?;

    create!(Comment {
        post: &hello,
        author_name: "Patient Reader",
        author_email: "reader@example.com",
        body: "This one is waiting for moderation.",
        status: crate::models::CommentStatus::Pending,
    })
    .await?;

    let primary = create!(Menu {
        name: "Main menu",
        location: MenuLocation::Primary
    })
    .await?;
    create!([
        MenuItem {
            menu: &primary,
            label: "Home",
            url: "/",
            sort_order: 0
        },
        MenuItem {
            menu: &primary,
            label: "Blog",
            url: "/blog",
            sort_order: 1
        },
        MenuItem {
            menu: &primary,
            label: "About",
            post_id: about.id,
            sort_order: 2
        },
        MenuItem {
            menu: &primary,
            label: "Contact",
            post_id: contact.id,
            sort_order: 3
        },
    ])
    .await?;

    let footer = create!(Menu {
        name: "Footer",
        location: MenuLocation::Footer
    })
    .await?;
    create!([
        MenuItem {
            menu: &footer,
            label: "RSS feed",
            url: "/feed",
            sort_order: 0
        },
        MenuItem {
            menu: &footer,
            label: "Sitemap",
            url: "/sitemap.xml",
            sort_order: 1
        },
    ])
    .await?;

    let mut settings = SiteSettings::load().await?;
    settings.comments_enabled = true;
    settings.save().await?;

    Ok(())
}
