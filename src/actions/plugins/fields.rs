//! Form data for plugin blocks and settings, cleaned against the fields the manifest declares, so a
//! plugin only ever receives the keys and types it asked for.

use serde_json::{Map, Value, json};

use crate::actions::blocks::{clean_formatted, safe_url};
use crate::support::plugins::{Field, FieldKind};

const MAX_TEXT: usize = 10_000;
const MAX_LIST_ITEMS: usize = 50;

pub fn clean(fields: &[Field], data: &Value) -> Value {
    let mut cleaned = Map::new();

    for field in fields {
        let value = data.get(&field.name).filter(|value| !value.is_null());
        cleaned.insert(field.name.clone(), clean_value(field, value));
    }

    Value::Object(cleaned)
}

/// The values a new block or a fresh settings form starts with.
pub fn defaults(fields: &[Field]) -> Value {
    clean(fields, &Value::Null)
}

fn clean_value(field: &Field, value: Option<&Value>) -> Value {
    let value = value.or(field.default.as_ref());

    match field.kind {
        FieldKind::Text | FieldKind::Textarea => json!(text(value)),
        FieldKind::RichText => json!(clean_formatted(&text(value))),
        FieldKind::Url => json!(safe_url(&text(value))),
        FieldKind::Color => {
            let color = text(value);
            let is_hex =
                color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit());
            json!(if is_hex { color } else { String::new() })
        }
        FieldKind::Select => {
            let choice = text(value);
            let valid = field.options.contains(&choice);
            json!(if valid {
                choice
            } else {
                field.options.first().cloned().unwrap_or_default()
            })
        }
        FieldKind::Toggle => json!(value.and_then(Value::as_bool).unwrap_or(false)),
        FieldKind::Number => json!(value.and_then(Value::as_f64).filter(|n| n.is_finite()).unwrap_or(0.0)),
        FieldKind::Image => {
            let image = value.cloned().unwrap_or_default();
            json!({
                "media_id": image.get("media_id").and_then(Value::as_u64),
                "url": safe_url(image.get("url").and_then(Value::as_str).unwrap_or_default()),
                "alt": image.get("alt").and_then(Value::as_str).unwrap_or_default().chars().take(300).collect::<String>(),
            })
        }
        FieldKind::Reference => json!(value.and_then(Value::as_u64).filter(|id| *id > 0)),
        FieldKind::List => {
            let items = value.and_then(Value::as_array).cloned().unwrap_or_default();
            Value::Array(
                items
                    .iter()
                    .take(MAX_LIST_ITEMS)
                    .map(|item| clean(&field.fields, item))
                    .collect(),
            )
        }
    }
}

fn text(value: Option<&Value>) -> String {
    let text = match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    };

    text.chars().take(MAX_TEXT).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::plugins::Manifest;

    #[test]
    fn data_is_reduced_to_the_declared_fields_and_types() {
        let manifest = Manifest::parse(
            r##"
            slug = "cards"
            name = "Cards"
            version = "1.0.0"
            api = 1

            [[blocks]]
            type = "card"
            label = "Card"
            fields = [
                { name = "title", kind = "text" },
                { name = "body", kind = "rich_text" },
                { name = "link", kind = "url" },
                { name = "tone", kind = "select", options = ["info", "warning"] },
                { name = "color", kind = "color", default = "#ff0000" },
                { name = "items", kind = "list", fields = [{ name = "label", kind = "text" }] },
            ]
            "##,
        )
        .unwrap();

        let data = json!({
            "title": "Hi",
            "body": "<b>ok</b><script>x()</script>",
            "link": "javascript:x()",
            "tone": "danger",
            "items": [{ "label": "One", "extra": true }],
            "unknown": "dropped",
        });

        assert_eq!(
            clean(&manifest.blocks[0].fields, &data),
            json!({
                "title": "Hi",
                "body": "<b>ok</b>",
                "link": "",
                "tone": "info",
                "color": "#ff0000",
                "items": [{ "label": "One" }],
            })
        );
    }
}
