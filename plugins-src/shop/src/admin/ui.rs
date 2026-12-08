//! Builders for the admin screens. FreyaCMS draws them: the shop only describes what is on each.

use serde_json::{Value, json};

use crate::util::Req;

pub fn screen(title: &str, view: Vec<Value>) -> Value {
    json!({ "admin": { "title": title, "view": view } })
}

pub fn with(mut screen: Value, key: &str, value: Value) -> Value {
    screen["admin"][key] = value;
    screen
}

/// The links across the top of each group of screens.
pub fn tabs(req: &Req, group: &str, current: &str) -> Value {
    let all: &[(&str, &str, &str)] = match group {
        "catalog" => &[
            ("Products", "/products", "manage_catalog"),
            ("Categories", "/categories", "manage_catalog"),
            ("Tags", "/tags", "manage_catalog"),
            ("Inventory", "/inventory", "manage_catalog"),
        ],
        "sales" => &[
            ("Orders", "/orders", "manage_orders"),
            ("Abandoned carts", "/carts", "manage_orders"),
            ("Coupons", "/coupons", "manage_shop"),
        ],
        _ => &[
            ("Shipping", "/shipping", "manage_shop"),
            ("Taxes", "/taxes", "manage_shop"),
            ("Locations", "/locations", "manage_shop"),
        ],
    };

    all.iter()
        .filter(|(_, _, capability)| req.can(capability))
        .map(|(label, path, _)| {
            json!({ "label": label, "href": format!("{}{path}", req.ctx.admin), "active": *path == current })
        })
        .collect()
}

pub fn field(name: &str, label: &str, kind: &str) -> Value {
    json!({ "name": name, "label": label, "kind": kind })
}

pub fn wide(mut field: Value) -> Value {
    field["span"] = json!(2);
    field
}

pub fn help(mut field: Value, text: &str) -> Value {
    field["help"] = json!(text);
    field
}

pub fn required(mut field: Value) -> Value {
    field["required"] = json!(true);
    field
}

pub fn select(name: &str, label: &str, options: &[(&str, &str)]) -> Value {
    json!({
        "name": name,
        "label": label,
        "kind": "select",
        "options": options.iter().map(|(value, label)| json!({ "value": value, "label": label })).collect::<Vec<_>>(),
    })
}

pub fn choices(name: &str, label: &str, kind: &str, options: Vec<Value>) -> Value {
    json!({ "name": name, "label": label, "kind": kind, "options": options })
}

pub fn heading(label: &str, help: &str) -> Value {
    json!({ "name": format!("heading_{}", label.to_lowercase().replace(' ', "_")), "label": label, "help": help, "kind": "heading" })
}

pub fn link(text: &str, href: String) -> Value {
    json!({ "text": text, "href": href })
}

pub fn badge(text: &str, tone: &str) -> Value {
    json!({ "text": text, "tone": tone })
}

pub fn go(label: &str, href: String) -> Value {
    json!({ "label": label, "href": href })
}

pub fn primary(label: &str, href: String) -> Value {
    json!({ "label": label, "href": href, "tone": "primary" })
}

pub fn post(label: &str, action: String) -> Value {
    json!({ "label": label, "action": action, "method": "post" })
}

pub fn danger(label: &str, action: String, confirm: &str) -> Value {
    json!({ "label": label, "action": action, "method": "post", "tone": "danger", "confirm": confirm })
}

pub fn notice(tone: &str, text: &str) -> Value {
    json!({ "type": "notice", "tone": tone, "text": text })
}

pub fn pagination(page: u64, per_page: u64, total: i64) -> Value {
    let total = total.max(0) as u64;

    json!({ "page": page, "pages": total.div_ceil(per_page).max(1), "total": total })
}
