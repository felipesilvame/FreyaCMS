use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::api::{categories, menus, pages, posts, site, tags};
use crate::http::handlers::plugins;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route
        .prefix("/v1")
        .middleware(Throttle::per_minute(120).bucket("api"))
        .group(|route| {
            route.get("/site", site::show);
            route.get("/posts", posts::index);
            route.get("/posts/{slug}", posts::show);
            route.get("/pages", pages::index);
            route.get("/pages/{slug}", pages::show);
            route.get("/categories", categories::index);
            route.get("/tags", tags::index);
            route.get("/menus", menus::index);
        });

    // Each plugin's own API: what it serves, and who may call it, is the plugin's to decide.
    route
        .any("/x/{plugin}/{*path}", plugins::api::show)
        .middleware(Throttle::per_minute(300).bucket("plugin-api"));

    route.fallback(async || laravel::abort(404));
}
