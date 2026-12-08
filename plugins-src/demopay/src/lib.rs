//! Demo payments: the smallest plugin that extends the Shop plugin.
//!
//! The shop passes values through filters, and this plugin answers them in `on_filter`: it adds a
//! payment method, sends the buyer to "pay", confirms the payment, accepts the provider's webhook,
//! refunds, quotes a courier rate and prints a label. A real gateway does the same with its
//! provider's API in the places marked below, and needs `http` permission for the provider's host.
//! Card numbers never reach the site: the buyer types them on the provider's own page.

use extism_pdk::*;
use serde_json::{Value, json};

#[host_fn]
extern "ExtismHost" {
    fn kv_get(key: String) -> String;
    fn kv_set(key: String, value: String);
}

const METHOD: &str = "demopay";

#[plugin_fn]
pub fn on_filter(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    let settings = &input["settings"];
    let mut value = input["value"].clone();
    let ours = value["method"] == METHOD;

    match input["filter"].as_str().unwrap_or_default() {
        "shop.payment_methods" => {
            let label = match settings["label"].as_str() {
                Some(label) if !label.trim().is_empty() => label,
                _ => "Card (demo)",
            };
            let method = json!({
                "id": METHOD,
                "label": label,
                "description": "A pretend payment. Nobody is charged.",
            });

            match value["methods"].as_array_mut() {
                Some(methods) => methods.push(method),
                None => value["methods"] = json!([method]),
            }
        }
        // A real gateway creates a checkout session with its provider here and returns its URL.
        "shop.payment_start" if ours => {
            let outcome = if settings["decline"] == true {
                "declined"
            } else {
                "approved"
            };
            let back = path_of(value["return_url"].as_str().unwrap_or_default()).to_owned();

            value["reference"] = json!(format!(
                "DEMO-{}",
                value["order"]["number"].as_str().unwrap_or_default()
            ));
            value["redirect"] = json!(format!("{back}?demo={outcome}"));
        }
        // A real gateway asks its provider whether the session was paid. It never trusts the URL.
        "shop.payment_status" if ours => {
            value["status"] = match value["query"]["demo"].as_str() {
                Some("approved") => json!("paid"),
                Some("declined") => json!("failed"),
                _ => json!("pending"),
            };
        }
        // A real gateway checks the provider's signature over the raw body with its secret.
        "shop.payment_webhook" if ours => {
            let secret = settings["webhook_secret"].as_str().unwrap_or_default();
            let signed = !secret.is_empty() && value["headers"]["x-demo-signature"].as_str() == Some(secret);
            let body: Value = serde_json::from_str(value["body"].as_str().unwrap_or_default()).unwrap_or(Value::Null);

            if signed && body["order"].is_string() {
                value["handled"] = json!(true);
                value["order"] = body["order"].clone();
                value["status"] = body["status"].clone();
                value["reference"] = body["reference"].clone();
            }
        }
        "shop.payment_refund" if ours => {
            value["refunded"] = json!(true);
            value["reference"] = json!(format!("DEMO-REFUND-{}", value["order"].as_str().unwrap_or_default()));
        }
        // A real courier plugin asks the courier's API for a live quote.
        "shop.shipping_rates" if settings["express"] != false => {
            let kilograms = (value["weight"].as_i64().unwrap_or(0) + 999) / 1000;
            let rate = json!({
                "id": "demo-express",
                "label": "Demo Express",
                "hint": "Next working day",
                "amount": 1500 + kilograms * 200,
            });

            match value["rates"].as_array_mut() {
                Some(rates) => rates.push(rate),
                None => value["rates"] = json!([rate]),
            }
        }
        "shop.shipping_label" => {
            let number = value["order"]["number"].as_str().unwrap_or_default().to_owned();

            value["carrier"] = json!("Demo Express");
            value["tracking_number"] = json!(format!("DX{number}"));
            value["tracking_url"] = json!(format!("https://example.com/track/DX{number}"));
        }
        // Local rules, like an invoice that needs the buyer's tax number.
        "shop.checkout_validate" if settings["require_tax_id"] == true => {
            if value["input"]["tax_id"].as_str().unwrap_or_default().trim().is_empty() {
                value["errors"]["tax_id"] = json!("Enter your tax ID so we can invoice you.");
            }
        }
        _ => {}
    }

    Ok(Json(json!({ "value": value })))
}

/// The shop announces what happens to orders. An ERP connector would send this one on.
#[plugin_fn]
pub fn on_event(Json(input): Json<Value>) -> FnResult<()> {
    if input["event"] == "shop.order.paid" {
        let count: u64 = unsafe { kv_get("paid_orders".into())? }.parse().unwrap_or(0);

        unsafe {
            kv_set("paid_orders".into(), (count + 1).to_string())?;
            kv_set(
                "last_paid_order".into(),
                input["payload"]["number"].as_str().unwrap_or_default().to_owned(),
            )?;
        }
    }

    Ok(())
}

/// `https://example.com/shop/order/abc/return` as `/shop/order/abc/return`: the demo has no
/// provider to send the buyer to, so it sends them straight back.
fn path_of(url: &str) -> &str {
    let after_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);

    match after_scheme.find('/') {
        Some(index) => &after_scheme[index..],
        None => "/",
    }
}
