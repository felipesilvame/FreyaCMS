//! Orders: placing them, moving them through their life, and paying money back.

use serde_json::{Value, json};

use crate::cart::{Cart, Rate, Totals};
use crate::catalog;
use crate::host::{self, Res, flag, int, table, text};
use crate::mail;
use crate::util::{Ctx, Req, escape, truncate};

pub const STATUSES: [&str; 7] = [
    "pending",
    "paid",
    "processing",
    "shipped",
    "delivered",
    "canceled",
    "refunded",
];

pub fn label(status: &str) -> &'static str {
    match status {
        "pending" => "Pending payment",
        "paid" => "Paid",
        "processing" => "Processing",
        "shipped" => "Shipped",
        "delivered" => "Delivered",
        "canceled" => "Canceled",
        "refunded" => "Refunded",
        "unpaid" => "Unpaid",
        "partially_refunded" => "Partially refunded",
        _ => "Unknown",
    }
}

pub fn tone(status: &str) -> &'static str {
    match status {
        "pending" | "unpaid" | "partially_refunded" => "warning",
        "paid" | "delivered" => "success",
        "processing" | "shipped" => "info",
        "canceled" | "refunded" => "danger",
        _ => "neutral",
    }
}

/// Where an order may go next.
pub fn next_steps(status: &str) -> &'static [&'static str] {
    match status {
        "pending" => &["processing", "canceled"],
        "paid" => &["processing", "shipped", "delivered", "canceled"],
        "processing" => &["shipped", "delivered", "canceled"],
        "shipped" => &["delivered"],
        _ => &[],
    }
}

pub fn url(ctx: &Ctx, order: &Value) -> String {
    format!("{}/order/{}", ctx.site, text(order, "token"))
}

pub fn items(order_id: i64) -> Res<Vec<Value>> {
    table("order_items").eq("order_id", order_id).order("id", "asc").get()
}

pub fn is_pickup(order: &Value) -> bool {
    order["pickup_location_id"].as_i64().is_some_and(|id| id > 0)
}

fn digital_only(items: &[Value]) -> bool {
    !items.is_empty() && items.iter().all(|item| text(item, "kind") == "digital")
}

pub fn note(order_id: i64, kind: &str, status: &str, message: &str, actor: &str) -> Res<()> {
    host::insert(
        "order_events",
        json!({ "order_id": order_id, "kind": kind, "status": status, "message": message, "actor": actor }),
    )?;

    Ok(())
}

/// What the buyer typed at checkout, already checked.
pub struct Details {
    pub email: String,
    pub address: Value,
    pub note: String,
    pub method: String,
    pub method_label: String,
}

/// Turn a cart into an order. Everything here happens in the request's transaction: when a product
/// sells out halfway through, the caller rolls back and no order, stock change or coupon use stays.
pub fn place(
    req: &Req,
    cart: &Cart,
    coupon: Option<&Value>,
    totals: &Totals,
    rate: &Rate,
    details: &Details,
) -> Res<Result<Value, String>> {
    let ctx = &req.ctx;
    let token = host::token()?;

    let id = host::insert(
        "orders",
        json!({
            "number": token,
            "token": token,
            "cart_token": req.visitor(),
            "user_id": req.user_id(),
            "email": details.email,
            "status": "pending",
            "payment_status": "unpaid",
            "payment_method": details.method,
            "payment_label": details.method_label,
            "currency": ctx.settings.currency(),
            "subtotal": totals.subtotal,
            "discount": totals.discount,
            "shipping": totals.shipping,
            "tax": totals.tax,
            "total": totals.total,
            "prices_include_tax": totals.tax_included,
            "coupon_code": coupon.map(|coupon| text(coupon, "code")).unwrap_or_default(),
            "shipping_method": rate.label,
            "shipping_rate": rate.id,
            "pickup_location_id": rate.pickup_location,
            "billing": details.address,
            "note": details.note,
            "day": ctx.today(),
        }),
    )?;
    let number = (1000 + id).to_string();
    table("orders").eq("id", id).update(json!({ "number": number }))?;

    let on_payment = ctx.settings.takes_stock_on_payment();

    for (line, (tax, tax_rate)) in cart.lines.iter().zip(&totals.line_taxes) {
        host::insert(
            "order_items",
            json!({
                "order_id": id,
                "product_id": line.product_id(),
                "variant_id": line.variant_id(),
                "name": truncate(&line.name(), 250),
                "sku": line.sku(),
                "kind": text(&line.product, "kind"),
                "quantity": line.quantity,
                "unit_price": line.unit,
                "total": line.total,
                "tax": tax,
                "tax_rate": tax_rate,
                "download_url": text(&line.product, "download_url"),
            }),
        )?;

        let sold_out = || format!("Sorry, {} just sold out. Your cart was updated.", line.name());

        if on_payment {
            if line.short() {
                return Ok(Err(sold_out()));
            }
        } else if !catalog::take(ctx, &line.product, line.variant_id(), line.quantity, &number, true)? {
            return Ok(Err(sold_out()));
        }

        table("products")
            .eq("id", line.product_id())
            .increment(json!({ "sold": line.quantity }))?;
    }

    if !on_payment {
        table("orders").eq("id", id).update(json!({ "stock_taken": true }))?;
    }

    if let Some(coupon) = coupon {
        let query = table("coupons").eq("id", int(coupon, "id"));
        let counted = match coupon["usage_limit"].as_i64() {
            Some(limit) => query.wh("used", "<", limit),
            None => query,
        }
        .increment(json!({ "used": 1 }))?;

        if counted == 0 {
            return Ok(Err("That coupon has just been used up.".into()));
        }
    }

    table("carts").eq("id", cart.id()).update(json!({
        "status": "ordered",
        "token": format!("{}:{number}", req.visitor()),
        "email": details.email,
    }))?;

    note(id, "status", "pending", "Order placed.", "customer")?;

    let order = host::find("orders", id)?.ok_or("the order was not saved")?;
    let items = items(id)?;

    host::emit("order.created", resource(ctx, &order, &items));
    mail::new_order(ctx, &order, &items);

    Ok(Ok(order))
}

/// Email the customer that the order arrived, with how to pay when that is still up to them.
pub fn confirm(ctx: &Ctx, order: &Value) -> Res<()> {
    let items = items(int(order, "id"))?;
    let intro = match text(order, "payment_method") {
        "bank" => format!(
            "<p>Thank you for your order. It ships once your bank transfer arrives:</p><p>{}</p><p>Use order #{} as the payment reference.</p>",
            escape(&ctx.settings.text("bank_instructions", "")).replace('\n', "<br>"),
            text(order, "number"),
        ),
        "cod" if is_pickup(order) => "<p>Thank you for your order. You pay when you pick it up.</p>".to_owned(),
        "cod" => "<p>Thank you for your order. You pay when it is delivered.</p>".to_owned(),
        _ => "<p>Thank you for your order. We received it and will let you know as it moves along.</p>".to_owned(),
    };

    mail::order_update(ctx, order, &items, "We received your order", &intro);

    Ok(())
}

/// Record a payment. Safe to call twice: a provider that repeats its webhook changes nothing.
pub fn mark_paid(ctx: &Ctx, order: &Value, reference: &str, actor: &str) -> Res<Value> {
    let id = int(order, "id");
    if text(order, "payment_status") != "unpaid" || matches!(text(order, "status"), "canceled" | "refunded") {
        return Ok(order.clone());
    }

    let items = items(id)?;
    let number = text(order, "number");

    if !flag(order, "stock_taken") {
        for item in &items {
            if let Some(product) = host::find("products", int(item, "product_id"))? {
                catalog::take(
                    ctx,
                    &product,
                    int(item, "variant_id"),
                    int(item, "quantity"),
                    number,
                    false,
                )?;
            }
        }
    }

    let status = match text(order, "status") {
        "pending" if digital_only(&items) => "delivered",
        "pending" => "paid",
        other => other,
    };

    let mut changes = json!({
        "payment_status": "paid",
        "paid_at": ctx.now,
        "status": status,
        "stock_taken": true,
    });
    if !reference.is_empty() {
        changes["payment_reference"] = json!(reference);
    }
    if status == "delivered" {
        changes["delivered_at"] = json!(ctx.now);
    }
    table("orders").eq("id", id).update(changes)?;

    note(id, "payment", status, &format!("Payment received. {reference}"), actor)?;

    let order = host::find("orders", id)?.ok_or("the order disappeared")?;
    let downloads = if items.iter().any(|item| !text(item, "download_url").is_empty()) {
        "<p>Your downloads are ready on the order page.</p>"
    } else {
        ""
    };
    let intro = format!("<p>We received your payment. Thank you!</p>{downloads}");

    mail::order_update(ctx, &order, &items, "Payment received", &intro);
    announce(ctx, "order.paid", &order, &items);

    Ok(order)
}

pub struct Tracking {
    pub carrier: String,
    pub number: String,
    pub url: String,
}

/// Move an order to its next status, telling the customer and anything that listens.
pub fn advance(
    ctx: &Ctx,
    order: &Value,
    status: &str,
    actor: &str,
    tracking: Option<Tracking>,
) -> Res<Result<Value, String>> {
    let id = int(order, "id");
    let current = text(order, "status");

    if !next_steps(current).contains(&status) {
        return Ok(Err(format!(
            "An order that is {} can't become {}.",
            label(current).to_lowercase(),
            label(status).to_lowercase()
        )));
    }

    let mut changes = json!({ "status": status });
    match status {
        "shipped" => changes["shipped_at"] = json!(ctx.now),
        "delivered" => changes["delivered_at"] = json!(ctx.now),
        "canceled" => changes["canceled_at"] = json!(ctx.now),
        _ => {}
    }
    if let Some(tracking) = &tracking {
        changes["carrier"] = json!(tracking.carrier);
        changes["tracking_number"] = json!(tracking.number);
        changes["tracking_url"] = json!(tracking.url);
    }

    if status == "canceled" {
        if flag(order, "stock_taken") {
            catalog::give_back(text(order, "number"), None, "cancel")?;
            changes["stock_taken"] = json!(false);
        }
        if !text(order, "coupon_code").is_empty() {
            table("coupons")
                .eq("code", text(order, "coupon_code"))
                .wh("used", ">", 0)
                .increment(json!({ "used": -1 }))?;
        }
    }

    table("orders").eq("id", id).update(changes)?;
    note(
        id,
        "status",
        status,
        &format!("Order {}.", label(status).to_lowercase()),
        actor,
    )?;

    let order = host::find("orders", id)?.ok_or("the order disappeared")?;
    let items = items(id)?;

    let (headline, intro) = match status {
        "processing" => (
            "Your order is being prepared",
            "<p>We are getting your order ready.</p>".to_owned(),
        ),
        "shipped" if is_pickup(&order) => (
            "Your order is ready for pickup",
            format!(
                "<p>You can collect your order: {}.</p>",
                escape(text(&order, "shipping_method"))
            ),
        ),
        "shipped" => ("Your order is on its way", tracking_note(&order)),
        "delivered" => (
            "Your order was delivered",
            "<p>We hope you enjoy it. Thank you for shopping with us.</p>".to_owned(),
        ),
        "canceled" => (
            "Your order was canceled",
            "<p>Your order was canceled. If you already paid, we will be in touch about your refund.</p>".to_owned(),
        ),
        _ => ("Your order was updated", String::new()),
    };
    mail::order_update(ctx, &order, &items, headline, &intro);

    announce(ctx, "order.status_changed", &order, &items);
    match status {
        "shipped" => announce(ctx, "order.shipped", &order, &items),
        "delivered" => announce(ctx, "order.delivered", &order, &items),
        "canceled" => announce(ctx, "order.canceled", &order, &items),
        _ => {}
    }

    Ok(Ok(order))
}

fn tracking_note(order: &Value) -> String {
    let number = text(order, "tracking_number");
    if number.is_empty() {
        return "<p>Your order has shipped.</p>".to_owned();
    }

    let carrier = match text(order, "carrier") {
        "" => String::new(),
        carrier => format!(" with {}", escape(carrier)),
    };
    let link = match text(order, "tracking_url") {
        "" => escape(number),
        url => format!(r#"<a href="{}">{}</a>"#, escape(url), escape(number)),
    };

    format!("<p>Your order has shipped{carrier}. Tracking number: {link}.</p>")
}

/// Pay back all or part of an order, optionally putting the returned units back in stock.
/// `restock` lists `(order item id, quantity)`.
pub fn refund(
    ctx: &Ctx,
    order: &Value,
    amount: i64,
    reason: &str,
    restock: &[(i64, i64)],
    actor: &str,
) -> Res<Result<Value, String>> {
    let id = int(order, "id");
    let refundable = int(order, "total") - int(order, "refunded");

    if text(order, "payment_status") == "unpaid" {
        return Ok(Err(
            "This order hasn't been paid, so there is nothing to refund. Cancel it instead.".into(),
        ));
    }
    if amount <= 0 || amount > refundable {
        return Ok(Err(format!(
            "Refund between {} and {}.",
            ctx.money(1),
            ctx.money(refundable)
        )));
    }

    // A payment provider's plugin sends the money back. Bank transfers and cash are returned by hand.
    let method = text(order, "payment_method");
    let mut reference = String::new();
    let mut by_hand = true;

    if !matches!(method, "bank" | "cod") {
        let answer = host::filter(
            "payment_refund",
            json!({
                "method": method,
                "order": text(order, "number"),
                "reference": text(order, "payment_reference"),
                "amount": amount,
                "currency": text(order, "currency"),
                "refunded": false,
            }),
        );

        if let Some(error) = answer["error"].as_str() {
            return Ok(Err(format!("The payment provider refused the refund: {error}")));
        }
        if answer["refunded"] == true {
            by_hand = false;
            reference = answer["reference"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(190)
                .collect();
        }
    }

    let items = items(id)?;
    let mut restocked = Vec::new();
    for (item_id, quantity) in restock {
        let Some(item) = items.iter().find(|item| int(item, "id") == *item_id) else {
            continue;
        };
        let quantity = (*quantity).min(int(item, "quantity") - int(item, "refunded_quantity"));
        if quantity <= 0 {
            continue;
        }

        if flag(order, "stock_taken") {
            catalog::give_back(
                text(order, "number"),
                Some((int(item, "product_id"), int(item, "variant_id"), quantity)),
                "refund",
            )?;
        }
        table("order_items")
            .eq("id", *item_id)
            .increment(json!({ "refunded_quantity": quantity }))?;
        restocked.push(json!({ "item_id": item_id, "name": text(item, "name"), "quantity": quantity }));
    }

    host::insert(
        "refunds",
        json!({
            "order_id": id,
            "amount": amount,
            "reason": reason,
            "reference": reference,
            "by_hand": by_hand,
            "items": restocked,
        }),
    )?;

    let refunded = int(order, "refunded") + amount;
    let full = refunded >= int(order, "total");
    table("orders").eq("id", id).update(json!({
        "refunded": refunded,
        "payment_status": if full { "refunded" } else { "partially_refunded" },
        "status": if full { "refunded" } else { text(order, "status") },
    }))?;

    let how = if by_hand {
        " Return the money to the customer by hand."
    } else {
        ""
    };
    note(
        id,
        "refund",
        if full { "refunded" } else { text(order, "status") },
        &format!("Refunded {}. {reason}{how}", ctx.money(amount)),
        actor,
    )?;

    let order = host::find("orders", id)?.ok_or("the order disappeared")?;
    let items = self::items(id)?;
    let intro = format!("<p>We refunded {} for your order.</p>", ctx.money(amount));

    mail::order_update(ctx, &order, &items, "Your refund", &intro);

    let mut payload = resource(ctx, &order, &items);
    payload["refund"] = json!({ "amount": amount, "reason": reason, "reference": reference, "by_hand": by_hand });
    host::emit("order.refunded", payload);

    Ok(Ok(order))
}

fn announce(ctx: &Ctx, event: &str, order: &Value, items: &[Value]) {
    host::emit(event, resource(ctx, order, items));
}

/// An order as the API, events and webhooks describe it. Never holds card data: the shop has none.
pub fn resource(ctx: &Ctx, order: &Value, items: &[Value]) -> Value {
    json!({
        "id": int(order, "id"),
        "number": text(order, "number"),
        "status": text(order, "status"),
        "payment_status": text(order, "payment_status"),
        "payment_method": text(order, "payment_method"),
        "payment_reference": text(order, "payment_reference"),
        "currency": text(order, "currency"),
        "subtotal": int(order, "subtotal"),
        "discount": int(order, "discount"),
        "shipping": int(order, "shipping"),
        "tax": int(order, "tax"),
        "total": int(order, "total"),
        "refunded": int(order, "refunded"),
        "prices_include_tax": flag(order, "prices_include_tax"),
        "coupon_code": text(order, "coupon_code"),
        "email": text(order, "email"),
        "customer": order["billing"],
        "note": text(order, "note"),
        "shipping_method": text(order, "shipping_method"),
        "pickup_location_id": order["pickup_location_id"],
        "tracking": {
            "carrier": text(order, "carrier"),
            "number": text(order, "tracking_number"),
            "url": text(order, "tracking_url"),
        },
        "url": ctx.absolute(&url(ctx, order)),
        "placed_at": int(order, "created_at"),
        "paid_at": order["paid_at"],
        "items": items.iter().map(|item| json!({
            "product_id": int(item, "product_id"),
            "variant_id": int(item, "variant_id"),
            "name": text(item, "name"),
            "sku": text(item, "sku"),
            "kind": text(item, "kind"),
            "quantity": int(item, "quantity"),
            "unit_price": int(item, "unit_price"),
            "total": int(item, "total"),
            "tax": int(item, "tax"),
            "tax_rate": int(item, "tax_rate"),
        })).collect::<Vec<_>>(),
    })
}
