//! Shop: a catalog, cart, checkout and order desk for FreyaCMS.
//!
//! FreyaCMS calls the exports at the bottom with JSON and gets JSON back. Everything the shop
//! keeps lives in the tables its manifest declares, and each call runs in one database
//! transaction: an order is placed completely, with its stock taken, or not at all.

mod admin;
mod api;
mod appearance;
mod blocks;
mod cart;
mod catalog;
mod checkout;
mod geo;
mod host;
mod listing;
mod mail;
mod orders;
mod storefront;
mod tasks;
mod util;
mod views;

use extism_pdk::*;
use serde_json::{Value, json};

use crate::blocks::Scene;
use crate::host::{Res, int, table, text};
use crate::util::{Ctx, Req};

fn failed(error: String) -> WithReturnCode<Error> {
    WithReturnCode::new(Error::msg(error), 1)
}

#[plugin_fn]
pub fn handle_request(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    let req = Req::new(&input);
    let output = match input["area"].as_str() {
        Some("admin") => admin::handle(&req),
        Some("api") => api::handle(&req),
        _ => storefront::handle(&req),
    };

    output.map(Json).map_err(failed)
}

/// Runs once when the shop is first turned on, and once for every version it is updated to
/// afterwards, with the version its data was last prepared for.
#[plugin_fn]
pub fn on_upgrade(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    tasks::upgrade(input["from"].as_str())
        .map(|()| Json(json!({})))
        .map_err(failed)
}

/// A block inside a post or page. Nothing here knows which page that is: the blocks in a template
/// that frames one of the shop's own pages are drawn with the page, in `handle_request`.
#[plugin_fn]
pub fn render_block(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    let ctx = Ctx::from(&input);
    let scene = Scene {
        ctx: &ctx,
        live: input["live"] == true,
        product: None,
        listing: None,
        cart_count: None,
        signed_in: false,
    };

    blocks::render(&scene, input["block"].as_str().unwrap_or_default(), &input["data"])
        .map(|html| Json(json!({ "html": html })))
        .map_err(failed)
}

#[plugin_fn]
pub fn menu_links(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    let ctx = Ctx::from(&input);

    storefront::menu_links(&ctx)
        .map(|groups| Json(json!({ "groups": groups })))
        .map_err(failed)
}

#[plugin_fn]
pub fn on_schedule(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    let ctx = Ctx::from(&input);

    tasks::run(&ctx, input["task"].as_str().unwrap_or_default())
        .map(|()| Json(json!({})))
        .map_err(failed)
}

#[plugin_fn]
pub fn sitemap(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    let ctx = Ctx::from(&input);

    let urls = || -> Res<Vec<Value>> {
        let mut urls = vec![json!({ "path": ctx.site })];

        for category in table("categories").order("id", "asc").get()? {
            urls.push(json!({
                "path": format!("{}/category/{}", ctx.site, text(&category, "slug")),
                "updated_at": int(&category, "updated_at"),
            }));
        }
        for product in table("products")
            .eq("status", "active")
            .order("id", "asc")
            .limit(1000)
            .get()?
        {
            urls.push(json!({
                "path": catalog::product_url(&ctx, &product),
                "updated_at": int(&product, "updated_at"),
            }));
        }

        Ok(urls)
    };

    urls().map(|urls| Json(json!({ "urls": urls }))).map_err(failed)
}
