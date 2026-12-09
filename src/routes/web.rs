use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::head::{Head, Robots};
use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;
use laravel::routing::{Action, resource};

use crate::http::handlers::admin::{
    appearance, categories as admin_categories, comments as admin_comments, dashboard, media, menus,
    pages as admin_pages, plugins as admin_plugins, posts, profile, settings, tags as admin_tags, themes, users,
    webhooks,
};
use crate::http::handlers::auth::{login, register};
use crate::http::handlers::{blog, categories, comments, feed, home, locale, pages, plugins, sitemap, tags};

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
    route.put("/locale", locale::update);
    route.get("/plugins/{plugin}/style.css", plugins::style::show);
    route.get("/plugins/{plugin}/icon.svg", plugins::icon::show);
    route.get("/plugins/{plugin}/script.js", plugins::script::show);
    route.get("/plugins/{plugin}/fonts.css", plugins::fonts::index);
    route.get("/plugins/{plugin}/fonts/{file}", plugins::fonts::show);
    route.get("/plugins/{plugin}/icons.svg", plugins::icons::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", login::create);
        route
            .post("/login", login::store)
            .middleware(Throttle::per_minute(10).bucket("login"));
        route.get("/register", register::create);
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
            route.get("/", dashboard::show);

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

            route.prefix("/plugins").group(|route| {
                route.get("/", admin_plugins::index);
                route
                    .post("/", admin_plugins::store)
                    .middleware(LimitUploads::megabytes(25));
                route
                    .put("/{plugin}", admin_plugins::update)
                    .middleware(LimitUploads::megabytes(25));
                route.delete("/{plugin}", admin_plugins::destroy);
                route.post("/{plugin}/activation", admin_plugins::activation::store);
                route.delete("/{plugin}/activation", admin_plugins::activation::destroy);
                route.post("/{plugin}/rollback", admin_plugins::rollback::store);
                route.get("/{plugin}/settings", admin_plugins::settings::edit);
                route.put("/{plugin}/settings", admin_plugins::settings::update);
                route
                    .post("/{plugin}/preview", admin_plugins::preview::store)
                    .middleware(Throttle::per_minute(240).bucket("plugin-preview"));
            });

            // Plugins draw their own admin screens under /admin/x/<plugin>.
            route.any("/x/{plugin}", admin_plugins::screens::show);
            route.any("/x/{plugin}/{*path}", admin_plugins::screens::show);

            resource!(webhooks).except([Action::Create, Action::Show, Action::Edit]);

            resource!(menus).except([Action::Create, Action::Show, Action::Edit]);
            resource!(settings).single();
            route.prefix("/themes").group(|route| {
                route.get("/", themes::index);
                route.post("/", themes::store).middleware(LimitUploads::megabytes(25));
                route.get("/{theme}/edit", themes::edit);
                route.put("/{theme}", themes::update);
                route.post("/{theme}/activation", themes::activation::store);
            });
            route.put("/appearance", appearance::update);
            resource!(users).except([Action::Show]);
            resource!(profile).single();
            route.put("/profile/password", profile::password::update);
        });

    // Pages live at the root, so this comes after every other route.
    route.get("/{slug}", pages::show);

    // A plugin's pages live under its mount, like /shop/cart. They are served from the fallback so
    // they never shadow a file in public/, and keep forgery protection because visitors post to them.
    route
        .fallback(plugins::site::show)
        .middleware(Throttle::per_minute(240).bucket("plugin-pages"));
}
