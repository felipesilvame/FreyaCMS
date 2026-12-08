//! The product screens: the list, and the form that holds everything about one product.

use serde_json::{Value, json};

use crate::admin::ui;
use crate::catalog;
use crate::host::{self, Res, flag, int, table, text};
use crate::util::{
    Errors, Req, as_bool, as_int, as_text, date_field, decimal, invalid, is_link, parse_date, parse_money,
    redirect_with, slugify, status, truncate,
};

const PER_PAGE: u64 = 25;

pub fn handle(req: &Req, action: &str) -> Res<Value> {
    match action {
        "index" => index(req),
        "new" => form(req, None),
        "edit" => match host::find("products", req.id())? {
            Some(product) => form(req, Some(product)),
            None => Ok(status(404)),
        },
        "store" => save(req, None),
        "update" => match host::find("products", req.id())? {
            Some(product) => save(req, Some(product)),
            None => Ok(status(404)),
        },
        "destroy" => destroy(req),
        _ => Ok(status(404)),
    }
}

fn status_badge(product: &Value) -> Value {
    match text(product, "status") {
        "active" => ui::badge("On sale", "success"),
        "archived" => ui::badge("Archived", "neutral"),
        _ => ui::badge("Draft", "warning"),
    }
}

fn index(req: &Req) -> Res<Value> {
    let ctx = &req.ctx;
    let search: String = req
        .query("q")
        .chars()
        .filter(|c| !matches!(c, '%' | '_'))
        .take(80)
        .collect();
    let state = req.query("status");

    let matching = || {
        table("products")
            .when(matches!(state, "active" | "draft" | "archived"), |query| {
                query.eq("status", state)
            })
            .when(!search.trim().is_empty(), |query| {
                query.any(vec![
                    json!(["name", "like", format!("%{}%", search.trim())]),
                    json!(["sku", "like", format!("%{}%", search.trim())]),
                ])
            })
    };

    let total = matching().count()?;
    let products = matching()
        .order("id", "desc")
        .limit(PER_PAGE)
        .offset((req.page() - 1) * PER_PAGE)
        .get()?;

    let rows: Vec<Value> = products
        .iter()
        .map(|product| {
            let id = int(product, "id");
            let price = catalog::price(ctx, product, None);
            let stock = match catalog::available(product, None) {
                None => json!("Not counted"),
                Some(left) if left <= 0 => ui::badge("Sold out", "danger"),
                Some(left) => json!(left),
            };

            json!({
                "id": id,
                "cells": {
                    "name": {
                        "text": text(product, "name"),
                        "href": format!("{}/products/{id}", ctx.admin),
                        "image": text(product, "image"),
                        "hint": text(product, "kind"),
                    },
                    "sku": text(product, "sku"),
                    "price": if price.on_sale() {
                        json!({ "text": ctx.money(price.current), "hint": format!("was {}", ctx.money(price.regular)) })
                    } else {
                        json!(ctx.money(price.current))
                    },
                    "stock": stock,
                    "status": status_badge(product),
                },
                "actions": [
                    ui::go("Edit", format!("{}/products/{id}", ctx.admin)),
                    json!({ "label": "View", "href": catalog::product_url(ctx, product), "external": true }),
                ],
            })
        })
        .collect();

    let screen = ui::screen(
        "Products",
        vec![json!({
            "type": "table",
            "columns": [
                { "key": "name", "label": "Product" },
                { "key": "sku", "label": "SKU" },
                { "key": "price", "label": "Price", "align": "right" },
                { "key": "stock", "label": "Stock", "align": "right" },
                { "key": "status", "label": "Status" },
            ],
            "rows": rows,
            "empty": "No products yet. Add your first one.",
            "filters": [
                { "name": "q", "label": "Search by name or SKU", "kind": "search", "value": search },
                { "name": "status", "label": "Status", "kind": "select", "value": state, "options": [
                    { "value": "", "label": "Every status" },
                    { "value": "active", "label": "On sale" },
                    { "value": "draft", "label": "Draft" },
                    { "value": "archived", "label": "Archived" },
                ] },
            ],
            "pagination": ui::pagination(req.page(), PER_PAGE, total),
        })],
    );
    let screen = ui::with(screen, "tabs", ui::tabs(req, "catalog", "/products"));

    Ok(ui::with(
        screen,
        "actions",
        json!([
            ui::go("Import", format!("{}/products/import", ctx.admin)),
            ui::primary("Add product", format!("{}/products/new", ctx.admin)),
        ]),
    ))
}

fn form(req: &Req, product: Option<Value>) -> Res<Value> {
    let ctx = &req.ctx;
    let id = product.as_ref().map(|product| int(product, "id")).unwrap_or(0);
    let location = host::find("locations", catalog::default_location()?)?.unwrap_or(Value::Null);
    let stock_label = format!("In stock at {}", text(&location, "name"));

    let options = |table_name: &'static str| -> Res<Vec<Value>> {
        Ok(table(table_name)
            .order("name", "asc")
            .limit(500)
            .get()?
            .iter()
            .map(|row| json!({ "value": int(row, "id").to_string(), "label": text(row, "name") }))
            .collect())
    };
    let posts: Vec<Value> = std::iter::once(json!({ "value": "", "label": "None" }))
        .chain(host::posts().iter().map(|post| {
            json!({ "value": post["id"].as_i64().unwrap_or(0).to_string(), "label": post["title"].as_str().unwrap_or_default() })
        }))
        .collect();

    let fields = vec![
        ui::wide(ui::required(ui::field("name", "Name", "text"))),
        ui::help(
            ui::field("slug", "Slug", "text"),
            "The end of the product's address. Leave empty to make one from the name.",
        ),
        ui::select(
            "status",
            "Status",
            &[("draft", "Draft"), ("active", "On sale"), ("archived", "Archived")],
        ),
        ui::help(
            ui::select(
                "kind",
                "Type",
                &[
                    ("simple", "Simple product"),
                    ("variable", "Product with options (sizes, colors)"),
                    ("digital", "Digital download"),
                ],
            ),
            "Products with options are sold through the variants at the bottom of this form.",
        ),
        ui::field("featured", "Feature this product first in the catalog", "toggle"),
        ui::wide(ui::help(
            ui::field("summary", "Summary", "textarea"),
            "One or two sentences, shown next to the price and to search engines.",
        )),
        ui::wide(ui::help(
            ui::field("description", "Description", "textarea"),
            "Leave an empty line between paragraphs.",
        )),
        ui::heading("Price", ""),
        ui::required(ui::field("price", "Price", "money")),
        ui::select(
            "tax_class",
            "Tax class",
            &[("standard", "Standard"), ("reduced", "Reduced"), ("zero", "Zero rated")],
        ),
        ui::help(
            ui::field("sale_price", "Sale price", "money"),
            "Leave empty when the product isn't on sale.",
        ),
        ui::field("sale_starts_at", "Sale starts", "datetime"),
        ui::field("sale_ends_at", "Sale ends", "datetime"),
        ui::heading("Inventory", ""),
        ui::field("sku", "SKU", "text"),
        ui::help(ui::field("barcode", "Barcode", "text"), "GTIN, EAN, UPC or ISBN."),
        ui::help(
            ui::field("manage_stock", "Count stock for this product", "toggle"),
            "When off, it can always be bought.",
        ),
        ui::help(
            ui::field("stock", &stock_label, "number"),
            "Other locations are set on the Inventory screen. Products with options count stock per variant.",
        ),
        ui::help(
            ui::field("low_stock_threshold", "Low stock alert at", "number"),
            "0 uses the shop's setting.",
        ),
        ui::help(
            ui::field("weight", "Weight (g)", "number"),
            "Used for shipping rates by weight.",
        ),
        ui::heading("Pictures", ""),
        ui::field("image", "Main picture", "image"),
        ui::field("gallery", "More pictures", "images"),
        ui::heading("Catalog", ""),
        ui::choices("categories", "Categories", "checkboxes", options("categories")?),
        ui::choices("tags", "Tags", "checkboxes", options("tags")?),
        ui::help(
            ui::choices("post_id", "Article about this product", "select", posts),
            "A post or page to link from the product. To show the product inside the article, add the Product block to it.",
        ),
        ui::help(
            ui::field("download_url", "Download address", "text"),
            "For digital downloads: where the file is, as a path on this site or an https address. Buyers get it once they have paid.",
        ),
        ui::heading(
            "Variants",
            "For products with options. Each variant has its own stock, and its own price if you set one.",
        ),
        ui::wide(ui::help(
            ui::field("options", "Option names", "text"),
            "What the variants differ in, like Size, Color.",
        )),
        ui::wide(json!({
            "name": "variants",
            "label": "Variants",
            "kind": "rows",
            "add_label": "Add variant",
            "fields": [
                { "name": "id", "label": "", "kind": "hidden" },
                { "name": "name", "label": "Name", "kind": "text", "placeholder": "M / Blue" },
                { "name": "sku", "label": "SKU", "kind": "text" },
                { "name": "barcode", "label": "Barcode", "kind": "text" },
                { "name": "price", "label": "Price", "kind": "money", "placeholder": "Same as product" },
                { "name": "stock", "label": stock_label, "kind": "number" },
                { "name": "active", "label": "On sale", "kind": "toggle" },
            ],
        })),
    ];

    let default_location = int(&location, "id");
    let level = |variant_id: i64| -> Res<i64> {
        Ok(table("stock_levels")
            .eq("product_id", id)
            .eq("variant_id", variant_id)
            .eq("location_id", default_location)
            .first()?
            .map(|level| int(&level, "quantity"))
            .unwrap_or(0))
    };

    let values = match &product {
        None => json!({
            "name": "", "slug": "", "status": "draft", "kind": "simple", "featured": false, "summary": "",
            "description": "", "price": "", "tax_class": "standard", "sale_price": "", "sale_starts_at": "",
            "sale_ends_at": "", "sku": "", "barcode": "", "manage_stock": true, "stock": 0,
            "low_stock_threshold": 0, "weight": 0, "image": "", "gallery": [], "categories": [], "tags": [],
            "post_id": "", "download_url": "", "options": "", "variants": [],
        }),
        Some(product) => {
            let linked = |link_table: &'static str, column: &str| -> Res<Vec<String>> {
                Ok(table(link_table)
                    .eq("product_id", id)
                    .get()?
                    .iter()
                    .map(|link| int(link, column).to_string())
                    .collect())
            };
            let variants = catalog::variants(id)?
                .iter()
                .map(|variant| {
                    Ok(json!({
                        "id": int(variant, "id"),
                        "name": text(variant, "name"),
                        "sku": text(variant, "sku"),
                        "barcode": text(variant, "barcode"),
                        "price": variant["price"].as_i64().map(decimal).unwrap_or_default(),
                        "stock": level(int(variant, "id"))?,
                        "active": flag(variant, "active"),
                    }))
                })
                .collect::<Res<Vec<Value>>>()?;

            json!({
                "name": text(product, "name"),
                "slug": text(product, "slug"),
                "status": text(product, "status"),
                "kind": text(product, "kind"),
                "featured": flag(product, "featured"),
                "summary": text(product, "summary"),
                "description": text(product, "description"),
                "price": decimal(int(product, "price")),
                "tax_class": text(product, "tax_class"),
                "sale_price": product["sale_price"].as_i64().map(decimal).unwrap_or_default(),
                "sale_starts_at": date_field(ctx, product["sale_starts_at"].as_i64()),
                "sale_ends_at": date_field(ctx, product["sale_ends_at"].as_i64()),
                "sku": text(product, "sku"),
                "barcode": text(product, "barcode"),
                "manage_stock": flag(product, "manage_stock"),
                "stock": level(0)?,
                "low_stock_threshold": int(product, "low_stock_threshold"),
                "weight": int(product, "weight"),
                "image": text(product, "image"),
                "gallery": host::list(product, "gallery"),
                "categories": linked("product_categories", "category_id")?,
                "tags": linked("product_tags", "tag_id")?,
                "post_id": product["post_id"].as_i64().filter(|id| *id > 0).map(|id| id.to_string()).unwrap_or_default(),
                "download_url": text(product, "download_url"),
                "options": host::list(product, "options").join(", "),
                "variants": variants,
            })
        }
    };

    let (title, action) = match &product {
        Some(product) => (text(product, "name").to_owned(), format!("{}/products/{id}", ctx.admin)),
        None => ("Add product".to_owned(), format!("{}/products", ctx.admin)),
    };

    let mut form = json!({
        "type": "form",
        "action": action,
        "method": "post",
        "submit": "Save product",
        "columns": 2,
        "fields": fields,
        "values": values,
    });
    if id > 0 {
        form["danger"] = ui::danger(
            "Delete product",
            format!("{}/products/{id}/delete", ctx.admin),
            "Delete this product? Products that were already ordered are archived instead.",
        );
    }

    let screen = ui::screen(&title, vec![form]);
    let screen = ui::with(
        screen,
        "back",
        json!({ "label": "Products", "href": format!("{}/products", ctx.admin) }),
    );

    Ok(match &product {
        Some(product) => ui::with(
            screen,
            "actions",
            json!([{ "label": "View in shop", "href": catalog::product_url(ctx, product), "external": true }]),
        ),
        None => screen,
    })
}

fn save(req: &Req, existing: Option<Value>) -> Res<Value> {
    let ctx = &req.ctx;
    let id = existing.as_ref().map(|product| int(product, "id")).unwrap_or(0);
    let mut errors = Errors::new();

    let name = req.field("name");
    let slug = match slugify(&req.field("slug")) {
        slug if slug.is_empty() => slugify(&name),
        slug => slug,
    };
    if name.is_empty() {
        errors.insert("name".into(), "Enter the product's name.".into());
    } else if slug.is_empty() {
        errors.insert("slug".into(), "The slug needs letters or numbers.".into());
    } else if table("products").eq("slug", slug.as_str()).wh("id", "!=", id).count()? > 0 {
        errors.insert("slug".into(), "Another product already uses that slug.".into());
    }

    let price = parse_money(&req.field("price"));
    if price.is_none() {
        errors.insert("price".into(), "Enter a price, like 19.99.".into());
    }
    let sale_price = match req.field("sale_price").as_str() {
        "" => None,
        typed => match parse_money(typed) {
            Some(sale) if price.is_some_and(|price| sale < price) => Some(sale),
            Some(_) => {
                errors.insert(
                    "sale_price".into(),
                    "The sale price must be lower than the price.".into(),
                );
                None
            }
            None => {
                errors.insert("sale_price".into(), "Enter an amount, like 14.99.".into());
                None
            }
        },
    };
    let mut date = |name: &str| match req.field(name).as_str() {
        "" => None,
        typed => {
            let parsed = parse_date(ctx, typed);
            if parsed.is_none() {
                errors.insert(name.into(), "Enter a date.".into());
            }
            parsed
        }
    };
    let (sale_starts_at, sale_ends_at) = (date("sale_starts_at"), date("sale_ends_at"));

    let kind = match req.field("kind").as_str() {
        kind @ ("variable" | "digital") => kind.to_owned(),
        _ => "simple".to_owned(),
    };
    let state = match req.field("status").as_str() {
        state @ ("active" | "archived") => state.to_owned(),
        _ => "draft".to_owned(),
    };

    let sku = req.field("sku");
    if !sku.is_empty() && table("products").eq("sku", sku.as_str()).wh("id", "!=", id).count()? > 0 {
        errors.insert("sku".into(), "Another product already uses that SKU.".into());
    }

    let download_url = req.field("download_url");
    if !download_url.is_empty() && !is_link(&download_url) {
        errors.insert(
            "download_url".into(),
            "Enter a path on this site or an https address.".into(),
        );
    } else if kind == "digital" && download_url.is_empty() && state == "active" {
        errors.insert(
            "download_url".into(),
            "A digital download needs the address of its file before it goes on sale.".into(),
        );
    }

    let pictures =
        |values: Vec<String>| -> Vec<String> { values.into_iter().filter(|url| is_link(url)).take(12).collect() };
    let image = Some(req.field("image")).filter(|url| is_link(url)).unwrap_or_default();

    let rows = req.rows("variants");
    let mut variants = Vec::new();
    for (index, row) in rows.iter().enumerate().take(100) {
        let variant_name = as_text(&row["name"]);
        if variant_name.is_empty() {
            errors.insert(
                format!("variants.{index}.name"),
                "Name this variant, like M / Blue.".into(),
            );
        }
        let own_price = match as_text(&row["price"]).as_str() {
            "" => None,
            typed => match parse_money(typed) {
                Some(price) => Some(price),
                None => {
                    errors.insert(
                        format!("variants.{index}.price"),
                        "Enter an amount, or leave it empty.".into(),
                    );
                    None
                }
            },
        };

        variants.push((
            as_int(&row["id"]),
            json!({
                "name": variant_name,
                "sku": as_text(&row["sku"]),
                "barcode": as_text(&row["barcode"]),
                "price": own_price,
                "position": index as i64,
                "active": row["active"].is_null() || as_bool(&row["active"]),
            }),
            as_int(&row["stock"]).max(0),
        ));
    }
    if kind == "variable" && variants.is_empty() {
        errors.insert(
            "variants".into(),
            "A product with options needs at least one variant.".into(),
        );
    }
    if kind != "variable" {
        variants.clear();
    }

    if !errors.is_empty() {
        return Ok(invalid(errors));
    }

    let options: Vec<String> = req
        .field("options")
        .split(',')
        .map(|option| option.trim().to_owned())
        .filter(|option| !option.is_empty())
        .take(5)
        .collect();

    let values = json!({
        "name": name,
        "slug": slug,
        "status": state,
        "kind": kind,
        "featured": req.field_on("featured"),
        "summary": truncate(&req.long("summary"), 500),
        "description": req.long("description"),
        "price": price.unwrap_or(0),
        "tax_class": match req.field("tax_class").as_str() {
            class @ ("reduced" | "zero") => class.to_owned(),
            _ => "standard".to_owned(),
        },
        "sale_price": sale_price,
        "sale_starts_at": sale_starts_at,
        "sale_ends_at": sale_ends_at,
        "sku": sku,
        "barcode": req.field("barcode"),
        "manage_stock": req.field_on("manage_stock") && kind != "digital",
        "low_stock_threshold": req.field_int("low_stock_threshold").max(0),
        "weight": req.field_int("weight").max(0),
        "image": image,
        "gallery": pictures(req.field_list("gallery")),
        "post_id": Some(req.field_int("post_id")).filter(|id| *id > 0),
        "download_url": download_url,
        "options": options,
    });

    let id = if id > 0 {
        table("products").eq("id", id).update(values)?;
        id
    } else {
        host::insert("products", values)?
    };

    sync_links(
        "product_categories",
        "category_id",
        "categories",
        id,
        &req.field_list("categories"),
    )?;
    sync_links("product_tags", "tag_id", "tags", id, &req.field_list("tags"))?;

    // Variants: keep the ones that came back, add the new ones, and drop the rest.
    let location = catalog::default_location()?;
    let before = catalog::variants(id)?;
    let mut kept = Vec::new();

    for (variant_id, mut values, stock) in variants {
        let known = before.iter().any(|variant| int(variant, "id") == variant_id);
        let variant_id = if known {
            table("variants").eq("id", variant_id).update(values)?;
            variant_id
        } else {
            values["product_id"] = json!(id);
            host::insert("variants", values)?
        };

        catalog::set_level(id, variant_id, location, stock, "adjust", "Edited on the product")?;
        kept.push(variant_id);
    }
    for variant in before.iter().filter(|variant| !kept.contains(&int(variant, "id"))) {
        let variant_id = int(variant, "id");
        table("variants").eq("id", variant_id).delete()?;
        table("stock_levels")
            .eq("product_id", id)
            .eq("variant_id", variant_id)
            .delete()?;
        table("cart_items").eq("variant_id", variant_id).delete()?;
    }

    if kind == "variable" {
        table("stock_levels")
            .eq("product_id", id)
            .eq("variant_id", 0)
            .delete()?;
        catalog::recount(id, 0)?;
    } else {
        catalog::set_level(
            id,
            0,
            location,
            req.field_int("stock").max(0),
            "adjust",
            "Edited on the product",
        )?;
    }

    if let Some(product) = host::find("products", id)? {
        host::emit("product.saved", catalog::resource(ctx, &product)?);
    }

    Ok(redirect_with(
        &format!("{}/products/{id}", ctx.admin),
        "The product was saved.",
    ))
}

fn sync_links(
    link_table: &'static str,
    column: &str,
    terms: &'static str,
    product_id: i64,
    chosen: &[String],
) -> Res<()> {
    let wanted: Vec<Value> = chosen
        .iter()
        .filter_map(|id| id.parse::<i64>().ok())
        .map(Value::from)
        .collect();
    let existing = host::ids(&table(terms).within("id", wanted).get()?, "id");

    table(link_table).eq("product_id", product_id).delete()?;
    for term in existing {
        host::insert_ignore(link_table, json!({ "product_id": product_id, column: term }))?;
    }

    Ok(())
}

fn destroy(req: &Req) -> Res<Value> {
    let id = req.id();
    let list = format!("{}/products", req.ctx.admin);

    if host::find("products", id)?.is_none() {
        return Ok(status(404));
    }

    // Orders keep pointing at what was bought, so a product with orders is only taken off sale.
    if table("order_items").eq("product_id", id).count()? > 0 {
        table("products").eq("id", id).update(json!({ "status": "archived" }))?;
        return Ok(redirect_with(
            &list,
            "The product has orders, so it was archived instead of deleted.",
        ));
    }

    for link in [
        "variants",
        "product_categories",
        "product_tags",
        "stock_levels",
        "stock_movements",
        "cart_items",
    ] {
        table(link).eq("product_id", id).delete()?;
    }
    table("products").eq("id", id).delete()?;

    Ok(redirect_with(&list, "The product was deleted."))
}
