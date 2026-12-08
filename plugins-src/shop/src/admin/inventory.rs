//! Stock, location by location.

use serde_json::{Value, json};

use crate::admin::ui;
use crate::catalog;
use crate::host::{self, Res, flag, int, table, text};
use crate::util::{Req, redirect_with, status, truncate};

pub fn handle(req: &Req, action: &str) -> Res<Value> {
    match action {
        "index" => index(req),
        "edit" => edit(req),
        "update" => update(req),
        _ => Ok(status(404)),
    }
}

fn threshold(req: &Req, product: &Value) -> i64 {
    match int(product, "low_stock_threshold") {
        0 => req.ctx.settings.number("low_stock_threshold", 5),
        own => own,
    }
}

fn index(req: &Req) -> Res<Value> {
    let ctx = &req.ctx;
    let show = req.query("show");
    let locations = catalog::locations()?;

    let products = table("products")
        .eq("manage_stock", true)
        .wh("status", "!=", "archived")
        .order("name", "asc")
        .limit(500)
        .get()?;
    let product_ids = host::ids(&products, "id");
    let variants = table("variants")
        .within("product_id", product_ids.clone())
        .order("position", "asc")
        .get()?;
    let levels = table("stock_levels").within("product_id", product_ids).get()?;

    let mut rows = Vec::new();
    for product in &products {
        let id = int(product, "id");
        let own: Vec<&Value> = variants
            .iter()
            .filter(|variant| int(variant, "product_id") == id)
            .collect();
        let lines: Vec<(i64, String, &str, i64)> = if own.is_empty() {
            vec![(
                0,
                text(product, "name").to_owned(),
                text(product, "sku"),
                int(product, "stock"),
            )]
        } else {
            own.iter()
                .map(|variant| {
                    (
                        int(variant, "id"),
                        format!("{} – {}", text(product, "name"), text(variant, "name")),
                        text(variant, "sku"),
                        int(variant, "stock"),
                    )
                })
                .collect()
        };

        for (variant_id, name, sku, total) in lines {
            let low = total <= threshold(req, product);
            if show == "low" && !low || show == "out" && total > 0 {
                continue;
            }

            let mut cells = json!({
                "name": ui::link(&name, format!("{}/inventory/{id}/{variant_id}", ctx.admin)),
                "sku": sku,
                "total": if total <= 0 {
                    ui::badge("Sold out", "danger")
                } else if low {
                    ui::badge(&format!("{total} – low"), "warning")
                } else {
                    json!(total)
                },
            });
            for location in &locations {
                let quantity = levels
                    .iter()
                    .find(|level| {
                        int(level, "product_id") == id
                            && int(level, "variant_id") == variant_id
                            && int(level, "location_id") == int(location, "id")
                    })
                    .map(|level| int(level, "quantity"))
                    .unwrap_or(0);
                cells[format!("loc_{}", int(location, "id"))] = json!(quantity);
            }

            rows.push(json!({
                "id": format!("{id}-{variant_id}"),
                "cells": cells,
                "actions": [ui::go("Adjust", format!("{}/inventory/{id}/{variant_id}", ctx.admin))],
            }));
        }
    }

    let mut columns = vec![
        json!({ "key": "name", "label": "Product" }),
        json!({ "key": "sku", "label": "SKU" }),
    ];
    columns.extend(locations.iter().map(|location| {
        json!({ "key": format!("loc_{}", int(location, "id")), "label": text(location, "name"), "align": "right" })
    }));
    columns.push(json!({ "key": "total", "label": "Total", "align": "right" }));

    let screen = ui::screen(
        "Inventory",
        vec![json!({
            "type": "table",
            "columns": columns,
            "rows": rows,
            "empty": "Nothing to show. Products appear here when stock is counted for them.",
            "filters": [{ "name": "show", "label": "Show", "kind": "select", "value": show, "options": [
                { "value": "", "label": "Everything" },
                { "value": "low", "label": "Low stock" },
                { "value": "out", "label": "Sold out" },
            ] }],
        })],
    );

    Ok(ui::with(screen, "tabs", ui::tabs(req, "catalog", "/inventory")))
}

fn target(req: &Req) -> Res<Option<(Value, Option<Value>)>> {
    let variant_id: i64 = req.param("variant").parse().unwrap_or(0);
    let Some(product) = host::find("products", req.param("product").parse().unwrap_or(0))? else {
        return Ok(None);
    };
    let variant =
        host::find("variants", variant_id)?.filter(|variant| int(variant, "product_id") == int(&product, "id"));

    if (variant_id > 0) != variant.is_some() || !flag(&product, "manage_stock") {
        return Ok(None);
    }

    Ok(Some((product, variant)))
}

fn edit(req: &Req) -> Res<Value> {
    let ctx = &req.ctx;
    let Some((product, variant)) = target(req)? else {
        return Ok(status(404));
    };
    let (id, variant_id) = (
        int(&product, "id"),
        variant.as_ref().map(|variant| int(variant, "id")).unwrap_or(0),
    );

    let levels = table("stock_levels")
        .eq("product_id", id)
        .eq("variant_id", variant_id)
        .get()?;
    let mut fields = Vec::new();
    let mut values = json!({ "note": "" });

    for location in catalog::locations()? {
        let name = format!("loc_{}", int(&location, "id"));
        let quantity = levels
            .iter()
            .find(|level| int(level, "location_id") == int(&location, "id"))
            .map(|level| int(level, "quantity"))
            .unwrap_or(0);

        fields.push(ui::field(&name, text(&location, "name"), "number"));
        values[name] = json!(quantity);
    }
    fields.push(ui::wide(ui::help(
        ui::field("note", "Reason", "text"),
        "Kept in the stock history: a delivery, a count, damaged goods.",
    )));

    let movements: Vec<Value> = table("stock_movements")
        .eq("product_id", id)
        .eq("variant_id", variant_id)
        .order("id", "desc")
        .limit(50)
        .get()?
        .iter()
        .map(|movement| {
            let change = int(movement, "quantity");
            json!({
                "id": int(movement, "id"),
                "cells": {
                    "when": ctx.date_time(int(movement, "created_at")),
                    "change": ui::badge(&format!("{change:+}"), if change < 0 { "warning" } else { "success" }),
                    "why": format!("{} {} {}", text(movement, "reason"), text(movement, "reference"), text(movement, "note")).trim().to_owned(),
                },
            })
        })
        .collect();

    let title = match &variant {
        Some(variant) => format!("{} – {}", text(&product, "name"), text(variant, "name")),
        None => text(&product, "name").to_owned(),
    };
    let screen = ui::screen(
        &title,
        vec![
            json!({
                "type": "form",
                "title": "Units in stock",
                "action": format!("{}/inventory/{id}/{variant_id}", ctx.admin),
                "submit": "Save stock",
                "columns": 2,
                "fields": fields,
                "values": values,
            }),
            json!({
                "type": "table",
                "title": "Stock history",
                "columns": [
                    { "key": "when", "label": "When" },
                    { "key": "change", "label": "Change", "align": "right" },
                    { "key": "why", "label": "Why" },
                ],
                "rows": movements,
                "empty": "Nothing has moved yet.",
            }),
        ],
    );

    Ok(ui::with(
        screen,
        "back",
        json!({ "label": "Inventory", "href": format!("{}/inventory", ctx.admin) }),
    ))
}

fn update(req: &Req) -> Res<Value> {
    let Some((product, variant)) = target(req)? else {
        return Ok(status(404));
    };
    let (id, variant_id) = (
        int(&product, "id"),
        variant.as_ref().map(|variant| int(variant, "id")).unwrap_or(0),
    );
    let note = truncate(&req.field("note"), 200);

    for location in catalog::locations()? {
        let name = format!("loc_{}", int(&location, "id"));
        if req.has(&name) {
            catalog::set_level(
                id,
                variant_id,
                int(&location, "id"),
                req.field_int(&name),
                "adjust",
                &note,
            )?;
        }
    }

    Ok(redirect_with(&format!("{}/inventory", req.ctx.admin), "Stock updated."))
}
