//! Products, their prices, and the stock behind them.

use serde_json::{Value, json};

use crate::host::{self, Res, flag, int, table, text};
use crate::mail;
use crate::util::Ctx;

pub struct Price {
    pub regular: i64,
    pub current: i64,
}

impl Price {
    pub fn on_sale(&self) -> bool {
        self.current < self.regular
    }
}

/// What a product costs right now: the variant's own price when it has one, and the sale price
/// while the sale runs.
pub fn price(ctx: &Ctx, product: &Value, variant: Option<&Value>) -> Price {
    let own = variant.and_then(|variant| variant["price"].as_i64());
    let regular = own.unwrap_or_else(|| int(product, "price"));

    let started = product["sale_starts_at"].as_i64().is_none_or(|at| at <= ctx.now);
    let running = product["sale_ends_at"].as_i64().is_none_or(|at| at > ctx.now);
    let sale = product["sale_price"]
        .as_i64()
        .filter(|sale| own.is_none() && started && running && *sale < regular);

    Price {
        regular,
        current: sale.unwrap_or(regular),
    }
}

/// How many can be bought, or `None` when the product isn't counted.
pub fn available(product: &Value, variant: Option<&Value>) -> Option<i64> {
    if !flag(product, "manage_stock") {
        return None;
    }

    Some(match variant {
        Some(variant) => int(variant, "stock"),
        None => int(product, "stock"),
    })
}

pub fn is_variable(product: &Value) -> bool {
    text(product, "kind") == "variable"
}

pub fn is_digital(product: &Value) -> bool {
    text(product, "kind") == "digital"
}

pub fn variants(product_id: i64) -> Res<Vec<Value>> {
    table("variants")
        .eq("product_id", product_id)
        .order("position", "asc")
        .order("id", "asc")
        .get()
}

pub fn active_variants(product_id: i64) -> Res<Vec<Value>> {
    Ok(variants(product_id)?
        .into_iter()
        .filter(|variant| flag(variant, "active"))
        .collect())
}

/// The warehouse stock is taken from first. A shop that never added one gets a main warehouse.
pub fn default_location() -> Res<i64> {
    let locations = table("locations").eq("active", true).order("id", "asc").get()?;

    if let Some(location) = locations
        .iter()
        .find(|location| flag(location, "is_default"))
        .or(locations.first())
    {
        return Ok(int(location, "id"));
    }

    host::insert(
        "locations",
        json!({ "name": "Main warehouse", "code": "main", "is_default": true, "active": true, "is_pickup": false }),
    )
}

/// The active locations, the default one first.
pub fn locations() -> Res<Vec<Value>> {
    default_location()?;

    let mut locations = table("locations").eq("active", true).order("id", "asc").get()?;
    locations.sort_by_key(|location| !flag(location, "is_default"));

    Ok(locations)
}

/// Set how many units one location holds, and bring the product's total in line.
pub fn set_level(
    product_id: i64,
    variant_id: i64,
    location_id: i64,
    quantity: i64,
    reason: &str,
    note: &str,
) -> Res<()> {
    let level = table("stock_levels")
        .eq("product_id", product_id)
        .eq("variant_id", variant_id)
        .eq("location_id", location_id)
        .first()?;

    let before = level.as_ref().map(|level| int(level, "quantity")).unwrap_or(0);
    match level {
        Some(level) => {
            table("stock_levels")
                .eq("id", int(&level, "id"))
                .update(json!({ "quantity": quantity }))?;
        }
        None => {
            host::insert(
                "stock_levels",
                json!({ "product_id": product_id, "variant_id": variant_id, "location_id": location_id, "quantity": quantity }),
            )?;
        }
    }

    if quantity != before {
        record(product_id, variant_id, location_id, quantity - before, reason, "", note)?;
    }

    recount(product_id, variant_id)
}

/// Recompute the totals kept on the product and variant from the per-location levels.
pub fn recount(product_id: i64, variant_id: i64) -> Res<()> {
    if variant_id > 0 {
        let total = table("stock_levels")
            .eq("product_id", product_id)
            .eq("variant_id", variant_id)
            .sum("quantity")?;
        table("variants")
            .eq("id", variant_id)
            .update(json!({ "stock": total }))?;
    }

    let variant_ids = host::ids(&variants(product_id)?, "id");
    let total = if variant_ids.is_empty() {
        table("stock_levels")
            .eq("product_id", product_id)
            .eq("variant_id", 0)
            .sum("quantity")?
    } else {
        table("stock_levels")
            .eq("product_id", product_id)
            .within("variant_id", variant_ids)
            .sum("quantity")?
    };

    table("products")
        .eq("id", product_id)
        .update(json!({ "stock": total }))?;

    Ok(())
}

pub fn record(
    product_id: i64,
    variant_id: i64,
    location_id: i64,
    quantity: i64,
    reason: &str,
    reference: &str,
    note: &str,
) -> Res<()> {
    host::insert(
        "stock_movements",
        json!({
            "product_id": product_id,
            "variant_id": variant_id,
            "location_id": location_id,
            "quantity": quantity,
            "reason": reason,
            "reference": reference,
            "note": note,
        }),
    )?;

    Ok(())
}

/// Take units out of stock for an order. The total is lowered in one guarded statement, so two
/// buyers can never both get the last unit: the slower one changes no row and is told `false`.
///
/// With `strict` off (stock taken when a payment arrives), a shortfall still goes through and the
/// level turns negative, because the customer already paid.
pub fn take(ctx: &Ctx, product: &Value, variant_id: i64, quantity: i64, reference: &str, strict: bool) -> Res<bool> {
    if !flag(product, "manage_stock") || quantity <= 0 {
        return Ok(true);
    }

    let product_id = int(product, "id");
    let guarded = |query: host::Query| {
        if strict {
            query.wh("stock", ">=", quantity)
        } else {
            query
        }
    };

    let taken = if variant_id > 0 {
        let taken = guarded(table("variants").eq("id", variant_id).eq("product_id", product_id))
            .increment(json!({ "stock": -quantity }))?;
        if taken > 0 {
            table("products")
                .eq("id", product_id)
                .increment(json!({ "stock": -quantity }))?;
        }
        taken
    } else {
        guarded(table("products").eq("id", product_id)).increment(json!({ "stock": -quantity }))?
    };

    if taken == 0 {
        return Ok(false);
    }

    let mut left = quantity;
    let order: Vec<i64> = locations()?.iter().map(|location| int(location, "id")).collect();
    let mut levels = table("stock_levels")
        .eq("product_id", product_id)
        .eq("variant_id", variant_id)
        .wh("quantity", ">", 0)
        .get()?;
    levels.sort_by_key(|level| {
        order
            .iter()
            .position(|id| *id == int(level, "location_id"))
            .unwrap_or(usize::MAX)
    });

    for level in &levels {
        if left == 0 {
            break;
        }

        let portion = left.min(int(level, "quantity"));
        let moved = table("stock_levels")
            .eq("id", int(level, "id"))
            .wh("quantity", ">=", portion)
            .increment(json!({ "quantity": -portion }))?;

        if moved > 0 {
            record(
                product_id,
                variant_id,
                int(level, "location_id"),
                -portion,
                "order",
                reference,
                "",
            )?;
            left -= portion;
        }
    }

    // What no location could cover is booked on the default one, so the levels still add up...
    if left > 0 {
        let location = default_location()?;
        host::insert_ignore(
            "stock_levels",
            json!({ "product_id": product_id, "variant_id": variant_id, "location_id": location, "quantity": 0 }),
        )?;
        table("stock_levels")
            .eq("product_id", product_id)
            .eq("variant_id", variant_id)
            .eq("location_id", location)
            .increment(json!({ "quantity": -left }))?;
        record(product_id, variant_id, location, -left, "order", reference, "")?;
    }

    warn_when_low(ctx, product, variant_id, quantity)?;

    Ok(true)
}

/// Put units back where an order took them from: all of them for a cancellation, or `limit` of
/// one product for a partial refund.
pub fn give_back(reference: &str, only: Option<(i64, i64, i64)>, reason: &str) -> Res<()> {
    let movements = table("stock_movements")
        .eq("reference", reference)
        .eq("reason", "order")
        .get()?;

    let mut touched: Vec<(i64, i64)> = Vec::new();
    let mut budget = only.map(|(_, _, quantity)| quantity);

    for movement in &movements {
        let (product_id, variant_id) = (int(movement, "product_id"), int(movement, "variant_id"));
        if only.is_some_and(|(product, variant, _)| product != product_id || variant != variant_id) {
            continue;
        }

        let mut quantity = -int(movement, "quantity");
        if let Some(budget) = budget.as_mut() {
            quantity = quantity.min(*budget);
            *budget -= quantity;
        }
        if quantity <= 0 {
            continue;
        }

        let location = int(movement, "location_id");
        table("stock_levels")
            .eq("product_id", product_id)
            .eq("variant_id", variant_id)
            .eq("location_id", location)
            .increment(json!({ "quantity": quantity }))?;
        record(product_id, variant_id, location, quantity, reason, reference, "")?;

        if !touched.contains(&(product_id, variant_id)) {
            touched.push((product_id, variant_id));
        }
    }

    for (product_id, variant_id) in touched {
        recount(product_id, variant_id)?;
    }

    Ok(())
}

fn warn_when_low(ctx: &Ctx, product: &Value, variant_id: i64, taken: i64) -> Res<()> {
    let threshold = match int(product, "low_stock_threshold") {
        0 => ctx.settings.number("low_stock_threshold", 5),
        own => own,
    };

    let (name, left) = if variant_id > 0 {
        let Some(variant) = host::find("variants", variant_id)? else {
            return Ok(());
        };
        (
            format!("{} ({})", text(product, "name"), text(&variant, "name")),
            int(&variant, "stock"),
        )
    } else {
        let Some(fresh) = host::find("products", int(product, "id"))? else {
            return Ok(());
        };
        (text(product, "name").to_owned(), int(&fresh, "stock"))
    };

    // Only the sale that crosses the line raises the alarm, not every sale below it.
    if left <= threshold && left + taken > threshold {
        let payload = json!({
            "product_id": int(product, "id"),
            "variant_id": variant_id,
            "name": name,
            "sku": text(product, "sku"),
            "stock": left,
            "threshold": threshold,
        });
        host::emit("stock.low", payload);
        mail::low_stock(ctx, &name, left);
    }

    Ok(())
}

pub fn product_url(ctx: &Ctx, product: &Value) -> String {
    format!("{}/product/{}", ctx.site, text(product, "slug"))
}

/// The ids of active products in a category or with a tag.
pub fn linked_products(link_table: &'static str, column: &str, id: i64) -> Res<Vec<Value>> {
    Ok(host::ids(&table(link_table).eq(column, id).get()?, "product_id"))
}

pub fn categories_of(product_id: i64) -> Res<Vec<Value>> {
    let links = table("product_categories").eq("product_id", product_id).get()?;

    table("categories")
        .within("id", host::ids(&links, "category_id"))
        .order("name", "asc")
        .get()
}

pub fn tags_of(product_id: i64) -> Res<Vec<Value>> {
    let links = table("product_tags").eq("product_id", product_id).get()?;

    table("tags")
        .within("id", host::ids(&links, "tag_id"))
        .order("name", "asc")
        .get()
}

/// What the API, events and feeds say about a product.
pub fn resource(ctx: &Ctx, product: &Value) -> Res<Value> {
    let id = int(product, "id");
    let price = price(ctx, product, None);
    let variants: Vec<Value> = variants(id)?
        .iter()
        .map(|variant| {
            json!({
                "id": int(variant, "id"),
                "name": text(variant, "name"),
                "sku": text(variant, "sku"),
                "barcode": text(variant, "barcode"),
                "price": self::price(ctx, product, Some(variant)).current,
                "stock": available(product, Some(variant)),
                "active": flag(variant, "active"),
            })
        })
        .collect();

    Ok(json!({
        "id": id,
        "name": text(product, "name"),
        "slug": text(product, "slug"),
        "kind": text(product, "kind"),
        "status": text(product, "status"),
        "sku": text(product, "sku"),
        "barcode": text(product, "barcode"),
        "summary": text(product, "summary"),
        "price": price.current,
        "regular_price": price.regular,
        "on_sale": price.on_sale(),
        "currency": ctx.settings.currency(),
        "stock": available(product, None),
        "image": image_url(ctx, product),
        "gallery": host::list(product, "gallery"),
        "url": ctx.absolute(&product_url(ctx, product)),
        "categories": categories_of(id)?.iter().map(|category| text(category, "slug").to_owned()).collect::<Vec<_>>(),
        "tags": tags_of(id)?.iter().map(|tag| text(tag, "slug").to_owned()).collect::<Vec<_>>(),
        "variants": variants,
    }))
}

pub fn image_url(ctx: &Ctx, product: &Value) -> Option<String> {
    match text(product, "image") {
        "" => None,
        image => Some(ctx.absolute(image)),
    }
}
