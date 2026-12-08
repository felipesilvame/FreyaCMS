//! Carts people filled and left, and the reminders that bring some of them back.

use serde_json::{Value, json};

use crate::admin::ui;
use crate::cart;
use crate::host::{self, Res, flag, int, table, text};
use crate::mail;
use crate::util::{Ctx, Req, redirect_with, status};

pub fn handle(req: &Req, action: &str) -> Res<Value> {
    match action {
        "index" => index(req),
        "remind" => remind_now(req),
        _ => Ok(status(404)),
    }
}

/// Email the owner of a cart once, with a link that brings the cart back.
pub fn remind(ctx: &Ctx, row: &Value) -> Res<bool> {
    if text(row, "email").is_empty() {
        return Ok(false);
    }

    let cart = cart::load(ctx, row.clone())?;
    if cart.lines.is_empty() {
        return Ok(false);
    }

    let names: Vec<String> = cart
        .lines
        .iter()
        .map(|line| format!("{} × {}", line.quantity, line.name()))
        .collect();
    mail::cart_reminder(ctx, row, &names);
    table("carts")
        .eq("id", int(row, "id"))
        .update(json!({ "reminded_at": ctx.now }))?;

    Ok(true)
}

fn index(req: &Req) -> Res<Value> {
    let ctx = &req.ctx;
    let carts = table("carts")
        .within("status", vec![json!("open"), json!("abandoned")])
        .wh("item_count", ">", 0)
        .order("touched_at", "desc")
        .limit(200)
        .get()?;

    let abandoned = table("carts").eq("status", "abandoned").count()?;
    let recovered = table("carts").eq("recovered", true).count()?;
    let ordered_after = table("carts").eq("recovered", true).eq("status", "ordered").count()?;

    let rows: Vec<Value> = carts
        .iter()
        .map(|row| {
            let id = int(row, "id");
            let state = match (text(row, "status"), row["reminded_at"].as_i64()) {
                ("abandoned", Some(_)) => ui::badge("Reminded", "info"),
                ("abandoned", None) => ui::badge("Abandoned", "warning"),
                _ => ui::badge("Open", "neutral"),
            };
            let mut actions = Vec::new();
            if !text(row, "email").is_empty() {
                actions.push(ui::post("Send reminder", format!("{}/carts/{id}/remind", ctx.admin)));
            }

            json!({
                "id": id,
                "cells": {
                    "who": if text(row, "email").is_empty() { json!("Unknown visitor") } else { json!(text(row, "email")) },
                    "items": int(row, "item_count"),
                    "value": ctx.money(int(row, "subtotal")),
                    "seen": ctx.date_time(int(row, "touched_at")),
                    "state": state,
                },
                "actions": actions,
            })
        })
        .collect();

    let screen = ui::screen(
        "Abandoned carts",
        vec![
            json!({ "type": "stats", "items": [
                { "label": "Abandoned", "value": abandoned.to_string(), "hint": "Carts left for longer than the time in the settings" },
                { "label": "Came back", "value": recovered.to_string() },
                { "label": "Ordered after coming back", "value": ordered_after.to_string(), "tone": "good" },
            ] }),
            json!({
                "type": "table",
                "columns": [
                    { "key": "who", "label": "Customer" },
                    { "key": "items", "label": "Items", "align": "right" },
                    { "key": "value", "label": "Value", "align": "right" },
                    { "key": "seen", "label": "Last seen" },
                    { "key": "state", "label": "Status" },
                ],
                "rows": rows,
                "empty": "No carts are waiting.",
            }),
            ui::notice(
                "info",
                "A reminder can only go to carts whose owner entered an email at checkout or was signed in. Each cart is reminded automatically once.",
            ),
        ],
    );

    Ok(ui::with(screen, "tabs", ui::tabs(req, "sales", "/carts")))
}

fn remind_now(req: &Req) -> Res<Value> {
    let list = format!("{}/carts", req.ctx.admin);
    let Some(row) =
        host::find("carts", req.id())?.filter(|row| !flag(row, "recovered") || text(row, "status") != "ordered")
    else {
        return Ok(status(404));
    };

    let message = if remind(&req.ctx, &row)? {
        "The reminder was sent."
    } else {
        "That cart has no email address or is empty."
    };

    Ok(redirect_with(&list, message))
}
