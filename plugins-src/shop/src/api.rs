//! The shop's API, at `/api/x/shop`: the catalog for anyone, orders and stock for systems that
//! hold the API key, and the address payment providers call back.

use serde_json::{Value, json};

use crate::catalog;
use crate::host::{self, Res, int, table, text};
use crate::orders::{self, Tracking};
use crate::util::{Req, as_int, as_text, truncate};

const PER_PAGE: u64 = 20;

fn answer(code: u16, body: Value) -> Value {
    json!({ "status": code, "json": body })
}

fn error(code: u16, message: &str) -> Value {
    json!({ "status": code, "json": { "error": message }, "rollback": true })
}

/// Compare every byte, so the time it takes doesn't give away how much of a guess was right.
fn same(given: &str, expected: &str) -> bool {
    given.len() == expected.len()
        && given
            .bytes()
            .zip(expected.bytes())
            .fold(0, |difference, (a, b)| difference | (a ^ b))
            == 0
}

fn authorized(req: &Req) -> bool {
    let key = req.ctx.settings.text("api_key", "");

    key.len() >= 16 && same(req.raw["bearer"].as_str().unwrap_or_default(), &key)
}

pub fn handle(req: &Req) -> Res<Value> {
    let route = req.route();
    let private = route.starts_with("api.orders") || route == "api.stock";

    if private && !authorized(req) {
        return Ok(error(
            401,
            "Send the shop's API key as a bearer token. Set one of at least 16 characters in the plugin's settings.",
        ));
    }

    match route {
        "api.products" => products(req),
        "api.product" => {
            match host::find("products", req.id())?.filter(|product| text(product, "status") == "active") {
                Some(product) => Ok(answer(200, catalog::resource(&req.ctx, &product)?)),
                None => Ok(error(404, "No such product.")),
            }
        }
        "api.categories" => {
            let categories: Vec<Value> = table("categories")
                .order("position", "asc")
                .order("name", "asc")
                .get()?
                .iter()
                .map(|category| {
                    json!({
                        "id": int(category, "id"),
                        "name": text(category, "name"),
                        "slug": text(category, "slug"),
                        "description": text(category, "description"),
                    })
                })
                .collect();
            Ok(answer(200, json!({ "data": categories })))
        }
        "api.orders" => list_orders(req),
        "api.order" => match find_order(req)? {
            Some(order) => Ok(answer(200, order_resource(req, &order)?)),
            None => Ok(error(404, "No such order.")),
        },
        "api.orders.update" => update_order(req),
        "api.stock" => set_stock(req),
        "api.webhook" => payment_webhook(req),
        _ => Ok(error(404, "Not found.")),
    }
}

fn products(req: &Req) -> Res<Value> {
    let per_page = match req.query("per_page").parse::<u64>() {
        Ok(wanted) => wanted.clamp(1, 100),
        Err(_) => PER_PAGE,
    };
    let search: String = req
        .query("q")
        .chars()
        .filter(|c| !matches!(c, '%' | '_'))
        .take(80)
        .collect();
    let category = match req.query("category") {
        "" => None,
        slug => match table("categories").eq("slug", slug).first()? {
            Some(category) => Some(catalog::linked_products(
                "product_categories",
                "category_id",
                int(&category, "id"),
            )?),
            None => Some(Vec::new()),
        },
    };

    let matching = || {
        table("products")
            .eq("status", "active")
            .when(!search.trim().is_empty(), |query| {
                query.wh("name", "like", format!("%{}%", search.trim()))
            })
            .when(category.is_some(), |query| {
                query.within("id", category.clone().unwrap_or_default())
            })
    };

    let total = matching().count()?;
    let data = matching()
        .order("id", "asc")
        .limit(per_page)
        .offset((req.page() - 1) * per_page)
        .get()?
        .iter()
        .map(|product| catalog::resource(&req.ctx, product))
        .collect::<Res<Vec<Value>>>()?;

    Ok(answer(
        200,
        json!({ "data": data, "page": req.page(), "per_page": per_page, "total": total }),
    ))
}

fn order_resource(req: &Req, order: &Value) -> Res<Value> {
    Ok(orders::resource(&req.ctx, order, &orders::items(int(order, "id"))?))
}

fn find_order(req: &Req) -> Res<Option<Value>> {
    table("orders").eq("number", req.param("number")).first()
}

fn list_orders(req: &Req) -> Res<Value> {
    let state = req.query("status");
    let since: i64 = req.query("updated_since").parse().unwrap_or(0);

    let matching = || {
        table("orders")
            .when(orders::STATUSES.contains(&state), |query| query.eq("status", state))
            .when(since > 0, |query| query.wh("updated_at", ">=", since))
    };

    let total = matching().count()?;
    let data = matching()
        .order("id", "desc")
        .limit(PER_PAGE)
        .offset((req.page() - 1) * PER_PAGE)
        .get()?
        .iter()
        .map(|order| order_resource(req, order))
        .collect::<Res<Vec<Value>>>()?;

    Ok(answer(
        200,
        json!({ "data": data, "page": req.page(), "per_page": PER_PAGE, "total": total }),
    ))
}

/// `{"paid": true, "reference": "…"}` records a payment, and `{"status": "shipped", …}` moves
/// the order on, as a warehouse system does when a parcel leaves.
fn update_order(req: &Req) -> Res<Value> {
    let Some(mut order) = find_order(req)? else {
        return Ok(error(404, "No such order."));
    };
    let input = &req.raw["input"];

    if input["paid"] == true {
        order = orders::mark_paid(&req.ctx, &order, &truncate(&as_text(&input["reference"]), 190), "API")?;
    }

    let wanted = as_text(&input["status"]);
    if !wanted.is_empty() && wanted != text(&order, "status") {
        let tracking = (wanted == "shipped").then(|| Tracking {
            carrier: truncate(&as_text(&input["carrier"]), 100),
            number: truncate(&as_text(&input["tracking_number"]), 100),
            url: Some(as_text(&input["tracking_url"]))
                .filter(|url| url.starts_with("https://"))
                .unwrap_or_default(),
        });

        order = match orders::advance(&req.ctx, &order, &wanted, "API", tracking)? {
            Ok(order) => order,
            Err(reason) => return Ok(error(422, &reason)),
        };
    }

    Ok(answer(200, order_resource(req, &order)?))
}

/// `{"sku": "TSHIRT-M", "quantity": 12, "location": "main"}`: what an ERP sends after a stock count.
fn set_stock(req: &Req) -> Res<Value> {
    let input = &req.raw["input"];
    let sku = as_text(&input["sku"]);
    if sku.is_empty() || !input["quantity"].is_number() {
        return Ok(error(422, "Send a sku and a quantity."));
    }

    let variant = table("variants").eq("sku", sku.as_str()).first()?;
    let product = match &variant {
        Some(variant) => host::find("products", int(variant, "product_id"))?,
        None => table("products").eq("sku", sku.as_str()).first()?,
    };
    let Some(product) = product else {
        return Ok(error(404, "No product or variant has that SKU."));
    };

    let location = match as_text(&input["location"]).as_str() {
        "" => catalog::default_location()?,
        code => match table("locations").eq("code", code).first()? {
            Some(location) => int(&location, "id"),
            None => return Ok(error(404, "No location has that code.")),
        },
    };

    let variant_id = variant.as_ref().map(|variant| int(variant, "id")).unwrap_or(0);
    catalog::set_level(
        int(&product, "id"),
        variant_id,
        location,
        as_int(&input["quantity"]),
        "adjust",
        "Set through the API",
    )?;

    let fresh = host::find("products", int(&product, "id"))?.unwrap_or(product);
    let total = match variant_id {
        0 => int(&fresh, "stock"),
        id => host::find("variants", id)?
            .map(|variant| int(&variant, "stock"))
            .unwrap_or(0),
    };

    Ok(answer(200, json!({ "sku": sku, "stock": total })))
}

/// A payment provider calling back. The shop can't know a provider's signature scheme, so the
/// provider's plugin checks the call and says which order it settles. Unless a plugin vouches
/// for the call, nothing changes.
fn payment_webhook(req: &Req) -> Res<Value> {
    let method = req.param("method");
    let verdict = host::filter(
        "payment_webhook",
        json!({
            "method": method,
            "body": req.raw["body"],
            "headers": req.raw["headers"],
            "query": req.raw["query"],
            "handled": false,
            "order": null,
            "status": null,
            "reference": null,
        }),
    );

    if verdict["handled"] != true {
        return Ok(error(400, "No payment plugin accepted this call."));
    }

    let number = as_text(&verdict["order"]);
    let Some(order) = table("orders").eq("number", number.as_str()).first()? else {
        return Ok(error(404, "No such order."));
    };
    if text(&order, "payment_method") != method {
        return Ok(error(409, "That order is paid another way."));
    }

    let reference = truncate(&as_text(&verdict["reference"]), 190);
    match verdict["status"].as_str() {
        Some("paid") => {
            orders::mark_paid(&req.ctx, &order, &reference, method)?;
        }
        Some("failed") => {
            orders::note(
                int(&order, "id"),
                "payment",
                text(&order, "status"),
                &format!("Payment failed. {reference}"),
                method,
            )?;
        }
        Some(other) => {
            let message = format!("Payment provider reported \"{}\". {reference}", truncate(other, 40));
            orders::note(int(&order, "id"), "payment", text(&order, "status"), &message, method)?;
        }
        None => {}
    }

    Ok(answer(200, json!({ "received": true })))
}
