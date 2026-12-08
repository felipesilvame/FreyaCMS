//! The order screens: the list, and one order with everything that can be done to it.

use serde_json::{Value, json};

use crate::admin::ui;
use crate::geo;
use crate::host::{self, Res, int, table, text};
use crate::orders::{self, Tracking};
use crate::util::{Errors, Req, as_int, invalid, is_link, parse_money, redirect_with, status, truncate};

const PER_PAGE: u64 = 25;

pub fn handle(req: &Req, action: &str) -> Res<Value> {
    if action == "index" {
        return index(req);
    }
    if action == "export" {
        return export(req);
    }

    let Some(order) = host::find("orders", req.id())? else {
        return Ok(status(404));
    };

    match action {
        "show" => show(req, &order),
        "status" => change_status(req, &order),
        "paid" => mark_paid(req, &order),
        "refund" => refund(req, &order),
        "note" => add_note(req, &order),
        "label" => label(req, &order),
        _ => Ok(status(404)),
    }
}

fn matching(req: &Req) -> host::Query {
    let search: String = req
        .query("q")
        .chars()
        .filter(|c| !matches!(c, '%' | '_'))
        .take(80)
        .collect();
    let search = search.trim().trim_start_matches('#').to_owned();
    let state = req.query("status");

    table("orders")
        .when(orders::STATUSES.contains(&state), |query| query.eq("status", state))
        .when(!search.is_empty(), |query| {
            query.any(vec![
                json!(["number", "=", search]),
                json!(["email", "like", format!("%{search}%")]),
            ])
        })
}

fn index(req: &Req) -> Res<Value> {
    let ctx = &req.ctx;
    let total = matching(req).count()?;
    let found = matching(req)
        .order("id", "desc")
        .limit(PER_PAGE)
        .offset((req.page() - 1) * PER_PAGE)
        .get()?;

    let rows: Vec<Value> = found
        .iter()
        .map(|order| {
            let href = format!("{}/orders/{}", ctx.admin, int(order, "id"));
            json!({
                "id": int(order, "id"),
                "cells": {
                    "number": ui::link(&format!("#{}", text(order, "number")), href.clone()),
                    "date": ctx.date_time(int(order, "created_at")),
                    "customer": { "text": order["billing"]["name"].as_str().unwrap_or_default(), "hint": text(order, "email") },
                    "status": ui::badge(orders::label(text(order, "status")), orders::tone(text(order, "status"))),
                    "payment": ui::badge(orders::label(text(order, "payment_status")), orders::tone(text(order, "payment_status"))),
                    "total": ctx.money(int(order, "total")),
                },
                "actions": [ui::go("Open", href)],
            })
        })
        .collect();

    let mut statuses = vec![json!({ "value": "", "label": "Every status" })];
    statuses.extend(
        orders::STATUSES
            .iter()
            .map(|status| json!({ "value": status, "label": orders::label(status) })),
    );

    let screen = ui::screen(
        "Orders",
        vec![json!({
            "type": "table",
            "columns": [
                { "key": "number", "label": "Order" },
                { "key": "date", "label": "Placed" },
                { "key": "customer", "label": "Customer" },
                { "key": "status", "label": "Status" },
                { "key": "payment", "label": "Payment" },
                { "key": "total", "label": "Total", "align": "right" },
            ],
            "rows": rows,
            "empty": "No orders yet.",
            "filters": [
                { "name": "q", "label": "Search by number or email", "kind": "search", "value": req.query("q") },
                { "name": "status", "label": "Status", "kind": "select", "value": req.query("status"), "options": statuses },
            ],
            "pagination": ui::pagination(req.page(), PER_PAGE, total),
        })],
    );
    let screen = ui::with(screen, "tabs", ui::tabs(req, "sales", "/orders"));

    Ok(ui::with(
        screen,
        "actions",
        json!([{ "label": "Export as CSV", "href": format!("{}/orders/export.csv", ctx.admin), "external": true }]),
    ))
}

/// The newest thousand orders as a spreadsheet, for the accountant.
fn export(req: &Req) -> Res<Value> {
    let ctx = &req.ctx;
    let quoted = |value: &str| {
        // A leading = + - @ would be run as a formula by a spreadsheet...
        let guarded = if value.starts_with(['=', '+', '-', '@']) {
            format!("'{value}")
        } else {
            value.to_owned()
        };
        format!("\"{}\"", guarded.replace('"', "\"\"").replace(['\n', '\r'], " "))
    };
    let amount = |cents: i64| crate::util::decimal(cents);

    let mut csv = String::from(
        "number,placed,status,payment_status,payment_method,email,name,country,currency,subtotal,discount,shipping,tax,total,refunded,coupon\n",
    );
    for order in table("orders").order("id", "desc").limit(1000).get()? {
        let columns = [
            quoted(text(&order, "number")),
            quoted(&ctx.date_time(int(&order, "created_at"))),
            quoted(text(&order, "status")),
            quoted(text(&order, "payment_status")),
            quoted(text(&order, "payment_method")),
            quoted(text(&order, "email")),
            quoted(order["billing"]["name"].as_str().unwrap_or_default()),
            quoted(order["billing"]["country"].as_str().unwrap_or_default()),
            quoted(text(&order, "currency")),
            amount(int(&order, "subtotal")),
            amount(int(&order, "discount")),
            amount(int(&order, "shipping")),
            amount(int(&order, "tax")),
            amount(int(&order, "total")),
            amount(int(&order, "refunded")),
            quoted(text(&order, "coupon_code")),
        ];
        csv.push_str(&columns.join(","));
        csv.push('\n');
    }

    Ok(json!({ "body": csv, "content_type": "text/csv", "download": format!("orders-{}.csv", ctx.today()) }))
}

fn show(req: &Req, order: &Value) -> Res<Value> {
    let ctx = &req.ctx;
    let id = int(order, "id");
    let here = format!("{}/orders/{id}", ctx.admin);
    let items = orders::items(id)?;
    let current = text(order, "status");
    let unpaid = text(order, "payment_status") == "unpaid";
    let billing = &order["billing"];
    let part = |key: &str| billing[key].as_str().unwrap_or_default().to_owned();

    let item_rows: Vec<Value> = items
        .iter()
        .map(|item| {
            let returned = match int(item, "refunded_quantity") {
                0 => String::new(),
                quantity => format!("{quantity} returned"),
            };
            json!({
                "id": int(item, "id"),
                "cells": {
                    "name": { "text": text(item, "name"), "hint": format!("SKU {} {returned}", text(item, "sku")) },
                    "quantity": int(item, "quantity"),
                    "price": ctx.money(int(item, "unit_price")),
                    "total": ctx.money(int(item, "total")),
                },
            })
        })
        .collect();

    let mut money = vec![json!({ "label": "Subtotal", "value": ctx.money(int(order, "subtotal")) })];
    if int(order, "discount") > 0 {
        let coupon = text(order, "coupon_code");
        money.push(json!({ "label": format!("Discount {coupon}"), "value": ctx.money(-int(order, "discount")) }));
    }
    money.push(json!({ "label": format!("Shipping: {}", text(order, "shipping_method")), "value": ctx.money(int(order, "shipping")) }));
    if int(order, "tax") > 0 {
        let label = if order["prices_include_tax"] == true {
            "Tax (included)"
        } else {
            "Tax"
        };
        money.push(json!({ "label": label, "value": ctx.money(int(order, "tax")) }));
    }
    money.push(json!({ "label": "Total", "value": ctx.money(int(order, "total")) }));
    if int(order, "refunded") > 0 {
        money.push(json!({ "label": "Refunded", "value": ui::badge(&ctx.money(int(order, "refunded")), "danger") }));
    }

    let address = [
        part("company"),
        part("line1"),
        part("line2"),
        format!("{} {} {}", part("postal_code"), part("city"), part("region"))
            .trim()
            .to_owned(),
        geo::country_name(&part("country")).to_owned(),
    ]
    .into_iter()
    .filter(|line| !line.is_empty())
    .collect::<Vec<_>>()
    .join(", ");

    let mut customer = vec![
        json!({ "label": "Name", "value": part("name") }),
        json!({ "label": "Email", "value": text(order, "email") }),
        json!({ "label": "Phone", "value": part("phone") }),
        json!({ "label": "Address", "value": address }),
    ];
    if !part("tax_id").is_empty() {
        customer.push(json!({ "label": "Tax ID", "value": part("tax_id") }));
    }
    if !text(order, "note").is_empty() {
        customer.push(json!({ "label": "Customer's note", "value": text(order, "note") }));
    }

    let mut payment = vec![
        json!({ "label": "Method", "value": text(order, "payment_label") }),
        json!({ "label": "Status", "value": ui::badge(orders::label(text(order, "payment_status")), orders::tone(text(order, "payment_status"))) }),
    ];
    if !text(order, "payment_reference").is_empty() {
        payment.push(json!({ "label": "Reference", "value": text(order, "payment_reference") }));
    }
    if let Some(at) = order["paid_at"].as_i64() {
        payment.push(json!({ "label": "Paid", "value": ctx.date_time(at) }));
    }
    if !text(order, "tracking_number").is_empty() {
        payment.push(json!({ "label": "Tracking", "value": {
            "text": format!("{} {}", text(order, "carrier"), text(order, "tracking_number")),
            "href": Some(text(order, "tracking_url")).filter(|url| !url.is_empty()),
        } }));
    }
    if !text(order, "label_url").is_empty() {
        payment.push(
            json!({ "label": "Shipping label", "value": { "text": "Open label", "href": text(order, "label_url") } }),
        );
    }

    let history: Vec<Value> = table("order_events")
        .eq("order_id", id)
        .order("id", "desc")
        .limit(100)
        .get()?
        .iter()
        .map(|event| {
            json!({
                "id": int(event, "id"),
                "cells": {
                    "when": ctx.date_time(int(event, "created_at")),
                    "what": text(event, "message"),
                    "who": text(event, "actor"),
                },
            })
        })
        .collect();

    let mut actions = Vec::new();

    let steps = orders::next_steps(current);
    if !steps.is_empty() {
        let options: Vec<Value> = steps
            .iter()
            .map(|step| {
                let label = match *step {
                    "shipped" if orders::is_pickup(order) => "Ready for pickup",
                    other => orders::label(other),
                };
                json!({ "value": step, "label": label })
            })
            .collect();

        actions.push(json!({
            "type": "form",
            "title": "Move the order on",
            "description": "The customer gets an email each time the status changes.",
            "action": format!("{here}/status"),
            "submit": "Update status",
            "fields": [
                ui::choices("status", "New status", "select", options),
                ui::help(ui::field("carrier", "Carrier", "text"), "When shipping: who carries the parcel."),
                ui::field("tracking_number", "Tracking number", "text"),
                ui::field("tracking_url", "Tracking link", "url"),
            ],
            "values": {
                "status": steps[0],
                "carrier": text(order, "carrier"),
                "tracking_number": text(order, "tracking_number"),
                "tracking_url": text(order, "tracking_url"),
            },
        }));
    }

    if unpaid && !matches!(current, "canceled" | "refunded") {
        actions.push(json!({
            "type": "form",
            "title": "Record a payment",
            "description": "For a bank transfer that arrived, or cash collected on delivery.",
            "action": format!("{here}/paid"),
            "submit": "Mark as paid",
            "fields": [ui::field("reference", "Reference (optional)", "text")],
            "values": { "reference": "" },
        }));
    }

    let refundable = int(order, "total") - int(order, "refunded");
    if !unpaid && refundable > 0 {
        let restock: Vec<Value> = items
            .iter()
            .filter(|item| int(item, "quantity") > int(item, "refunded_quantity"))
            .map(|item| {
                ui::help(
                    ui::field(
                        &format!("restock_{}", int(item, "id")),
                        &format!("Return to stock: {}", text(item, "name")),
                        "number",
                    ),
                    &format!("Up to {}.", int(item, "quantity") - int(item, "refunded_quantity")),
                )
            })
            .collect();
        let mut fields = vec![
            ui::help(
                ui::required(ui::field("amount", "Amount", "money")),
                &format!("Up to {}.", ctx.money(refundable)),
            ),
            ui::field("reason", "Reason", "text"),
        ];
        let mut values = json!({ "amount": crate::util::decimal(refundable), "reason": "" });
        for (field, item) in restock.iter().zip(
            items
                .iter()
                .filter(|item| int(item, "quantity") > int(item, "refunded_quantity")),
        ) {
            values[format!("restock_{}", int(item, "id"))] = json!(0);
            fields.push(field.clone());
        }

        actions.push(json!({
            "type": "form",
            "title": "Refund",
            "description": "Payments taken by a payment plugin are returned through it. Bank transfers and cash you return yourself.",
            "action": format!("{here}/refund"),
            "submit": "Refund",
            "fields": fields,
            "values": values,
        }));
    }

    actions.push(json!({
        "type": "form",
        "title": "Add a note",
        "description": "Only staff see notes.",
        "action": format!("{here}/note"),
        "submit": "Add note",
        "fields": [ui::field("message", "Note", "textarea")],
        "values": { "message": "" },
    }));

    let mut top = vec![json!({ "label": "Customer's page", "href": orders::url(ctx, order), "external": true })];
    if matches!(current, "paid" | "processing") && !orders::is_pickup(order) {
        top.push(ui::post("Create shipping label", format!("{here}/label")));
    }

    let screen = ui::screen(
        &format!("Order #{}", text(order, "number")),
        vec![json!({
            "type": "columns",
            "columns": [
                [
                    {
                        "type": "table",
                        "title": "Items",
                        "columns": [
                            { "key": "name", "label": "Product" },
                            { "key": "quantity", "label": "Qty", "align": "right" },
                            { "key": "price", "label": "Price", "align": "right" },
                            { "key": "total", "label": "Total", "align": "right" },
                        ],
                        "rows": item_rows,
                    },
                    { "type": "details", "title": "Totals", "items": money },
                    {
                        "type": "table",
                        "title": "History",
                        "columns": [
                            { "key": "when", "label": "When" },
                            { "key": "what", "label": "What happened" },
                            { "key": "who", "label": "By" },
                        ],
                        "rows": history,
                    },
                ],
                [
                    { "type": "details", "title": "Customer", "items": customer },
                    { "type": "details", "title": "Payment and delivery", "items": payment },
                    { "type": "card", "view": actions },
                ],
            ],
        })],
    );
    let screen = ui::with(
        screen,
        "subtitle",
        json!(format!(
            "{} · placed {}",
            orders::label(current),
            ctx.date_time(int(order, "created_at"))
        )),
    );
    let screen = ui::with(
        screen,
        "back",
        json!({ "label": "Orders", "href": format!("{}/orders", ctx.admin) }),
    );

    Ok(ui::with(screen, "actions", json!(top)))
}

fn back(req: &Req, order: &Value, message: &str) -> Value {
    redirect_with(&format!("{}/orders/{}", req.ctx.admin, int(order, "id")), message)
}

fn refused(field: &str, reason: String) -> Value {
    let mut errors = Errors::new();
    errors.insert(field.into(), reason);

    invalid(errors)
}

fn change_status(req: &Req, order: &Value) -> Res<Value> {
    let wanted = req.field("status");
    let tracking_url = req.field("tracking_url");
    if !tracking_url.is_empty() && !is_link(&tracking_url) {
        return Ok(refused(
            "tracking_url",
            "Enter a full address, starting with https://.".into(),
        ));
    }

    let tracking = (wanted == "shipped").then(|| Tracking {
        carrier: truncate(&req.field("carrier"), 100),
        number: truncate(&req.field("tracking_number"), 100),
        url: tracking_url,
    });

    match orders::advance(&req.ctx, order, &wanted, req.user_name(), tracking)? {
        Ok(order) => Ok(back(req, &order, "The order was updated and the customer was told.")),
        Err(reason) => Ok(refused("status", reason)),
    }
}

fn mark_paid(req: &Req, order: &Value) -> Res<Value> {
    if text(order, "payment_status") != "unpaid" {
        return Ok(back(req, order, "This order was already paid."));
    }

    let order = orders::mark_paid(
        &req.ctx,
        order,
        &truncate(&req.field("reference"), 190),
        req.user_name(),
    )?;

    Ok(back(req, &order, "The payment was recorded."))
}

fn refund(req: &Req, order: &Value) -> Res<Value> {
    let Some(amount) = parse_money(&req.field("amount")) else {
        return Ok(refused("amount", "Enter the amount to refund.".into()));
    };

    let restock: Vec<(i64, i64)> = orders::items(int(order, "id"))?
        .iter()
        .map(|item| {
            (
                int(item, "id"),
                as_int(&req.raw["input"][format!("restock_{}", int(item, "id"))]),
            )
        })
        .filter(|(_, quantity)| *quantity > 0)
        .collect();

    match orders::refund(
        &req.ctx,
        order,
        amount,
        &truncate(&req.field("reason"), 200),
        &restock,
        req.user_name(),
    )? {
        Ok(order) => Ok(back(req, &order, "The refund was recorded and the customer was told.")),
        Err(reason) => Ok(refused("amount", reason)),
    }
}

fn add_note(req: &Req, order: &Value) -> Res<Value> {
    let message = truncate(&req.long("message"), 1000);
    if message.is_empty() {
        return Ok(refused("message", "Write the note first.".into()));
    }

    orders::note(
        int(order, "id"),
        "note",
        text(order, "status"),
        &message,
        req.user_name(),
    )?;

    Ok(back(req, order, "Note added."))
}

/// Ask a courier's plugin for a label and a tracking number for this order.
fn label(req: &Req, order: &Value) -> Res<Value> {
    let ctx = &req.ctx;
    let items = orders::items(int(order, "id"))?;
    let answer = host::filter(
        "shipping_label",
        json!({
            "order": orders::resource(ctx, order, &items),
            "origin": { "country": ctx.settings.country(), "region": ctx.settings.region() },
            "tracking_number": null,
        }),
    );

    let Some(number) = answer["tracking_number"].as_str().filter(|number| !number.is_empty()) else {
        return Ok(back(
            req,
            order,
            "No courier plugin answered. Install one, or enter the tracking number by hand when you ship.",
        ));
    };

    let link = |key: &str| {
        answer[key]
            .as_str()
            .filter(|url| is_link(url))
            .unwrap_or_default()
            .to_owned()
    };
    table("orders").eq("id", int(order, "id")).update(json!({
        "carrier": truncate(answer["carrier"].as_str().unwrap_or_default(), 100),
        "tracking_number": truncate(number, 100),
        "tracking_url": link("tracking_url"),
        "label_url": link("label_url"),
    }))?;
    orders::note(
        int(order, "id"),
        "note",
        text(order, "status"),
        &format!("Shipping label created: {number}."),
        req.user_name(),
    )?;

    Ok(back(req, order, "The shipping label was created."))
}
