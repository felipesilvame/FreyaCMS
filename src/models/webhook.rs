use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

/// An address outside the site that is told about events as they happen: the site's own
/// (`post.published`) and those plugins announce (`shop.order.paid`).
#[model]
pub struct Webhook {
    pub id: u64,
    pub name: String,
    pub url: String,
    /// Signs every delivery, so the receiver can tell it came from this site.
    #[serde(skip)]
    pub secret: String,
    /// Event names, where a trailing `*` matches the rest: `shop.order.*`, or `*` for everything.
    pub events: Value,
    #[default]
    pub enabled: bool,
    pub last_status: Option<i32>,
    pub last_delivered_at: Option<Timestamp>,
    #[default]
    pub failures: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Webhook {
    pub fn listens_for(&self, event: &str) -> bool {
        self.events
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|pattern| match pattern.strip_suffix('*') {
                Some(prefix) => event.starts_with(prefix),
                None => pattern == event,
            })
    }
}
