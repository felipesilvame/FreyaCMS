//! The emails the shop sends: one to the customer whenever an order moves, and a few to the shop.

use serde_json::Value;

use crate::host::{self, int, text};
use crate::orders;
use crate::util::{Ctx, escape};

const FRAME: &str =
    "font-family: Arial, Helvetica, sans-serif; font-size: 15px; line-height: 1.5; color: #1f2937; max-width: 600px";
const CELL: &str = "padding: 8px; border-bottom: 1px solid #e5e7eb";

fn shop_name(ctx: &Ctx) -> String {
    ctx.settings.text("store_name", "Our shop")
}

fn frame(ctx: &Ctx, headline: &str, body: &str) -> String {
    format!(
        r#"<div style="{FRAME}"><h2 style="font-size: 20px; margin: 0 0 12px">{}</h2>{body}<p style="color: #6b7280; font-size: 13px; margin: 24px 0 0">{}</p></div>"#,
        escape(headline),
        escape(&shop_name(ctx)),
    )
}

fn summary(ctx: &Ctx, order: &Value, items: &[Value]) -> String {
    let mut rows = String::new();
    for item in items {
        rows.push_str(&format!(
            r#"<tr><td style="{CELL}">{} × {}</td><td style="{CELL}" align="right">{}</td></tr>"#,
            int(item, "quantity"),
            escape(text(item, "name")),
            ctx.money(int(item, "total")),
        ));
    }

    let mut line = |label: &str, amount: i64, strong: bool| {
        let weight = if strong { "font-weight: bold" } else { "color: #4b5563" };
        rows.push_str(&format!(
            r#"<tr><td style="padding: 8px; {weight}">{label}</td><td style="padding: 8px; {weight}" align="right">{}</td></tr>"#,
            ctx.money(amount),
        ));
    };

    line("Subtotal", int(order, "subtotal"), false);
    if int(order, "discount") > 0 {
        line("Discount", -int(order, "discount"), false);
    }
    if int(order, "shipping") > 0 {
        line("Shipping", int(order, "shipping"), false);
    }
    if int(order, "tax") > 0 {
        let label = if order["prices_include_tax"] == true {
            "Includes tax"
        } else {
            "Tax"
        };
        line(label, int(order, "tax"), false);
    }
    line("Total", int(order, "total"), true);

    format!(
        r#"<table width="100%" cellpadding="0" cellspacing="0" style="border-collapse: collapse; margin: 16px 0">{rows}</table>"#
    )
}

fn button(ctx: &Ctx, order: &Value) -> String {
    format!(
        r#"<p style="margin: 16px 0"><a href="{}" style="background-color: #111827; color: #ffffff; padding: 10px 16px; border-radius: 6px; text-decoration: none">View your order</a></p>"#,
        escape(&ctx.absolute(&orders::url(ctx, order))),
    )
}

/// Tell the customer where their order stands. `intro` is HTML the shop wrote itself.
pub fn order_update(ctx: &Ctx, order: &Value, items: &[Value], headline: &str, intro: &str) {
    let number = text(order, "number");
    let body = format!(
        "<p>Hi {},</p>{intro}{}{}",
        escape(order["billing"]["name"].as_str().unwrap_or("there")),
        summary(ctx, order, items),
        button(ctx, order),
    );

    host::send_mail(
        text(order, "email"),
        &format!("{headline} – order #{number}"),
        &frame(ctx, headline, &body),
    );
}

pub fn new_order(ctx: &Ctx, order: &Value, items: &[Value]) {
    let to = ctx.settings.text("order_email", "");
    let number = text(order, "number");
    let body = format!(
        r#"<p>{} placed order #{number} for {}, paying by {}.</p>{}<p><a href="{}">Open the order</a></p>"#,
        escape(text(order, "email")),
        ctx.money(int(order, "total")),
        escape(text(order, "payment_method")),
        summary(ctx, order, items),
        escape(&ctx.absolute(&format!("{}/orders/{}", ctx.admin, int(order, "id")))),
    );

    host::send_mail(&to, &format!("New order #{number}"), &frame(ctx, "New order", &body));
}

pub fn low_stock(ctx: &Ctx, name: &str, left: i64) {
    let to = ctx.settings.text("order_email", "");
    let body = format!(
        r#"<p><strong>{}</strong> is running low: {left} left in stock.</p><p><a href="{}">Open the inventory</a></p>"#,
        escape(name),
        escape(&ctx.absolute(&format!("{}/inventory", ctx.admin))),
    );

    host::send_mail(&to, &format!("Low stock: {name}"), &frame(ctx, "Low stock", &body));
}

pub fn cart_reminder(ctx: &Ctx, cart: &Value, names: &[String]) {
    let items: String = names.iter().map(|name| format!("<li>{}</li>", escape(name))).collect();
    let link = ctx.absolute(&format!("{}/recover/{}", ctx.site, text(cart, "recovery_token")));
    let body = format!(
        r#"<p>You left something in your cart at {}:</p><ul>{items}</ul><p style="margin: 16px 0"><a href="{}" style="background-color: #111827; color: #ffffff; padding: 10px 16px; border-radius: 6px; text-decoration: none">Return to your cart</a></p><p style="color: #6b7280; font-size: 13px">You are receiving this once because you started a checkout with this address.</p>"#,
        escape(&shop_name(ctx)),
        escape(&link),
    );

    host::send_mail(
        text(cart, "email"),
        "You left something in your cart",
        &frame(ctx, "Still thinking it over?", &body),
    );
}
