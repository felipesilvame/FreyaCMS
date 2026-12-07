use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::head::{Head, Robots};
use laravel::http::middleware::{LimitUploads, PreventRequestForgery, Throttle};
use laravel::prelude::*;
use laravel::routing::{Action, resource};

use crate::http::handlers::admin::{
    categories as admin_categories, comments as admin_comments, dashboard, media, menus, pages as admin_pages, posts,
    profile, settings, tags as admin_tags, theme, users,
};
use crate::http::handlers::auth::{login, register};
use crate::http::handlers::{blog, categories, comments, feed, home, pages, sitemap, tags};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/blog", blog::index);
    route.get("/blog/{post:slug}", blog::show);
    route.get("/category/{category}", categories::show);
    route.get("/tag/{tag}", tags::show);
    route
        .post("/posts/{post}/comments", comments::store)
        .middleware(Throttle::per_minute(10).bucket("comments"));
    route.get("/feed", feed::show);
    route.get("/sitemap.xml", sitemap::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route
            .get("/login", login::create)
            .with_head(Head::new().title("Log in"));
        route
            .post("/login", login::store)
            .middleware(Throttle::per_minute(10).bucket("login"));
        route
            .get("/register", register::create)
            .with_head(Head::new().title("Register"));
        route
            .post("/register", register::store)
            .middleware(Throttle::per_minute(10).bucket("register"));
    });
    route.post("/logout", login::destroy).middleware(Authenticate);

    route
        .prefix("/admin")
        .middleware(Authenticate)
        .with_head(Head::new().robots(Robots::None).title_template("%s · Admin"))
        .group(|route| {
            route
                .get("/", dashboard::show)
                .with_head(Head::new().title("Dashboard"));

            resource!(posts).except([Action::Show]);
            resource!(posts::revisions).scope_bindings();
            resource!(posts::preview).single();
            resource!(posts::publication).single();
            resource!(posts::trash).single();

            route.prefix("/pages").group(|route| {
                route.get("/", admin_pages::index);
                route.get("/create", admin_pages::create);
                route.post("/", admin_pages::store);
                route.get("/{post}/edit", admin_pages::edit);
                route.put("/{post}", admin_pages::update);
                route.patch("/{post}", admin_pages::update);
                route.delete("/{post}", admin_pages::destroy);
            });

            route.prefix("/categories").group(|route| {
                route.get("/", admin_categories::index);
                route.post("/", admin_categories::store);
                route.put("/{category}", admin_categories::update);
                route.delete("/{category}", admin_categories::destroy);
            });

            route.prefix("/tags").group(|route| {
                route.get("/", admin_tags::index);
                route.post("/", admin_tags::store);
                route.put("/{tag}", admin_tags::update);
                route.delete("/{tag}", admin_tags::destroy);
            });

            route.prefix("/media").group(|route| {
                route.get("/", media::index);
                route.post("/", media::store).middleware(LimitUploads::megabytes(24));
                route.put("/{media}", media::update);
                route.delete("/{media}", media::destroy);
                route.post("/{media}/edits", media::edits::store);
            });

            route.prefix("/comments").group(|route| {
                route.get("/", admin_comments::index);
                route.put("/{comment}", admin_comments::update);
                route.delete("/{comment}", admin_comments::destroy);
            });

            resource!(menus).except([Action::Create, Action::Show, Action::Edit]);
            resource!(settings).single();
            resource!(theme).single();
            resource!(users).except([Action::Show]);
            resource!(profile).single();
            route.put("/profile/password", profile::password::update);
        });

    // Pages live at the root, so this comes after every other route.
    route.get("/{post:slug}", pages::show);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
