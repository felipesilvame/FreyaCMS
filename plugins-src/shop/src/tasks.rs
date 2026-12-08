//! What the shop does on its own, every hour and every day.

use serde_json::{Value, json};

use crate::admin::carts;
use crate::host::{self, Res, int, table, text};
use crate::orders;
use crate::util::Ctx;

pub fn run(ctx: &Ctx, task: &str) -> Res<()> {
    match task {
        "hourly" => {
            follow_up_carts(ctx)?;
            cancel_unpaid_orders(ctx)
        }
        "daily" => tidy(ctx),
        _ => Ok(()),
    }
}

/// Carts nobody touched for a while count as abandoned, and their owner gets one reminder.
fn follow_up_carts(ctx: &Ctx) -> Res<()> {
    let hours = ctx.settings.number("abandoned_cart_hours", 4).clamp(1, 720);
    let stale = table("carts")
        .eq("status", "open")
        .wh("item_count", ">", 0)
        .wh("touched_at", "<", ctx.now - hours * 3600)
        .order("touched_at", "asc")
        .limit(100)
        .get()?;

    // FreyaCMS lets one call queue ten emails, so the rest wait for the next hour.
    let mut reminders = 8;

    for cart in &stale {
        let can_remind = ctx.settings.on("abandoned_cart_emails", true)
            && !text(cart, "email").is_empty()
            && cart["reminded_at"].is_null();
        if can_remind && reminders == 0 {
            continue;
        }

        table("carts")
            .eq("id", int(cart, "id"))
            .update(json!({ "status": "abandoned" }))?;
        host::emit(
            "cart.abandoned",
            json!({
                "cart_id": int(cart, "id"),
                "email": text(cart, "email"),
                "items": int(cart, "item_count"),
                "subtotal": int(cart, "subtotal"),
                "recover_url": ctx.absolute(&format!("{}/recover/{}", ctx.site, text(cart, "recovery_token"))),
            }),
        );

        if can_remind && carts::remind(ctx, cart)? {
            reminders -= 1;
        }
    }

    Ok(())
}

/// Orders nobody paid give their stock back after the time in the settings.
fn cancel_unpaid_orders(ctx: &Ctx) -> Res<()> {
    let hours = ctx.settings.number("cancel_unpaid_after_hours", 0);
    if hours <= 0 {
        return Ok(());
    }

    let overdue: Vec<Value> = table("orders")
        .eq("status", "pending")
        .eq("payment_status", "unpaid")
        .wh("created_at", "<", ctx.now - hours * 3600)
        .order("id", "asc")
        .limit(5)
        .get()?;

    for order in &overdue {
        orders::advance(ctx, order, "canceled", "system", None)?.ok();
    }

    Ok(())
}

fn tidy(ctx: &Ctx) -> Res<()> {
    let year_ago = crate::util::day(ctx.local(ctx.now) - 400 * 86_400);
    table("visits").wh("day", "<", year_ago).delete()?;

    // Empty carts and long-abandoned ones are of no use to anyone.
    let old = table("carts")
        .within("status", vec![json!("open"), json!("abandoned")])
        .wh("touched_at", "<", ctx.now - 90 * 86_400)
        .limit(500)
        .get()?;
    let ids = host::ids(&old, "id");
    if !ids.is_empty() {
        table("cart_items").within("cart_id", ids.clone()).delete()?;
        table("carts").within("id", ids).delete()?;
    }

    Ok(())
}

/// Prepare what the shop stores for the version just installed. `from` is the version the data was
/// last prepared for, and nothing on a first install. Every step must be safe to run twice.
pub fn upgrade(from: Option<&str>) -> Res<()> {
    // A new shop opens with one place to keep stock, so products and pickup have somewhere to point.
    if from.is_none() {
        crate::catalog::default_location()?;
    }

    Ok(())
}
