//! The simple lists a shop keeps: categories, tags, coupons, shipping zones and rates, tax rates
//! and stock locations. They all work the same way, so one set of screens serves them all.

use serde_json::{Value, json};

use crate::admin::ui;
use crate::geo;
use crate::host::{self, Res, flag, int, table, text};
use crate::util::{Errors, Req, date_field, decimal, invalid, parse_date, parse_money, redirect_with, slugify, status};

pub struct Resource {
    /// The first part of its route names: `coupons.index`, `coupons.store`.
    key: &'static str,
    path: &'static str,
    table: &'static str,
    singular: &'static str,
    plural: &'static str,
    group: &'static str,
    intro: &'static str,
    order: &'static str,
    columns: &'static [(&'static str, &'static str)],
    fields: fn(&Req) -> Res<Vec<Value>>,
    values: fn(&Req, Option<&Value>) -> Value,
    cells: fn(&Req, &Value) -> Res<Value>,
    clean: fn(&Req, i64, &mut Errors) -> Res<Value>,
    /// Why a row can't be deleted, if something still depends on it.
    in_use: fn(i64) -> Res<Option<&'static str>>,
    forget: fn(i64) -> Res<()>,
}

static RESOURCES: [Resource; 7] = [
    Resource {
        key: "categories",
        path: "/categories",
        table: "categories",
        singular: "category",
        plural: "Categories",
        group: "catalog",
        intro: "Categories group products in the catalog. Each has its own page.",
        order: "name",
        columns: &[("name", "Name"), ("slug", "Slug"), ("products", "Products")],
        fields: |_| {
            Ok(vec![
                ui::required(ui::field("name", "Name", "text")),
                ui::help(
                    ui::field("slug", "Slug", "text"),
                    "Leave empty to make one from the name.",
                ),
                ui::wide(ui::field("description", "Description", "textarea")),
                ui::help(ui::field("position", "Position", "number"), "Lower numbers come first."),
            ])
        },
        values: |_, row| {
            json!({
                "name": row.map(|row| text(row, "name")).unwrap_or_default(),
                "slug": row.map(|row| text(row, "slug")).unwrap_or_default(),
                "description": row.map(|row| text(row, "description")).unwrap_or_default(),
                "position": row.map(|row| int(row, "position")).unwrap_or(0),
            })
        },
        cells: |_, row| {
            let products = table("product_categories").eq("category_id", int(row, "id")).count()?;
            Ok(json!({ "slug": text(row, "slug"), "products": products }))
        },
        clean: |req, id, errors| {
            let (name, slug) = named(req, "categories", id, errors)?;
            Ok(json!({
                "name": name,
                "slug": slug,
                "description": req.long("description"),
                "position": req.field_int("position"),
            }))
        },
        in_use: |_| Ok(None),
        forget: |id| table("product_categories").eq("category_id", id).delete().map(|_| ()),
    },
    Resource {
        key: "tags",
        path: "/tags",
        table: "tags",
        singular: "tag",
        plural: "Tags",
        group: "catalog",
        intro: "Tags are loose labels shoppers can browse by.",
        order: "name",
        columns: &[("name", "Name"), ("slug", "Slug"), ("products", "Products")],
        fields: |_| {
            Ok(vec![
                ui::required(ui::field("name", "Name", "text")),
                ui::help(
                    ui::field("slug", "Slug", "text"),
                    "Leave empty to make one from the name.",
                ),
            ])
        },
        values: |_, row| {
            json!({
                "name": row.map(|row| text(row, "name")).unwrap_or_default(),
                "slug": row.map(|row| text(row, "slug")).unwrap_or_default(),
            })
        },
        cells: |_, row| {
            let products = table("product_tags").eq("tag_id", int(row, "id")).count()?;
            Ok(json!({ "slug": text(row, "slug"), "products": products }))
        },
        clean: |req, id, errors| {
            let (name, slug) = named(req, "tags", id, errors)?;
            Ok(json!({ "name": name, "slug": slug }))
        },
        in_use: |_| Ok(None),
        forget: |id| table("product_tags").eq("tag_id", id).delete().map(|_| ()),
    },
    Resource {
        key: "coupons",
        path: "/coupons",
        table: "coupons",
        singular: "coupon",
        plural: "Coupons",
        group: "sales",
        intro: "Discount codes customers enter in their cart.",
        order: "code",
        columns: &[
            ("name", "Code"),
            ("offer", "Offer"),
            ("used", "Used"),
            ("expires", "Expires"),
            ("state", "Status"),
        ],
        fields: |_| {
            let products: Vec<Value> =
                std::iter::once(json!({ "value": "", "label": "Every product" }))
                    .chain(table("products").order("name", "asc").limit(500).get()?.iter().map(
                        |product| json!({ "value": int(product, "id").to_string(), "label": text(product, "name") }),
                    ))
                    .collect();

            Ok(vec![
                ui::required(ui::field("code", "Code", "text")),
                ui::select(
                    "kind",
                    "Offer",
                    &[
                        ("percent", "Percentage off"),
                        ("fixed", "Fixed amount off"),
                        ("free_shipping", "Free shipping"),
                        ("bogo", "Buy one, get one free"),
                    ],
                ),
                ui::help(
                    ui::field("amount", "Amount", "text"),
                    "A percentage (15) or an amount of money (5.00). Not used for free shipping or buy one, get one.",
                ),
                ui::help(
                    ui::field("min_subtotal", "Minimum order", "money"),
                    "The cart must reach this before the coupon works.",
                ),
                ui::choices("product_id", "Applies to", "select", products),
                ui::help(ui::field("usage_limit", "Total uses", "number"), "0 for no limit."),
                ui::help(
                    ui::field("per_customer_limit", "Uses per customer", "number"),
                    "0 for no limit. Counted by email address.",
                ),
                ui::field("starts_at", "Valid from", "datetime"),
                ui::field("expires_at", "Expires", "datetime"),
                ui::wide(ui::field("description", "Note for staff", "text")),
                ui::field("active", "Active", "toggle"),
            ])
        },
        values: |req, row| {
            let Some(row) = row else {
                return json!({ "code": "", "kind": "percent", "amount": "", "min_subtotal": "", "product_id": "",
                    "usage_limit": 0, "per_customer_limit": 0, "starts_at": "", "expires_at": "", "description": "", "active": true });
            };
            let amount = match text(row, "kind") {
                "percent" => int(row, "amount").to_string(),
                "fixed" => decimal(int(row, "amount")),
                _ => String::new(),
            };

            json!({
                "code": text(row, "code"),
                "kind": text(row, "kind"),
                "amount": amount,
                "min_subtotal": decimal(int(row, "min_subtotal")),
                "product_id": row["product_id"].as_i64().filter(|id| *id > 0).map(|id| id.to_string()).unwrap_or_default(),
                "usage_limit": row["usage_limit"].as_i64().unwrap_or(0),
                "per_customer_limit": row["per_customer_limit"].as_i64().unwrap_or(0),
                "starts_at": date_field(&req.ctx, row["starts_at"].as_i64()),
                "expires_at": date_field(&req.ctx, row["expires_at"].as_i64()),
                "description": text(row, "description"),
                "active": flag(row, "active"),
            })
        },
        cells: |req, row| {
            let offer = match text(row, "kind") {
                "percent" => format!("{}% off", int(row, "amount")),
                "fixed" => format!("{} off", req.ctx.money(int(row, "amount"))),
                "free_shipping" => "Free shipping".to_owned(),
                _ => "Buy one, get one free".to_owned(),
            };
            let used = match row["usage_limit"].as_i64() {
                Some(limit) => format!("{} of {limit}", int(row, "used")),
                None => int(row, "used").to_string(),
            };
            let expired = row["expires_at"].as_i64().is_some_and(|at| at <= req.ctx.now);
            let state = match (flag(row, "active"), expired) {
                (false, _) => ui::badge("Off", "neutral"),
                (true, true) => ui::badge("Expired", "warning"),
                (true, false) => ui::badge("Active", "success"),
            };

            Ok(json!({
                "name": ui::link(text(row, "code"), format!("{}/coupons/{}", req.ctx.admin, int(row, "id"))),
                "offer": offer,
                "used": used,
                "expires": row["expires_at"].as_i64().map(|at| req.ctx.date(at)).unwrap_or_else(|| "Never".into()),
                "state": state,
            }))
        },
        clean: |req, id, errors| {
            let code: String = req
                .field("code")
                .to_uppercase()
                .chars()
                .filter(|c| !c.is_whitespace())
                .take(60)
                .collect();
            if code.is_empty() {
                errors.insert("code".into(), "Enter a code.".into());
            } else if taken("coupons", "code", &code, id)? {
                errors.insert("code".into(), "Another coupon already uses that code.".into());
            }

            let kind = match req.field("kind").as_str() {
                kind @ ("fixed" | "free_shipping" | "bogo") => kind.to_owned(),
                _ => "percent".to_owned(),
            };
            let amount = match kind.as_str() {
                "percent" => match req.field("amount").trim_end_matches('%').trim().parse::<i64>() {
                    Ok(percent) if (1..=100).contains(&percent) => percent,
                    _ => {
                        errors.insert("amount".into(), "Enter a percentage from 1 to 100.".into());
                        0
                    }
                },
                "fixed" => match parse_money(&req.field("amount")).filter(|amount| *amount > 0) {
                    Some(amount) => amount,
                    None => {
                        errors.insert("amount".into(), "Enter an amount, like 5.00.".into());
                        0
                    }
                },
                _ => 0,
            };

            let date = |name: &str, errors: &mut Errors| match req.field(name).as_str() {
                "" => None,
                typed => {
                    let parsed = parse_date(&req.ctx, typed);
                    if parsed.is_none() {
                        errors.insert(name.into(), "Enter a date.".into());
                    }
                    parsed
                }
            };
            let limit = |name: &str| Some(req.field_int(name)).filter(|limit| *limit > 0);

            Ok(json!({
                "code": code,
                "kind": kind,
                "amount": amount,
                "min_subtotal": parse_money(&req.field("min_subtotal")).unwrap_or(0),
                "product_id": Some(req.field_int("product_id")).filter(|id| *id > 0),
                "usage_limit": limit("usage_limit"),
                "per_customer_limit": limit("per_customer_limit"),
                "starts_at": date("starts_at", errors),
                "expires_at": date("expires_at", errors),
                "description": req.field("description"),
                "active": req.field_on("active"),
            }))
        },
        in_use: |_| Ok(None),
        forget: |_| Ok(()),
    },
    Resource {
        key: "zones",
        path: "/shipping",
        table: "shipping_zones",
        singular: "shipping zone",
        plural: "Shipping zones",
        group: "setup",
        intro: "A zone is a set of countries you deliver to. Each zone has its own rates. A zone without countries covers everywhere else.",
        order: "position",
        columns: &[("name", "Zone"), ("countries", "Countries"), ("rates", "Rates")],
        fields: |_| {
            let countries = geo::COUNTRIES
                .iter()
                .map(|(code, name)| json!({ "value": code, "label": name }))
                .collect();

            Ok(vec![
                ui::required(ui::field("name", "Name", "text")),
                ui::help(
                    ui::field("position", "Position", "number"),
                    "When two zones cover a country, the lower number wins.",
                ),
                ui::wide(ui::help(
                    ui::field("regions", "States or provinces", "text"),
                    "Optional. Limit the zone to these, separated by commas: CA, NY, TX.",
                )),
                ui::wide(ui::help(
                    ui::choices("countries", "Countries", "checkboxes", countries),
                    "Tick none to cover every country no other zone does.",
                )),
            ])
        },
        values: |_, row| {
            json!({
                "name": row.map(|row| text(row, "name")).unwrap_or_default(),
                "position": row.map(|row| int(row, "position")).unwrap_or(0),
                "regions": row.map(|row| host::list(row, "regions").join(", ")).unwrap_or_default(),
                "countries": row.map(|row| host::list(row, "countries")).unwrap_or_default(),
            })
        },
        cells: |_, row| {
            let countries = host::list(row, "countries");
            let summary = match countries.len() {
                0 => "Everywhere else".to_owned(),
                1..=4 => countries
                    .iter()
                    .map(|code| geo::country_name(code))
                    .collect::<Vec<_>>()
                    .join(", "),
                count => format!("{count} countries"),
            };
            let rates = table("shipping_rates").eq("zone_id", int(row, "id")).count()?;

            Ok(json!({ "countries": summary, "rates": rates }))
        },
        clean: |req, _, errors| {
            let name = req.field("name");
            if name.is_empty() {
                errors.insert("name".into(), "Enter a name.".into());
            }
            let countries: Vec<String> = req
                .field_list("countries")
                .into_iter()
                .map(|code| code.to_uppercase())
                .filter(|code| !geo::country_name(code).is_empty())
                .collect();
            let regions: Vec<String> = req
                .field("regions")
                .split(',')
                .map(|region| region.trim().to_uppercase())
                .filter(|region| !region.is_empty())
                .take(100)
                .collect();

            Ok(
                json!({ "name": name, "position": req.field_int("position"), "countries": countries, "regions": regions }),
            )
        },
        in_use: |_| Ok(None),
        forget: |id| table("shipping_rates").eq("zone_id", id).delete().map(|_| ()),
    },
    Resource {
        key: "rates",
        path: "/shipping-rates",
        table: "shipping_rates",
        singular: "shipping rate",
        plural: "Shipping rates",
        group: "setup",
        intro: "What delivery costs inside a zone. In-store pickup is offered from Locations, and couriers' live rates come from their own plugins.",
        order: "zone_id",
        columns: &[
            ("name", "Rate"),
            ("zone", "Zone"),
            ("rule", "Costs"),
            ("state", "Status"),
        ],
        fields: |_| {
            let zones = table("shipping_zones")
                .order("position", "asc")
                .get()?
                .iter()
                .map(|zone| json!({ "value": int(zone, "id").to_string(), "label": text(zone, "name") }))
                .collect();

            Ok(vec![
                ui::required(ui::field("name", "Name", "text")),
                ui::choices("zone_id", "Zone", "select", zones),
                ui::select(
                    "kind",
                    "Rule",
                    &[
                        ("flat", "Flat rate"),
                        ("free_over", "Free over a minimum order"),
                        ("weight", "By weight"),
                    ],
                ),
                ui::help(
                    ui::field("amount", "Price", "money"),
                    "The flat price, or the base price of a rate by weight.",
                ),
                ui::help(
                    ui::field("min_subtotal", "Free from", "money"),
                    "For free shipping: the order value it starts at.",
                ),
                ui::help(
                    ui::field("per_kg", "Price per kg", "money"),
                    "For rates by weight, added for every started kilogram.",
                ),
                ui::help(
                    ui::field("max_weight", "Heaviest parcel (g)", "number"),
                    "0 for no limit. Heavier orders don't see this rate.",
                ),
                ui::field("active", "Active", "toggle"),
            ])
        },
        values: |_, row| {
            let Some(row) = row else {
                let zone = table("shipping_zones").order("position", "asc").first().ok().flatten();
                return json!({ "name": "", "zone_id": zone.map(|zone| int(&zone, "id").to_string()).unwrap_or_default(),
                    "kind": "flat", "amount": "", "min_subtotal": "", "per_kg": "", "max_weight": 0, "active": true });
            };

            json!({
                "name": text(row, "name"),
                "zone_id": int(row, "zone_id").to_string(),
                "kind": text(row, "kind"),
                "amount": decimal(int(row, "amount")),
                "min_subtotal": decimal(int(row, "min_subtotal")),
                "per_kg": decimal(int(row, "per_kg")),
                "max_weight": row["max_weight"].as_i64().unwrap_or(0),
                "active": flag(row, "active"),
            })
        },
        cells: |req, row| {
            let zone = host::find("shipping_zones", int(row, "zone_id"))?;
            let rule = match text(row, "kind") {
                "free_over" => format!("Free from {}", req.ctx.money(int(row, "min_subtotal"))),
                "weight" => format!(
                    "{} + {} per kg",
                    req.ctx.money(int(row, "amount")),
                    req.ctx.money(int(row, "per_kg"))
                ),
                _ => req.ctx.money(int(row, "amount")),
            };

            Ok(json!({
                "zone": zone.map(|zone| text(&zone, "name").to_owned()).unwrap_or_default(),
                "rule": rule,
                "state": if flag(row, "active") { ui::badge("Active", "success") } else { ui::badge("Off", "neutral") },
            }))
        },
        clean: |req, _, errors| {
            let name = req.field("name");
            if name.is_empty() {
                errors.insert(
                    "name".into(),
                    "Enter a name customers will recognise, like Standard delivery.".into(),
                );
            }
            let zone_id = req.field_int("zone_id");
            if host::find("shipping_zones", zone_id)?.is_none() {
                errors.insert(
                    "zone_id".into(),
                    "Choose a zone. Add one first if there is none.".into(),
                );
            }
            let kind = match req.field("kind").as_str() {
                kind @ ("free_over" | "weight") => kind.to_owned(),
                _ => "flat".to_owned(),
            };

            Ok(json!({
                "name": name,
                "zone_id": zone_id,
                "kind": kind,
                "amount": parse_money(&req.field("amount")).unwrap_or(0),
                "min_subtotal": parse_money(&req.field("min_subtotal")).unwrap_or(0),
                "per_kg": parse_money(&req.field("per_kg")).unwrap_or(0),
                "max_weight": Some(req.field_int("max_weight")).filter(|weight| *weight > 0),
                "active": req.field_on("active"),
            }))
        },
        in_use: |_| Ok(None),
        forget: |_| Ok(()),
    },
    Resource {
        key: "taxes",
        path: "/taxes",
        table: "tax_rates",
        singular: "tax rate",
        plural: "Tax rates",
        group: "setup",
        intro: "Tax is charged by where an order goes (or where the shop is, if the settings say so). The most specific rate wins: state, then country, then the * rate. Turn taxes on in the plugin's settings.",
        order: "country",
        columns: &[
            ("name", "Name"),
            ("place", "Applies in"),
            ("class", "Class"),
            ("rate", "Rate"),
        ],
        fields: |_| {
            Ok(vec![
                ui::required(ui::field("name", "Name", "text")),
                ui::help(ui::field("rate", "Rate (%)", "text"), "Like 21 or 8.25."),
                ui::help(
                    ui::field("country", "Country code", "text"),
                    "Two letters, like US or ES. Use * for every country.",
                ),
                ui::help(ui::field("region", "State or province", "text"), "Optional, like CA."),
                ui::select(
                    "tax_class",
                    "Tax class",
                    &[("standard", "Standard"), ("reduced", "Reduced"), ("zero", "Zero rated")],
                ),
                ui::field("applies_to_shipping", "Also tax shipping", "toggle"),
            ])
        },
        values: |_, row| {
            let rate = row.map(|row| int(row, "rate")).unwrap_or(0);

            json!({
                "name": row.map(|row| text(row, "name")).unwrap_or_default(),
                "rate": if row.is_some() { format!("{}.{:02}", rate / 100, rate % 100) } else { String::new() },
                "country": row.map(|row| text(row, "country")).unwrap_or_default(),
                "region": row.map(|row| text(row, "region")).unwrap_or_default(),
                "tax_class": row.map(|row| text(row, "tax_class")).unwrap_or("standard"),
                "applies_to_shipping": row.is_some_and(|row| flag(row, "applies_to_shipping")),
            })
        },
        cells: |_, row| {
            let place = match (text(row, "country"), text(row, "region")) {
                ("*", _) => "Everywhere".to_owned(),
                (country, "") => geo::country_name(country).to_owned(),
                (country, region) => format!("{region}, {}", geo::country_name(country)),
            };

            Ok(json!({
                "place": place,
                "class": text(row, "tax_class"),
                "rate": format!("{}.{:02}%", int(row, "rate") / 100, int(row, "rate") % 100),
            }))
        },
        clean: |req, _, errors| {
            let name = req.field("name");
            if name.is_empty() {
                errors.insert("name".into(), "Enter a name, like VAT or Sales tax.".into());
            }
            let country = req.field("country").to_uppercase();
            if country != "*" && geo::country_name(&country).is_empty() {
                errors.insert(
                    "country".into(),
                    "Enter a two-letter country code, or * for every country.".into(),
                );
            }
            // Percent to hundredths of a percent: 8.25 is 825.
            let rate = parse_money(req.field("rate").trim_end_matches('%').trim()).filter(|rate| *rate <= 10_000);
            if rate.is_none() {
                errors.insert("rate".into(), "Enter a percentage, like 21 or 8.25.".into());
            }
            let class = match req.field("tax_class").as_str() {
                class @ ("reduced" | "zero") => class.to_owned(),
                _ => "standard".to_owned(),
            };

            Ok(json!({
                "name": name,
                "country": country,
                "region": req.field("region").to_uppercase(),
                "tax_class": class,
                "rate": rate.unwrap_or(0),
                "applies_to_shipping": req.field_on("applies_to_shipping"),
            }))
        },
        in_use: |_| Ok(None),
        forget: |_| Ok(()),
    },
    Resource {
        key: "locations",
        path: "/locations",
        table: "locations",
        singular: "location",
        plural: "Locations",
        group: "setup",
        intro: "Warehouses and shops that hold stock. Orders take stock from the default location first. A pickup location is offered at checkout as a free way to collect an order.",
        order: "name",
        columns: &[
            ("name", "Name"),
            ("code", "Code"),
            ("role", "Role"),
            ("state", "Status"),
        ],
        fields: |_| {
            Ok(vec![
                ui::required(ui::field("name", "Name", "text")),
                ui::help(
                    ui::required(ui::field("code", "Code", "text")),
                    "A short name other systems use for this location, like main or store-2.",
                ),
                ui::wide(ui::help(
                    ui::field("address", "Address", "textarea"),
                    "Shown to customers who pick up their order here.",
                )),
                ui::field("is_default", "Default location", "toggle"),
                ui::field("is_pickup", "Customers can pick up orders here", "toggle"),
                ui::field("active", "Active", "toggle"),
            ])
        },
        values: |_, row| {
            json!({
                "name": row.map(|row| text(row, "name")).unwrap_or_default(),
                "code": row.map(|row| text(row, "code")).unwrap_or_default(),
                "address": row.map(|row| text(row, "address")).unwrap_or_default(),
                "is_default": row.is_some_and(|row| flag(row, "is_default")),
                "is_pickup": row.is_some_and(|row| flag(row, "is_pickup")),
                "active": row.is_none_or(|row| flag(row, "active")),
            })
        },
        cells: |_, row| {
            let role = match (flag(row, "is_default"), flag(row, "is_pickup")) {
                (true, true) => "Default, pickup",
                (true, false) => "Default",
                (false, true) => "Pickup",
                (false, false) => "Warehouse",
            };

            Ok(json!({
                "code": text(row, "code"),
                "role": role,
                "state": if flag(row, "active") { ui::badge("Active", "success") } else { ui::badge("Off", "neutral") },
            }))
        },
        clean: |req, id, errors| {
            let name = req.field("name");
            if name.is_empty() {
                errors.insert("name".into(), "Enter a name.".into());
            }
            let code = slugify(&req.field("code"));
            if code.is_empty() {
                errors.insert("code".into(), "Enter a short code, like main.".into());
            } else if taken("locations", "code", &code, id)? {
                errors.insert("code".into(), "Another location already uses that code.".into());
            }

            // Only one location can be the default.
            if req.field_on("is_default") && errors.is_empty() {
                table("locations")
                    .wh("id", "!=", id)
                    .update(json!({ "is_default": false }))?;
            }

            Ok(json!({
                "name": name,
                "code": code,
                "address": req.long("address"),
                "is_default": req.field_on("is_default"),
                "is_pickup": req.field_on("is_pickup"),
                "active": req.field_on("active"),
            }))
        },
        in_use: |id| {
            let holds_stock = table("stock_levels")
                .eq("location_id", id)
                .wh("quantity", "!=", 0)
                .count()?
                > 0;
            Ok(holds_stock
                .then_some("This location still holds stock. Move it to another location first, or turn this one off."))
        },
        forget: |id| table("stock_levels").eq("location_id", id).delete().map(|_| ()),
    },
];

pub fn find(key: &str) -> Option<&'static Resource> {
    RESOURCES.iter().find(|resource| resource.key == key)
}

fn taken(table_name: &'static str, column: &str, value: &str, except: i64) -> Res<bool> {
    Ok(table(table_name).eq(column, value).wh("id", "!=", except).count()? > 0)
}

/// A name and its unique slug, for categories and tags.
fn named(req: &Req, table_name: &'static str, id: i64, errors: &mut Errors) -> Res<(String, String)> {
    let name = req.field("name");
    let slug = match slugify(&req.field("slug")) {
        slug if slug.is_empty() => slugify(&name),
        slug => slug,
    };

    if name.is_empty() {
        errors.insert("name".into(), "Enter a name.".into());
    } else if slug.is_empty() {
        errors.insert("slug".into(), "The slug needs letters or numbers.".into());
    } else if taken(table_name, "slug", &slug, id)? {
        errors.insert("slug".into(), "That slug is already in use.".into());
    }

    Ok((name, slug))
}

pub fn handle(req: &Req, resource: &Resource, action: &str) -> Res<Value> {
    let home = format!("{}{}", req.ctx.admin, resource.path);
    // Rates are listed on the shipping screen, under the zones they belong to.
    let list = if resource.key == "rates" {
        format!("{}/shipping", req.ctx.admin)
    } else {
        home.clone()
    };

    match action {
        "index" if resource.key == "rates" => Ok(crate::util::redirect(&list)),
        "index" => index(req, resource),
        "new" => form(req, resource, None, &home, &list),
        "edit" => match host::find(resource.table, req.id())? {
            Some(row) => form(req, resource, Some(row), &home, &list),
            None => Ok(status(404)),
        },
        "store" | "update" => {
            let id = if action == "update" { req.id() } else { 0 };
            if action == "update" && host::find(resource.table, id)?.is_none() {
                return Ok(status(404));
            }

            let mut errors = Errors::new();
            let values = (resource.clean)(req, id, &mut errors)?;
            if !errors.is_empty() {
                return Ok(invalid(errors));
            }

            if id > 0 {
                table(resource.table).eq("id", id).update(values)?;
            } else {
                host::insert(resource.table, values)?;
            }

            Ok(redirect_with(&list, &format!("The {} was saved.", resource.singular)))
        }
        "destroy" => {
            if let Some(reason) = (resource.in_use)(req.id())? {
                return Ok(redirect_with(&list, reason));
            }

            (resource.forget)(req.id())?;
            table(resource.table).eq("id", req.id()).delete()?;

            Ok(redirect_with(&list, &format!("The {} was deleted.", resource.singular)))
        }
        _ => Ok(status(404)),
    }
}

fn listing(req: &Req, resource: &Resource) -> Res<Value> {
    let home = format!("{}{}", req.ctx.admin, resource.path);
    let rows = table(resource.table)
        .order(resource.order, "asc")
        .order("id", "asc")
        .limit(500)
        .get()?;

    let rows = rows
        .iter()
        .map(|row| {
            let id = int(row, "id");
            let mut cells = (resource.cells)(req, row)?;
            if cells.get("name").is_none() {
                cells["name"] = ui::link(text(row, "name"), format!("{home}/{id}"));
            }

            Ok(json!({
                "id": id,
                "cells": cells,
                "actions": [
                    ui::go("Edit", format!("{home}/{id}")),
                    ui::danger("Delete", format!("{home}/{id}/delete"), &format!("Delete this {}?", resource.singular)),
                ],
            }))
        })
        .collect::<Res<Vec<Value>>>()?;

    Ok(json!({
        "type": "table",
        "title": resource.plural,
        "columns": resource.columns.iter().map(|(key, label)| json!({ "key": key, "label": label })).collect::<Vec<_>>(),
        "rows": rows,
        "empty": format!("No {} yet.", resource.plural.to_lowercase()),
        "actions": [ui::primary(&format!("Add {}", resource.singular), format!("{home}/new"))],
    }))
}

fn index(req: &Req, resource: &Resource) -> Res<Value> {
    let mut view = vec![ui::notice("info", resource.intro), listing(req, resource)?];

    if resource.key == "zones"
        && let Some(rates) = find("rates")
    {
        view.push(ui::notice("info", rates.intro));
        view.push(listing(req, rates)?);
    }
    if resource.group == "setup" {
        view.push(json!({
            "type": "actions",
            "items": [ui::go("Currency, taxes, payments and other settings", "/admin/plugins/shop/settings".into())],
        }));
    }

    let screen = ui::screen(resource.plural, view);

    Ok(ui::with(
        screen,
        "tabs",
        ui::tabs(
            req,
            resource.group,
            if resource.key == "rates" {
                "/shipping"
            } else {
                resource.path
            },
        ),
    ))
}

fn form(req: &Req, resource: &Resource, row: Option<Value>, home: &str, list: &str) -> Res<Value> {
    let (title, action) = match &row {
        Some(row) => (
            format!("Edit {}", resource.singular),
            format!("{home}/{}", int(row, "id")),
        ),
        None => (format!("Add {}", resource.singular), home.to_owned()),
    };

    let screen = ui::screen(
        &title,
        vec![json!({
            "type": "form",
            "action": action,
            "method": "post",
            "submit": "Save",
            "columns": 2,
            "fields": (resource.fields)(req)?,
            "values": (resource.values)(req, row.as_ref()),
        })],
    );

    Ok(ui::with(
        screen,
        "back",
        json!({ "label": resource.plural, "href": list }),
    ))
}
