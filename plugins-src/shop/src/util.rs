//! Small tools every part of the shop uses: the request, settings, money, dates and HTML escaping.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

pub type Errors = BTreeMap<String, String>;

/// The shop's settings, with the defaults the manifest declares for a shop nobody configured yet.
pub struct Settings(Value);

impl Settings {
    pub fn text(&self, name: &str, default: &str) -> String {
        match self.0[name].as_str().map(str::trim) {
            Some(value) if !value.is_empty() => value.to_owned(),
            _ => default.to_owned(),
        }
    }

    pub fn on(&self, name: &str, default: bool) -> bool {
        self.0[name].as_bool().unwrap_or(default)
    }

    pub fn number(&self, name: &str, default: i64) -> i64 {
        match &self.0[name] {
            Value::Number(number) => number.as_f64().map(|n| n as i64).unwrap_or(default),
            _ => default,
        }
    }

    pub fn currency(&self) -> String {
        self.text("currency", "USD").to_uppercase()
    }

    pub fn country(&self) -> String {
        self.text("store_country", "US").to_uppercase()
    }

    pub fn region(&self) -> String {
        self.text("store_region", "").to_uppercase()
    }

    pub fn tax_enabled(&self) -> bool {
        self.on("tax_enabled", false)
    }

    pub fn prices_include_tax(&self) -> bool {
        self.on("prices_include_tax", false)
    }

    pub fn takes_stock_on_payment(&self) -> bool {
        self.text("stock_deduction", "on_order") == "on_payment"
    }

    /// The countries the shop sells to, or an empty list when it sells everywhere.
    pub fn allowed_countries(&self) -> Vec<String> {
        self.text("allowed_countries", "")
            .split([',', ' ', '\n', ';'])
            .map(|code| code.trim().to_uppercase())
            .filter(|code| code.len() == 2)
            .collect()
    }
}

/// What every hook is told about where and when it runs.
pub struct Ctx {
    pub settings: Settings,
    pub now: i64,
    /// The shop's public pages: `/shop`.
    pub site: String,
    pub admin: String,
    pub api: String,
    /// The site's address, without a trailing slash.
    pub url: String,
}

impl Ctx {
    pub fn from(input: &Value) -> Self {
        let plugin = &input["plugin"];
        let text = |key: &str, default: &str| plugin[key].as_str().unwrap_or(default).to_owned();

        Self {
            settings: Settings(input["settings"].clone()),
            now: plugin["now"].as_i64().unwrap_or(0),
            site: text("site", "/shop"),
            admin: text("admin", "/admin/x/shop"),
            api: text("api", "/api/x/shop"),
            url: text("url", ""),
        }
    }

    /// The shop's clock: UTC moved by the offset in the settings, for days and printed times.
    pub fn local(&self, timestamp: i64) -> i64 {
        timestamp + self.settings.number("utc_offset_hours", 0).clamp(-14, 14) * 3600
    }

    pub fn today(&self) -> String {
        day(self.local(self.now))
    }

    pub fn date(&self, timestamp: i64) -> String {
        day(self.local(timestamp))
    }

    pub fn date_time(&self, timestamp: i64) -> String {
        let local = self.local(timestamp);
        let seconds = local.rem_euclid(86_400);

        format!("{} {:02}:{:02}", day(local), seconds / 3600, seconds % 3600 / 60)
    }

    pub fn money(&self, cents: i64) -> String {
        let symbol = self.settings.text("currency_symbol", "$");
        let sign = if cents < 0 { "-" } else { "" };
        let cents = cents.abs();
        let whole = group_thousands(cents / 100);

        format!("{sign}{symbol}{whole}.{:02}", cents % 100)
    }

    pub fn absolute(&self, path: &str) -> String {
        if path.starts_with("http://") || path.starts_with("https://") {
            path.to_owned()
        } else {
            format!("{}{path}", self.url)
        }
    }
}

fn group_thousands(number: i64) -> String {
    let digits = number.to_string();
    let mut grouped = String::new();

    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }

    grouped
}

/// A request to one of the shop's routes.
pub struct Req<'a> {
    pub ctx: Ctx,
    pub raw: &'a Value,
}

impl<'a> Req<'a> {
    pub fn new(raw: &'a Value) -> Self {
        Self {
            ctx: Ctx::from(raw),
            raw,
        }
    }

    pub fn route(&self) -> &str {
        self.raw["route"].as_str().unwrap_or_default()
    }

    pub fn param(&self, name: &str) -> &str {
        self.raw["params"][name].as_str().unwrap_or_default()
    }

    pub fn id(&self) -> i64 {
        self.param("id").parse().unwrap_or(0)
    }

    pub fn query(&self, name: &str) -> &str {
        self.raw["query"][name].as_str().unwrap_or_default()
    }

    pub fn page(&self) -> u64 {
        self.query("page").parse::<u64>().unwrap_or(1).clamp(1, 10_000)
    }

    /// A submitted field as text. Forms on the site send text and the admin sends typed values,
    /// so numbers and switches are read both ways.
    pub fn field(&self, name: &str) -> String {
        truncate(&as_text(&self.raw["input"][name]), 250)
    }

    /// A field that may run long, like a description.
    pub fn long(&self, name: &str) -> String {
        truncate(&as_text(&self.raw["input"][name]), 20_000)
    }

    pub fn has(&self, name: &str) -> bool {
        !self.raw["input"][name].is_null()
    }

    pub fn field_int(&self, name: &str) -> i64 {
        as_int(&self.raw["input"][name])
    }

    pub fn field_on(&self, name: &str) -> bool {
        as_bool(&self.raw["input"][name])
    }

    pub fn field_list(&self, name: &str) -> Vec<String> {
        match &self.raw["input"][name] {
            Value::Array(items) => items.iter().map(as_text).filter(|item| !item.is_empty()).collect(),
            Value::Null => Vec::new(),
            other => vec![as_text(other)]
                .into_iter()
                .filter(|item| !item.is_empty())
                .collect(),
        }
    }

    pub fn rows(&self, name: &str) -> Vec<Value> {
        self.raw["input"][name].as_array().cloned().unwrap_or_default()
    }

    pub fn user_id(&self) -> Option<i64> {
        self.raw["user"]["id"].as_i64()
    }

    pub fn user_name(&self) -> &str {
        self.raw["user"]["name"].as_str().unwrap_or_default()
    }

    pub fn user_email(&self) -> &str {
        self.raw["user"]["email"].as_str().unwrap_or_default()
    }

    pub fn can(&self, capability: &str) -> bool {
        self.raw["user"]["capabilities"]
            .as_array()
            .is_some_and(|granted| granted.iter().any(|name| name == capability))
    }

    pub fn visitor(&self) -> &str {
        self.raw["visitor"].as_str().unwrap_or_default()
    }

    pub fn session(&self) -> Map<String, Value> {
        self.raw["session"].as_object().cloned().unwrap_or_default()
    }
}

pub fn as_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        _ => String::new(),
    }
}

pub fn as_int(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|n| n as i64))
            .unwrap_or(0),
        Value::String(text) => text.trim().parse().unwrap_or(0),
        Value::Bool(true) => 1,
        _ => 0,
    }
}

pub fn as_bool(value: &Value) -> bool {
    match value {
        Value::Bool(flag) => *flag,
        Value::String(text) => matches!(text.trim(), "1" | "true" | "on" | "yes"),
        Value::Number(number) => number.as_i64().unwrap_or(0) != 0,
        _ => false,
    }
}

/// Money typed by a person (`19.99`, `19,99`, `1,299.50`) as cents.
pub fn parse_money(typed: &str) -> Option<i64> {
    let typed: String = typed.chars().filter(|c| !c.is_whitespace()).collect();
    if typed.is_empty() {
        return None;
    }

    let separator = typed.rfind(['.', ',']).filter(|index| typed.len() - index - 1 <= 2);
    let (whole, cents) = match separator {
        Some(index) => (&typed[..index], &typed[index + 1..]),
        None => (typed.as_str(), ""),
    };

    let whole: String = whole.chars().filter(|c| !matches!(c, '.' | ',')).collect();
    if whole.is_empty() && cents.is_empty() || !whole.chars().chain(cents.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }

    let whole: i64 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
    let cents: i64 = match cents.len() {
        0 => 0,
        1 => cents.parse::<i64>().ok()? * 10,
        _ => cents.parse().ok()?,
    };

    whole
        .checked_mul(100)?
        .checked_add(cents)
        .filter(|total| *total <= 9_999_999_999)
}

/// Cents as the plain decimal a form field shows: `1999` is `19.99`.
pub fn decimal(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents.abs() % 100)
}

/// The calendar day of a Unix time, as `2026-12-08`.
pub fn day(timestamp: i64) -> String {
    let (year, month, day) = civil(timestamp.div_euclid(86_400));

    format!("{year:04}-{month:02}-{day:02}")
}

fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);

    (year, month, day)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;

    era * 146_097 + doe - 719_468
}

/// `2026-12-08` or `2026-12-08T14:30` as a Unix time, read on the shop's clock.
pub fn parse_date(ctx: &Ctx, typed: &str) -> Option<i64> {
    let typed = typed.trim();
    let (date, time) = typed.split_once(['T', ' ']).unwrap_or((typed, "00:00"));
    let mut parts = date.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    let mut clock = time.split(':').map(|part| part.parse::<i64>().ok());
    let (hour, minute) = (clock.next()??, clock.next().flatten().unwrap_or(0));

    if !(1970..=2200).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    let local = days_from_civil(year, month, day) * 86_400 + hour.clamp(0, 23) * 3600 + minute.clamp(0, 59) * 60;

    Some(local - (ctx.local(0)))
}

/// A Unix time as the value of a date-and-time field.
pub fn date_field(ctx: &Ctx, timestamp: Option<i64>) -> String {
    timestamp
        .map(|timestamp| ctx.date_time(timestamp).replace(' ', "T"))
        .unwrap_or_default()
}

/// The day `days` before `day_text`, for report ranges.
pub fn days_ago(ctx: &Ctx, days: i64) -> String {
    day(ctx.local(ctx.now) - days * 86_400)
}

pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }

    escaped
}

/// Typed text as paragraphs, for descriptions written without markup.
pub fn paragraphs(text: &str) -> String {
    text.split("\n\n")
        .map(str::trim)
        .filter(|block| !block.is_empty())
        .map(|block| format!("<p>{}</p>", escape(block).replace('\n', "<br>")))
        .collect()
}

pub fn slugify(text: &str) -> String {
    let mut slug = String::new();
    for c in text.trim().chars().flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        };

        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }

    slug.trim_end_matches('-').chars().take(120).collect()
}

pub fn is_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };

    value.len() <= 254
        && !local.is_empty()
        && !value.chars().any(char::is_whitespace)
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// A URL safe to store and link: a path on this site or an http(s) address.
pub fn is_link(value: &str) -> bool {
    (value.starts_with('/') && !value.starts_with("//")
        || value.starts_with("https://")
        || value.starts_with("http://"))
        && value.len() <= 250
        && !value
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>'))
}

pub fn truncate(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

pub fn encode(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => encoded.push(byte as char),
            other => encoded.push_str(&format!("%{other:02X}")),
        }
    }

    encoded
}

pub fn redirect(to: &str) -> Value {
    json!({ "redirect": to })
}

pub fn redirect_with(to: &str, message: &str) -> Value {
    json!({ "redirect": to, "flash": message })
}

pub fn status(code: u16) -> Value {
    json!({ "status": code })
}

pub fn invalid(errors: Errors) -> Value {
    json!({ "errors": errors, "rollback": true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_is_parsed_the_way_people_type_it() {
        assert_eq!(parse_money("19.99"), Some(1999));
        assert_eq!(parse_money("19,9"), Some(1990));
        assert_eq!(parse_money("1,299.50"), Some(129_950));
        assert_eq!(parse_money("1.299,50"), Some(129_950));
        assert_eq!(parse_money("1,299"), Some(129_900));
        assert_eq!(parse_money("5"), Some(500));
        assert_eq!(parse_money(".5"), Some(50));
        assert_eq!(parse_money("abc"), None);
        assert_eq!(parse_money("-5"), None);
        assert_eq!(parse_money(""), None);
    }

    #[test]
    fn days_round_trip_through_the_calendar() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(1_796_688_000), "2026-12-08");
        assert_eq!(days_from_civil(2026, 12, 8) * 86_400, 1_796_688_000);
        assert_eq!(day(951_782_400), "2000-02-29");
    }

    #[test]
    fn slugs_keep_letters_and_numbers() {
        assert_eq!(slugify("  Camiseta Azúl — Talla M! "), "camiseta-azul-talla-m");
        assert_eq!(slugify("***"), "");
    }
}
