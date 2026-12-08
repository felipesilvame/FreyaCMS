//! The numbers a shop owner looks at first: sales, orders, and what is running out.

use serde_json::{Value, json};

use crate::admin::ui;
use crate::host::{self, Res, int, table, text};
use crate::orders;
use crate::util::{Req, days_ago};

pub fn show(req: &Req) -> Res<Value> {
    let ctx = &req.ctx;
    let days: i64 = match req.query("days") {
        "7" => 7,
        "90" => 90,
        "365" => 365,
        _ => 30,
    };
    let since = days_ago(ctx, days - 1);

    let earning = || {
        table("orders")
            .wh("day", ">=", since.as_str())
            .within("payment_status", vec![json!("paid"), json!("partially_refunded")])
    };

    let by_day = earning().aggregate(
        json!([
            { "fn": "sum", "column": "total", "as": "gross" },
            { "fn": "sum", "column": "refunded", "as": "returned" },
            { "fn": "count", "as": "orders" },
        ]),
        &["day"],
    )?;
    let sales: i64 = by_day.iter().map(|row| int(row, "gross") - int(row, "returned")).sum();
    let paid_orders: i64 = by_day.iter().map(|row| int(row, "orders")).sum();
    let placed = table("orders")
        .wh("day", ">=", since.as_str())
        .wh("status", "!=", "canceled")
        .count()?;
    let visitors = table("visits").wh("day", ">=", since.as_str()).count()?;

    let average = if paid_orders > 0 { sales / paid_orders } else { 0 };
    let conversion = if visitors > 0 {
        let rate = placed * 10_000 / visitors;
        format!("{}.{:02}%", rate / 100, rate % 100)
    } else {
        "–".to_owned()
    };

    // One bar per day, or per week once there are too many days to read.
    let step = if days > 90 { 7 } else { 1 };
    let mut points = Vec::new();
    let mut offset = days - 1;
    while offset >= 0 {
        let from = days_ago(ctx, offset);
        let to = days_ago(ctx, (offset - step + 1).max(0));
        let amount: i64 = by_day
            .iter()
            .filter(|row| text(row, "day") >= from.as_str() && text(row, "day") <= to.as_str())
            .map(|row| int(row, "gross") - int(row, "returned"))
            .sum();

        points.push(json!({ "label": &from[5..], "value": amount as f64 / 100.0, "display": ctx.money(amount) }));
        offset -= step;
    }

    let paid_ids = host::ids(&earning().order("id", "desc").limit(1000).get()?, "id");
    let mut top = table("order_items").within("order_id", paid_ids).aggregate(
        json!([
            { "fn": "sum", "column": "quantity", "as": "units" },
            { "fn": "sum", "column": "total", "as": "revenue" },
        ]),
        &["product_id", "name"],
    )?;
    top.sort_by_key(|row| -int(row, "revenue"));
    let top: Vec<Value> = top
        .iter()
        .take(8)
        .map(|row| {
            json!({
                "id": format!("{}-{}", int(row, "product_id"), text(row, "name")),
                "cells": {
                    "name": ui::link(text(row, "name"), format!("{}/products/{}", ctx.admin, int(row, "product_id"))),
                    "units": int(row, "units"),
                    "revenue": ctx.money(int(row, "revenue")),
                },
            })
        })
        .collect();

    let counted = table("products")
        .eq("manage_stock", true)
        .eq("status", "active")
        .limit(1000)
        .get()?;
    let default_threshold = ctx.settings.number("low_stock_threshold", 5);
    let limit = |product: &Value| match int(product, "low_stock_threshold") {
        0 => default_threshold,
        own => own,
    };
    let out = counted.iter().filter(|product| int(product, "stock") <= 0).count();
    let low: Vec<&Value> = counted
        .iter()
        .filter(|product| int(product, "stock") > 0 && int(product, "stock") <= limit(product))
        .collect();
    let healthy = counted.len() - out - low.len();

    let mut running_out: Vec<&Value> = counted
        .iter()
        .filter(|product| int(product, "stock") <= limit(product))
        .collect();
    running_out.sort_by_key(|product| int(product, "stock"));
    let running_out: Vec<Value> = running_out
        .iter()
        .take(10)
        .map(|product| {
            let left = int(product, "stock");
            json!({
                "id": int(product, "id"),
                "cells": {
                    "name": ui::link(text(product, "name"), format!("{}/inventory/{}/0", ctx.admin, int(product, "id"))),
                    "sku": text(product, "sku"),
                    "left": if left <= 0 { ui::badge("Sold out", "danger") } else { ui::badge(&left.to_string(), "warning") },
                },
            })
        })
        .collect();

    let waiting = table("orders")
        .within("status", vec![json!("paid"), json!("processing")])
        .count()?;
    let recent: Vec<Value> = table("orders")
        .order("id", "desc")
        .limit(8)
        .get()?
        .iter()
        .map(|order| {
            json!({
                "id": int(order, "id"),
                "cells": {
                    "number": ui::link(&format!("#{}", text(order, "number")), format!("{}/orders/{}", ctx.admin, int(order, "id"))),
                    "customer": order["billing"]["name"].as_str().unwrap_or_default(),
                    "status": ui::badge(orders::label(text(order, "status")), orders::tone(text(order, "status"))),
                    "total": ctx.money(int(order, "total")),
                },
            })
        })
        .collect();

    let range = |value: i64, label: &str| json!({ "label": label, "href": format!("{}?days={value}", ctx.admin), "tone": if value == days { "primary" } else { "secondary" } });

    let screen = ui::screen(
        "Shop",
        vec![
            json!({ "type": "actions", "items": [range(7, "7 days"), range(30, "30 days"), range(90, "90 days"), range(365, "12 months")] }),
            json!({ "type": "stats", "items": [
                { "label": "Sales", "value": ctx.money(sales), "hint": "Paid orders, after refunds" },
                { "label": "Orders", "value": placed.to_string(), "hint": format!("{paid_orders} paid") },
                { "label": "Average order", "value": ctx.money(average) },
                { "label": "Conversion rate", "value": conversion, "hint": format!("{visitors} visitors") },
                { "label": "To ship", "value": waiting.to_string(), "href": format!("{}/orders?status=paid", ctx.admin), "tone": if waiting > 0 { "bad" } else { "neutral" } },
            ] }),
            json!({ "type": "chart", "title": format!("Sales, last {days} days"), "kind": "bar", "points": points }),
            json!({ "type": "columns", "columns": [
                [{
                    "type": "table",
                    "title": "Best sellers",
                    "columns": [
                        { "key": "name", "label": "Product" },
                        { "key": "units", "label": "Sold", "align": "right" },
                        { "key": "revenue", "label": "Sales", "align": "right" },
                    ],
                    "rows": top,
                    "empty": "No paid orders in this period.",
                }, {
                    "type": "table",
                    "title": "Latest orders",
                    "columns": [
                        { "key": "number", "label": "Order" },
                        { "key": "customer", "label": "Customer" },
                        { "key": "status", "label": "Status" },
                        { "key": "total", "label": "Total", "align": "right" },
                    ],
                    "rows": recent,
                    "empty": "No orders yet.",
                }],
                [{
                    "type": "stats",
                    "items": [
                        { "label": "In stock", "value": healthy.to_string(), "tone": "good" },
                        { "label": "Running low", "value": low.len().to_string(), "tone": if low.is_empty() { "neutral" } else { "bad" } },
                        { "label": "Sold out", "value": out.to_string(), "tone": if out == 0 { "neutral" } else { "bad" } },
                    ],
                }, {
                    "type": "table",
                    "title": "Running out",
                    "columns": [
                        { "key": "name", "label": "Product" },
                        { "key": "sku", "label": "SKU" },
                        { "key": "left", "label": "Left", "align": "right" },
                    ],
                    "rows": running_out,
                    "empty": "Everything is well stocked.",
                }],
            ] }),
        ],
    );

    Ok(screen)
}
