//! Everything the shop asks FreyaCMS to do: its database tables, email, events, and the filters
//! other plugins answer. One host function carries every request as JSON.

use extism_pdk::*;
use serde_json::{Value, json};

#[host_fn]
extern "ExtismHost" {
    fn host_call(request: String) -> String;
}

pub type Res<T> = Result<T, String>;

pub fn ask(request: Value) -> Res<Value> {
    let answer = unsafe { host_call(request.to_string()) }.map_err(|error| error.to_string())?;
    let mut answer: Value = serde_json::from_str(&answer).map_err(|error| error.to_string())?;

    match answer.get("error").and_then(Value::as_str) {
        Some(error) => Err(error.to_owned()),
        None => Ok(answer["ok"].take()),
    }
}

/// A query on one of the shop's tables.
pub struct Query {
    table: &'static str,
    conditions: Vec<Value>,
    order: Vec<Value>,
    limit: Option<u64>,
    offset: u64,
}

pub fn table(name: &'static str) -> Query {
    Query {
        table: name,
        conditions: Vec::new(),
        order: Vec::new(),
        limit: None,
        offset: 0,
    }
}

impl Query {
    pub fn wh(mut self, column: &str, operator: &str, value: impl Into<Value>) -> Self {
        self.conditions.push(json!([column, operator, value.into()]));
        self
    }

    pub fn eq(self, column: &str, value: impl Into<Value>) -> Self {
        self.wh(column, "=", value)
    }

    pub fn within(self, column: &str, values: Vec<Value>) -> Self {
        self.wh(column, "in", Value::Array(values))
    }

    /// Rows matching any of these conditions.
    pub fn any(mut self, conditions: Vec<Value>) -> Self {
        self.conditions.push(json!({ "or": conditions }));
        self
    }

    pub fn when(self, apply: bool, change: impl FnOnce(Self) -> Self) -> Self {
        if apply { change(self) } else { self }
    }

    pub fn order(mut self, column: &str, direction: &str) -> Self {
        self.order.push(json!([column, direction]));
        self
    }

    pub fn limit(mut self, limit: u64) -> Self {
        self.limit = Some(limit);
        self
    }

    pub fn offset(mut self, offset: u64) -> Self {
        self.offset = offset;
        self
    }

    fn request(&self, operation: &str) -> Value {
        let mut request = json!({ "op": operation, "table": self.table, "where": self.conditions });
        if !self.order.is_empty() {
            request["order"] = json!(self.order);
        }
        if let Some(limit) = self.limit {
            request["limit"] = json!(limit);
        }
        if self.offset > 0 {
            request["offset"] = json!(self.offset);
        }

        request
    }

    pub fn get(self) -> Res<Vec<Value>> {
        let mut answer = ask(self.request("db.select"))?;

        Ok(match answer["rows"].take() {
            Value::Array(rows) => rows,
            _ => Vec::new(),
        })
    }

    pub fn first(self) -> Res<Option<Value>> {
        Ok(self.limit(1).get()?.into_iter().next())
    }

    pub fn count(self) -> Res<i64> {
        let rows = self.aggregate(json!([{ "fn": "count", "as": "n" }]), &[])?;

        Ok(rows.first().map(|row| int(row, "n")).unwrap_or(0))
    }

    pub fn sum(self, column: &str) -> Res<i64> {
        let rows = self.aggregate(json!([{ "fn": "sum", "column": column, "as": "n" }]), &[])?;

        Ok(rows.first().map(|row| int(row, "n")).unwrap_or(0))
    }

    pub fn aggregate(self, select: Value, group: &[&str]) -> Res<Vec<Value>> {
        let mut request = self.request("db.aggregate");
        request["select"] = select;
        if !group.is_empty() {
            request["group"] = json!(group);
        }

        let mut answer = ask(request)?;

        Ok(match answer["rows"].take() {
            Value::Array(rows) => rows,
            _ => Vec::new(),
        })
    }

    pub fn update(self, set: Value) -> Res<i64> {
        let mut request = self.request("db.update");
        request["set"] = set;
        self.write(request)
    }

    /// Add to integer columns inside the statement. With a guard in the conditions
    /// (`stock >= 2`), nobody else can take the same units in between.
    pub fn increment(self, changes: Value) -> Res<i64> {
        let mut request = self.request("db.update");
        request["increment"] = changes;
        self.write(request)
    }

    pub fn delete(self) -> Res<i64> {
        let request = self.request("db.delete");
        self.write(request)
    }

    fn write(&self, mut request: Value) -> Res<i64> {
        if self.conditions.is_empty() {
            request["all"] = json!(true);
        }

        Ok(ask(request)?["affected"].as_i64().unwrap_or(0))
    }
}

pub fn insert(table: &str, values: Value) -> Res<i64> {
    let answer = ask(json!({ "op": "db.insert", "table": table, "values": values }))?;

    answer["id"]
        .as_i64()
        .ok_or_else(|| "the insert returned no id".to_owned())
}

/// Insert unless a unique key already holds these values. Says whether a row was added.
pub fn insert_ignore(table: &str, values: Value) -> Res<bool> {
    let answer = ask(json!({ "op": "db.insert", "table": table, "values": values, "on_conflict": "ignore" }))?;

    Ok(answer["inserted"] == true)
}

pub fn find(table_name: &'static str, id: i64) -> Res<Option<Value>> {
    if id <= 0 {
        return Ok(None);
    }

    table(table_name).eq("id", id).first()
}

pub fn send_mail(to: &str, subject: &str, html: &str) {
    if to.is_empty() {
        return;
    }
    if let Err(error) = ask(json!({ "op": "mail.send", "to": to, "subject": subject, "html": html })) {
        log(&format!("email to a customer could not be queued: {error}"));
    }
}

pub fn emit(event: &str, payload: Value) {
    if let Err(error) = ask(json!({ "op": "event.emit", "event": event, "payload": payload })) {
        log(&format!("event {event} could not be announced: {error}"));
    }
}

/// Pass a value through the plugins that extend the shop. Without any, it comes back unchanged.
pub fn filter(name: &str, value: Value) -> Value {
    match ask(json!({ "op": "filter.apply", "name": name, "value": value.clone() })) {
        Ok(mut answer) => answer["value"].take(),
        Err(_) => value,
    }
}

pub fn token() -> Res<String> {
    Ok(ask(json!({ "op": "random.token" }))?["token"]
        .as_str()
        .unwrap_or_default()
        .to_owned())
}

pub fn posts() -> Vec<Value> {
    match ask(json!({ "op": "posts.list" })) {
        Ok(Value::Object(mut answer)) => match answer.remove("posts") {
            Some(Value::Array(posts)) => posts,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The site's page templates: pages marked as templates, which can frame the shop's pages.
pub fn templates() -> Vec<Value> {
    listed("templates.list", "templates")
}

pub fn menus() -> Vec<Value> {
    listed("menus.list", "menus")
}

fn listed(operation: &str, key: &str) -> Vec<Value> {
    match ask(json!({ "op": operation })) {
        Ok(Value::Object(mut answer)) => match answer.remove(key) {
            Some(Value::Array(rows)) => rows,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The shop's own blocks inside a page template, as `{ id, block, data }` in reading order.
/// `None` when the template is gone, so the page falls back to its standard layout.
pub fn template_blocks(id: i64) -> Option<Vec<Value>> {
    match ask(json!({ "op": "templates.blocks", "id": id })) {
        Ok(Value::Object(mut answer)) => match answer.remove("blocks") {
            Some(Value::Array(blocks)) => Some(blocks),
            _ => None,
        },
        _ => None,
    }
}

pub fn log(message: &str) {
    let _ = ask(json!({ "op": "log", "message": message }));
}

pub fn int(row: &Value, key: &str) -> i64 {
    row[key].as_i64().unwrap_or(0)
}

pub fn text<'a>(row: &'a Value, key: &str) -> &'a str {
    row[key].as_str().unwrap_or_default()
}

pub fn flag(row: &Value, key: &str) -> bool {
    row[key] == true
}

pub fn list(row: &Value, key: &str) -> Vec<String> {
    row[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

pub fn ids(rows: &[Value], key: &str) -> Vec<Value> {
    let mut seen: Vec<i64> = rows.iter().map(|row| int(row, key)).filter(|id| *id > 0).collect();
    seen.sort_unstable();
    seen.dedup();

    seen.into_iter().map(Value::from).collect()
}
