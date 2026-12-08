//! Shop: a catalog, cart, checkout and order desk for FreyaCMS.
//!
//! FreyaCMS calls the exports at the bottom with JSON and gets JSON back. Everything the shop
//! keeps lives in the tables its manifest declares, and each call runs in one database
//! transaction: an order is placed completely, with its stock taken, or not at all.

mod admin;
mod api;
mod cart;
mod catalog;
mod checkout;
mod geo;
mod host;
mod mail;
mod orders;
mod storefront;
mod tasks;
mod util;
mod views;

use extism_pdk::*;
use serde_json::{Value, json};

use crate::host::{Res, int, table, text};
use crate::util::{Ctx, Req, escape};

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

#[plugin_fn]
pub fn render_block(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    let ctx = Ctx::from(&input);

    block(&ctx, &input)
        .map(|html| Json(json!({ "html": html })))
        .map_err(failed)
}

fn block(ctx: &Ctx, input: &Value) -> Res<String> {
    let data = &input["data"];
    let chosen = || -> Res<Option<Value>> {
        Ok(host::find("products", data["product"].as_i64().unwrap_or(0))?
            .filter(|product| text(product, "status") == "active"))
    };
    let missing = r#"<p class="shop-notice shop-notice-error">Choose a product that is on sale.</p>"#.to_owned();

    match input["block"].as_str().unwrap_or_default() {
        // A whole product page inside a post: the article sells what it writes about.
        "product" => match chosen()? {
            Some(product) => views::product(ctx, &product, true),
            None => Ok(missing),
        },
        "buy_button" => match chosen()? {
            Some(product) => {
                let variants = catalog::active_variants(int(&product, "id"))?;
                let label = match data["label"].as_str().map(str::trim) {
                    Some(label) if !label.is_empty() => label,
                    _ => "Add to cart",
                };
                let price = catalog::price(ctx, &product, None);

                Ok(format!(
                    r#"<div class="shop-buy-box"><p class="shop-buy-box-name"><a href="{}">{}</a> {}</p>{}</div>"#,
                    escape(&catalog::product_url(ctx, &product)),
                    escape(text(&product, "name")),
                    views::price_html(ctx, &price, catalog::is_variable(&product)),
                    views::buy_form(ctx, &product, &variants, label),
                ))
            }
            None => Ok(missing),
        },
        "product_grid" => {
            let count = data["count"]
                .as_f64()
                .map(|count| count as u64)
                .unwrap_or(4)
                .clamp(1, 24);
            let within = match data["category"].as_i64().filter(|id| *id > 0) {
                Some(category) => Some(catalog::linked_products("product_categories", "category_id", category)?),
                None => None,
            };

            let products = table("products")
                .eq("status", "active")
                .when(data["featured_only"] == true, |query| query.eq("featured", true))
                .when(within.is_some(), |query| {
                    query.within("id", within.clone().unwrap_or_default())
                })
                .order("featured", "desc")
                .order("id", "desc")
                .limit(count)
                .get()?;

            let title = match data["title"].as_str().map(str::trim) {
                Some(title) if !title.is_empty() => format!(r#"<h3 class="shop-grid-title">{}</h3>"#, escape(title)),
                _ => String::new(),
            };

            Ok(format!("{title}{}", views::grid(ctx, &products)?))
        }
        _ => Ok(String::new()),
    }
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
