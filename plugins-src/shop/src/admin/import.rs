//! Bringing a catalog in from a spreadsheet: one CSV file, with a row per product or variant.
//!
//! The whole file is checked before anything is written, so a file with a mistake imports
//! nothing, and the same file can be imported again once it is fixed.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

use crate::admin::ui;
use crate::catalog;
use crate::host::{self, Res, int, table, text};
use crate::util::{Errors, Req, as_bool, invalid, is_link, parse_money, redirect_with, slugify, status, truncate};

const MAX_BYTES: usize = 1024 * 1024;
const MAX_ROWS: usize = 500;
const MAX_REPORTED: usize = 30;

/// FreyaCMS stops a plugin that asks for more than 5,000 things in one call. An import that would
/// come close is refused up front, instead of failing halfway through.
const MAX_WRITES: usize = 4_500;

const COLUMNS: [(&str, &str); 22] = [
    (
        "sku",
        "Required. Tells products apart: a SKU the shop already has is updated, a new one is added.",
    ),
    (
        "parent_sku",
        "Only for a variant: the SKU of the product it belongs to.",
    ),
    (
        "name",
        "The product's name, or the variant's, like M / Blue. Required when the row is new.",
    ),
    (
        "price",
        "Like 19.99. Required for a new product. A variant without one uses its product's.",
    ),
    ("sale_price", "Lower than the price. Empty ends the sale."),
    (
        "status",
        "active, draft or archived. New products are drafts unless this says otherwise.",
    ),
    (
        "kind",
        "simple or digital. A product with variant rows always has options.",
    ),
    (
        "stock",
        "Units at your main location. Leave it empty for products you don't count.",
    ),
    (
        "categories",
        "Names separated by | (Shirts | Summer). New ones are created.",
    ),
    ("tags", "Names separated by |. New ones are created."),
    ("summary", "A sentence or two for lists and search engines."),
    ("description", "The full description."),
    ("barcode", "EAN, UPC or ISBN."),
    ("weight", "In grams, for shipping by weight."),
    ("image", "A path on this site or an https address."),
    ("gallery", "More image addresses, separated by |."),
    ("featured", "yes or no."),
    ("tax_class", "standard, reduced or zero."),
    (
        "low_stock_threshold",
        "Alert when stock falls to this. 0 uses the shop's setting.",
    ),
    ("download_url", "For digital products: where the buyer gets the file."),
    ("options", "For products with variants: what varies, like Size | Color."),
    (
        "slug",
        "The last part of the product's address. Only used when the product is added.",
    ),
];

const TEMPLATE: &str = "sku,parent_sku,name,price,sale_price,status,kind,stock,categories,tags,summary,options\r\n\
MUG-01,,Coffee mug,12.50,,active,simple,40,Kitchen | Gifts,ceramic,Holds 350 ml.,\r\n\
SHIRT-01,,Linen shirt,49.00,39.00,active,,,Shirts,linen | summer,Light and cool.,Size\r\n\
SHIRT-01-M,SHIRT-01,M,,,,,12,,,,\r\n\
SHIRT-01-L,SHIRT-01,L,52.00,,,,8,,,,\r\n";

pub fn handle(req: &Req, action: &str) -> Res<Value> {
    match action {
        "import" => Ok(form(req)),
        "import.template" => {
            Ok(json!({ "body": TEMPLATE, "content_type": "text/csv", "download": "products-template.csv" }))
        }
        "import.store" => store(req),
        _ => Ok(status(404)),
    }
}

fn form(req: &Req) -> Value {
    let admin = &req.ctx.admin;
    let columns: Vec<Value> = COLUMNS
        .iter()
        .map(|(name, meaning)| json!({ "id": name, "cells": { "column": name, "meaning": meaning } }))
        .collect();

    let mut file = ui::required(ui::field("file", "CSV file", "file"));
    file["accept"] = json!(".csv,text/csv");
    file["max_kb"] = json!(MAX_BYTES / 1024);
    let file = ui::help(
        file,
        "Saved as CSV UTF-8, with the column names in the first row. Up to 500 rows per file.",
    );

    let screen = ui::screen(
        "Import products",
        vec![
            json!({
                "type": "form",
                "description": "Add products, or update the ones you have, from a spreadsheet. The file is checked first: if a row has a mistake, nothing is imported and you are told which rows to fix.",
                "action": format!("{admin}/products/import"),
                "submit": "Import products",
                "fields": [
                    file,
                    ui::help(
                        ui::field("update", "Update products the shop already has", "toggle"),
                        "Matched by SKU. Only the columns in your file change, so a file with just sku and price updates prices. Turn this off to only add new products.",
                    ),
                ],
                "values": { "file": "", "update": true },
            }),
            json!({
                "type": "table",
                "title": "Columns",
                "columns": [{ "key": "column", "label": "Column" }, { "key": "meaning", "label": "What goes in it" }],
                "rows": columns,
            }),
        ],
    );
    let screen = ui::with(
        screen,
        "back",
        json!({ "label": "Products", "href": format!("{admin}/products") }),
    );

    ui::with(
        screen,
        "actions",
        json!([{ "label": "Download a template", "href": format!("{admin}/products/import/template.csv"), "external": true }]),
    )
}

/// One row of the file: the line it started on, and its cells by column name.
struct Row {
    line: usize,
    cells: HashMap<&'static str, String>,
}

impl Row {
    /// `None` when the file has no such column, which leaves the value as it is.
    fn cell(&self, column: &str) -> Option<&str> {
        self.cells.get(column).map(String::as_str)
    }

    /// A cell with something in it.
    fn filled(&self, column: &str) -> Option<&str> {
        self.cell(column).filter(|value| !value.is_empty())
    }

    fn is_variant(&self) -> bool {
        self.filled("parent_sku").is_some()
    }
}

/// A product row that passed every check: what to write, and to which product.
struct ProductPlan {
    sku: String,
    existing: Option<Value>,
    values: Map<String, Value>,
    stock: Option<i64>,
    categories: Option<Vec<String>>,
    tags: Option<Vec<String>>,
}

struct VariantPlan {
    parent_sku: String,
    existing: Option<Value>,
    values: Map<String, Value>,
    stock: Option<i64>,
}

/// Collects what is wrong with the file, by line, for the person to fix in their spreadsheet.
#[derive(Default)]
struct Problems(Vec<String>);

impl Problems {
    fn add(&mut self, line: usize, message: impl AsRef<str>) {
        self.0.push(format!("Line {line}: {}", message.as_ref()));
    }

    fn into_errors(self) -> Errors {
        let mut errors = Errors::new();
        let count = self.0.len();
        let summary = match count {
            1 => "1 row needs fixing. Nothing was imported.".to_owned(),
            count => format!("{count} rows need fixing. Nothing was imported."),
        };
        errors.insert("file".into(), summary);

        for (index, problem) in self.0.into_iter().take(MAX_REPORTED).enumerate() {
            errors.insert(format!("row_{index:03}"), problem);
        }
        if count > MAX_REPORTED {
            errors.insert("row_more".into(), format!("…and {} more.", count - MAX_REPORTED));
        }

        errors
    }
}

fn refuse(message: &str) -> Value {
    invalid(Errors::from([("file".to_owned(), message.to_owned())]))
}

fn store(req: &Req) -> Res<Value> {
    let Some(file) = req.raw["input"]["file"].as_str().filter(|file| !file.trim().is_empty()) else {
        return Ok(refuse("Choose a CSV file."));
    };
    if file.len() > MAX_BYTES {
        return Ok(refuse("That file is larger than 1 MB. Split it into smaller files."));
    }
    if file.contains('\u{fffd}') {
        return Ok(refuse(
            "Some letters in that file can't be read. In your spreadsheet, save it as \"CSV UTF-8\".",
        ));
    }

    let rows = match read(file) {
        Ok(rows) => rows,
        Err(problem) => return Ok(refuse(&problem)),
    };
    if rows.is_empty() {
        return Ok(refuse("That file has column names but no rows."));
    }
    if rows.len() > MAX_ROWS {
        return Ok(refuse(&format!(
            "That file has {} rows. Import up to {MAX_ROWS} at a time.",
            rows.len()
        )));
    }

    let update = req.raw["input"]["update"].is_null() || as_bool(&req.raw["input"]["update"]);
    let mut problems = Problems::default();
    let mut skipped = 0;

    // Every SKU in the file names one row...
    let mut seen = HashSet::new();
    for row in &rows {
        match row.filled("sku") {
            None => problems.add(row.line, "give the row a SKU."),
            Some(sku) if sku.chars().count() > 100 => problems.add(row.line, "the SKU is longer than 100 characters."),
            Some(sku) if !seen.insert(sku.to_lowercase()) => {
                problems.add(
                    row.line,
                    format!("the SKU {sku} is already used higher up in this file."),
                );
            }
            Some(_) => {}
        }
    }
    if !problems.0.is_empty() {
        return Ok(invalid(problems.into_errors()));
    }

    let (product_rows, variant_rows): (Vec<&Row>, Vec<&Row>) = rows.iter().partition(|row| !row.is_variant());

    // What the shop already has under the SKUs this file talks about.
    let mut wanted: Vec<Value> = product_rows
        .iter()
        .filter_map(|row| row.filled("sku"))
        .map(Value::from)
        .collect();
    wanted.extend(
        variant_rows
            .iter()
            .filter_map(|row| row.filled("parent_sku"))
            .map(Value::from),
    );
    let known: HashMap<String, Value> = table("products")
        .within("sku", wanted)
        .get()?
        .into_iter()
        .map(|product| (text(&product, "sku").to_lowercase(), product))
        .collect();

    let has_variants: HashSet<String> = variant_rows
        .iter()
        .filter_map(|row| row.filled("parent_sku"))
        .map(str::to_lowercase)
        .collect();

    let mut slugs = Slugs::load(&product_rows, &known)?;
    let mut products = Vec::new();

    for row in &product_rows {
        let sku = row.filled("sku").unwrap_or_default();
        let existing = known.get(&sku.to_lowercase());

        if existing.is_some() && !update {
            skipped += 1;
            continue;
        }

        let with_variants = has_variants.contains(&sku.to_lowercase());
        if let Some(plan) = plan_product(row, existing, with_variants, &mut slugs, &mut problems) {
            products.push(plan);
        }
    }

    // Variants are matched inside their own product, which may be further down in this same file.
    let parent_ids: Vec<Value> = has_variants
        .iter()
        .filter_map(|sku| known.get(sku))
        .map(|product| json!(int(product, "id")))
        .collect();
    let known_variants = all(|| table("variants").within("product_id", parent_ids.clone()))?;
    let in_file: HashMap<String, &Row> = product_rows
        .iter()
        .map(|row| (row.filled("sku").unwrap_or_default().to_lowercase(), *row))
        .collect();

    let mut variants = Vec::new();
    for row in &variant_rows {
        let sku = row.filled("sku").unwrap_or_default();
        let parent_sku = row.filled("parent_sku").unwrap_or_default();
        let parent = known.get(&parent_sku.to_lowercase());

        if parent.is_none() && !in_file.contains_key(&parent_sku.to_lowercase()) {
            problems.add(
                row.line,
                format!("no product has the SKU {parent_sku}. Add it as a row of its own, or fix parent_sku."),
            );
            continue;
        }

        let digital = match in_file
            .get(&parent_sku.to_lowercase())
            .and_then(|parent| parent.filled("kind"))
        {
            Some(kind) => kind.eq_ignore_ascii_case("digital"),
            None => parent.is_some_and(|parent| text(parent, "kind") == "digital"),
        };
        if digital {
            problems.add(row.line, "a digital product can't have variants.");
            continue;
        }

        let existing = parent.and_then(|parent| {
            known_variants.iter().find(|variant| {
                int(variant, "product_id") == int(parent, "id") && text(variant, "sku").eq_ignore_ascii_case(sku)
            })
        });
        if existing.is_some() && !update {
            skipped += 1;
            continue;
        }

        if let Some(plan) = plan_variant(row, existing, &mut problems) {
            variants.push(plan);
        }
    }

    if !problems.0.is_empty() {
        return Ok(invalid(problems.into_errors()));
    }
    if writes_needed(&products, &variants) > MAX_WRITES {
        return Ok(refuse(
            "That file changes too much in one go. Split it into files of about 200 rows and import them one after another.",
        ));
    }

    let report = write(products, variants, &known, &known_variants)?;

    host::emit(
        "catalog.imported",
        json!({
            "products_added": report.products_added,
            "products_updated": report.products_updated,
            "variants_added": report.variants_added,
            "variants_updated": report.variants_updated,
            "skipped": skipped,
        }),
    );

    let mut message = format!(
        "Imported: {} added, {} updated.",
        count(report.products_added, "product"),
        report.products_updated
    );
    if report.variants_added + report.variants_updated > 0 {
        message.push_str(&format!(
            " Variants: {} added, {} updated.",
            report.variants_added, report.variants_updated
        ));
    }
    if skipped > 0 {
        message.push_str(&format!(" {} left as they were.", count(skipped, "row")));
    }

    Ok(redirect_with(&format!("{}/products", req.ctx.admin), &message))
}

fn count(number: usize, noun: &str) -> String {
    match number {
        1 => format!("1 {noun}"),
        number => format!("{number} {noun}s"),
    }
}

/// Every row of a query, a thousand at a time.
fn all(query: impl Fn() -> host::Query) -> Res<Vec<Value>> {
    let mut rows = Vec::new();

    loop {
        let page = query().order("id", "asc").limit(1000).offset(rows.len() as u64).get()?;
        let last = page.len() < 1000;
        rows.extend(page);

        if last {
            return Ok(rows);
        }
    }
}

/// Hands out a free slug to each new product, checking the shop and the file itself.
struct Slugs {
    taken: HashSet<String>,
}

impl Slugs {
    fn load(rows: &[&Row], known: &HashMap<String, Value>) -> Res<Self> {
        let candidates: Vec<Value> = rows
            .iter()
            .filter(|row| !known.contains_key(&row.filled("sku").unwrap_or_default().to_lowercase()))
            .flat_map(|row| Self::candidates(row))
            .map(Value::from)
            .collect();

        let taken = match candidates.is_empty() {
            true => HashSet::new(),
            false => table("products")
                .within("slug", candidates)
                .get()?
                .iter()
                .map(|product| text(product, "slug").to_owned())
                .collect(),
        };

        Ok(Self { taken })
    }

    /// The slug a row asks for, and the one it falls back to when that is taken.
    fn candidates(row: &Row) -> Vec<String> {
        let base = match slugify(row.filled("slug").unwrap_or_default()) {
            slug if slug.is_empty() => slugify(row.filled("name").unwrap_or_default()),
            slug => slug,
        };
        let with_sku = slugify(&format!("{base} {}", row.filled("sku").unwrap_or_default()));

        vec![base, with_sku]
            .into_iter()
            .filter(|slug| !slug.is_empty())
            .collect()
    }

    fn claim(&mut self, row: &Row) -> Option<String> {
        let free = Self::candidates(row)
            .into_iter()
            .find(|slug| !self.taken.contains(slug))?;
        self.taken.insert(free.clone());

        Some(free)
    }
}

fn whole_number(row: &Row, column: &str, problems: &mut Problems) -> Option<i64> {
    let typed = row.filled(column)?;

    match typed.parse::<i64>() {
        Ok(number) if (0..=1_000_000_000).contains(&number) => Some(number),
        _ => {
            problems.add(row.line, format!("{column} must be a whole number, like 12."));
            None
        }
    }
}

fn names(cell: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();

    for name in cell.split('|').map(str::trim).filter(|name| !name.is_empty()) {
        let name = truncate(name, 100);
        if !slugify(&name).is_empty() && !names.iter().any(|known| slugify(known) == slugify(&name)) {
            names.push(name);
        }
    }

    names.truncate(20);
    names
}

fn plan_product(
    row: &Row,
    existing: Option<&Value>,
    with_variants: bool,
    slugs: &mut Slugs,
    problems: &mut Problems,
) -> Option<ProductPlan> {
    let before = problems.0.len();
    let mut values = Map::new();
    let is_new = existing.is_none();

    match row.filled("name") {
        Some(name) => {
            values.insert("name".into(), json!(truncate(name, 250)));
        }
        None if is_new => problems.add(row.line, "a new product needs a name."),
        None => {}
    }

    if is_new && row.filled("name").is_some() {
        match slugs.claim(row) {
            Some(slug) => {
                values.insert("slug".into(), json!(slug));
            }
            None => problems.add(
                row.line,
                "another product already has this name's address. Give the row a slug of its own.",
            ),
        }
    }

    let price = match row.filled("price") {
        Some(typed) => match parse_money(typed) {
            Some(price) => {
                values.insert("price".into(), json!(price));
                Some(price)
            }
            None => {
                problems.add(row.line, "enter the price like 19.99.");
                None
            }
        },
        None if is_new => {
            problems.add(row.line, "a new product needs a price.");
            None
        }
        None => existing.map(|product| int(product, "price")),
    };

    match row.cell("sale_price") {
        Some("") => {
            values.insert("sale_price".into(), Value::Null);
        }
        Some(typed) => match parse_money(typed) {
            Some(sale) if price.is_none_or(|price| sale < price) => {
                values.insert("sale_price".into(), json!(sale));
            }
            Some(_) => problems.add(row.line, "the sale price must be lower than the price."),
            None => problems.add(row.line, "enter the sale price like 14.99, or leave it empty."),
        },
        None => {
            let sale = existing.and_then(|product| product["sale_price"].as_i64());
            if row.filled("price").is_some() && sale.zip(price).is_some_and(|(sale, price)| sale >= price) {
                problems.add(
                    row.line,
                    "the price would fall to the product's sale price or below. Add a sale_price column to change both.",
                );
            }
        }
    }

    let was = existing.map(|product| text(product, "kind")).unwrap_or("simple");
    let kind = match row.filled("kind").map(str::to_lowercase).as_deref() {
        _ if with_variants => "variable",
        Some("variable") if was != "variable" => {
            problems.add(
                row.line,
                "a product with options needs its variants: add a row for each, with this SKU as parent_sku.",
            );
            was
        }
        Some("simple") if was != "variable" => "simple",
        Some("digital") if was != "variable" => "digital",
        Some("simple" | "digital") => {
            problems.add(
                row.line,
                "this product has variants, so its kind can't change here. Edit it in the shop instead.",
            );
            was
        }
        Some("variable") | None => was,
        Some(_) => {
            problems.add(row.line, "kind must be simple or digital.");
            was
        }
    };
    if is_new || kind != was {
        values.insert("kind".into(), json!(kind));
    }

    let state = match row.filled("status").map(str::to_lowercase).as_deref() {
        Some(state @ ("active" | "draft" | "archived")) => {
            values.insert("status".into(), json!(state));
            state.to_owned()
        }
        Some(_) => {
            problems.add(row.line, "status must be active, draft or archived.");
            String::new()
        }
        None if is_new => {
            values.insert("status".into(), json!("draft"));
            "draft".to_owned()
        }
        None => existing
            .map(|product| text(product, "status").to_owned())
            .unwrap_or_default(),
    };

    let mut link = |column: &str, values: &mut Map<String, Value>| -> Option<String> {
        let typed = row.cell(column)?;
        if typed.is_empty() || is_link(typed) {
            values.insert(column.into(), json!(typed));
            return Some(typed.to_owned());
        }

        problems.add(
            row.line,
            format!("{column} must be a path on this site or an https address."),
        );
        None
    };
    link("image", &mut values);
    let download_url = link("download_url", &mut values)
        .or_else(|| existing.map(|product| text(product, "download_url").to_owned()))
        .unwrap_or_default();

    if kind == "digital" && state == "active" && download_url.is_empty() {
        problems.add(
            row.line,
            "a digital product needs its download_url before it goes on sale.",
        );
    }

    if let Some(cell) = row.cell("gallery") {
        let pictures: Vec<&str> = cell.split('|').map(str::trim).filter(|url| !url.is_empty()).collect();

        if pictures.iter().all(|url| is_link(url)) {
            values.insert(
                "gallery".into(),
                json!(pictures.into_iter().take(12).collect::<Vec<_>>()),
            );
        } else {
            problems.add(
                row.line,
                "every gallery image must be a path on this site or an https address.",
            );
        }
    }

    match row.filled("featured").map(str::to_lowercase).as_deref() {
        Some("yes" | "true" | "1" | "y" | "si" | "sí") => {
            values.insert("featured".into(), json!(true));
        }
        Some("no" | "false" | "0" | "n") => {
            values.insert("featured".into(), json!(false));
        }
        Some(_) => problems.add(row.line, "featured must be yes or no."),
        None => {}
    }

    match row.filled("tax_class").map(str::to_lowercase).as_deref() {
        Some(class @ ("standard" | "reduced" | "zero")) => {
            values.insert("tax_class".into(), json!(class));
        }
        Some(_) => problems.add(row.line, "tax_class must be standard, reduced or zero."),
        None if is_new => {
            values.insert("tax_class".into(), json!("standard"));
        }
        None => {}
    }

    for column in ["weight", "low_stock_threshold"] {
        if let Some(number) = whole_number(row, column, problems) {
            values.insert(column.into(), json!(number));
        }
    }
    for (column, limit) in [("summary", 500), ("description", 20_000), ("barcode", 100)] {
        if let Some(typed) = row.cell(column) {
            values.insert(column.into(), json!(truncate(typed, limit)));
        }
    }
    if let Some(cell) = row.cell("options") {
        let options: Vec<&str> = cell
            .split(['|', ','])
            .map(str::trim)
            .filter(|option| !option.is_empty())
            .take(5)
            .collect();
        values.insert("options".into(), json!(options));
    }

    let stock = whole_number(row, "stock", problems);
    if stock.is_some() && kind == "variable" {
        problems.add(
            row.line,
            "a product with variants takes its stock from them. Leave stock empty on this row.",
        );
    } else if stock.is_some() && kind == "digital" {
        problems.add(row.line, "a digital product has no stock. Leave stock empty.");
    } else if stock.is_some() {
        values.insert("manage_stock".into(), json!(true));
    }

    if is_new {
        values.insert("sku".into(), json!(row.filled("sku").unwrap_or_default()));
        for (column, blank) in [
            ("summary", json!("")),
            ("description", json!("")),
            ("gallery", json!([])),
            ("options", json!([])),
        ] {
            values.entry(column).or_insert(blank);
        }
    }

    (problems.0.len() == before).then(|| ProductPlan {
        sku: row.filled("sku").unwrap_or_default().to_lowercase(),
        existing: existing.cloned(),
        values,
        stock,
        categories: row.cell("categories").map(names),
        tags: row.cell("tags").map(names),
    })
}

fn plan_variant(row: &Row, existing: Option<&Value>, problems: &mut Problems) -> Option<VariantPlan> {
    let before = problems.0.len();
    let mut values = Map::new();

    match row.filled("name") {
        Some(name) => {
            values.insert("name".into(), json!(truncate(name, 250)));
        }
        None if existing.is_none() => problems.add(row.line, "a new variant needs a name, like M / Blue."),
        None => {}
    }

    match row.cell("price") {
        Some("") => {
            values.insert("price".into(), Value::Null);
        }
        Some(typed) => match parse_money(typed) {
            Some(price) => {
                values.insert("price".into(), json!(price));
            }
            None => problems.add(row.line, "enter the price like 19.99, or leave it empty."),
        },
        None => {}
    }

    match row.filled("status").map(str::to_lowercase).as_deref() {
        Some("active") => {
            values.insert("active".into(), json!(true));
        }
        Some("draft" | "archived" | "inactive") => {
            values.insert("active".into(), json!(false));
        }
        Some(_) => problems.add(row.line, "status must be active or inactive for a variant."),
        None if existing.is_none() => {
            values.insert("active".into(), json!(true));
        }
        None => {}
    }

    if let Some(weight) = whole_number(row, "weight", problems) {
        values.insert("weight".into(), json!(weight));
    }
    if let Some(barcode) = row.cell("barcode") {
        values.insert("barcode".into(), json!(truncate(barcode, 100)));
    }
    if existing.is_none() {
        values.insert("sku".into(), json!(row.filled("sku").unwrap_or_default()));
    }

    let stock = whole_number(row, "stock", problems);

    (problems.0.len() == before).then(|| VariantPlan {
        parent_sku: row.filled("parent_sku").unwrap_or_default().to_lowercase(),
        existing: existing.cloned(),
        values,
        stock,
    })
}

fn writes_needed(products: &[ProductPlan], variants: &[VariantPlan]) -> usize {
    let links = |names: &Option<Vec<String>>| names.as_ref().map_or(0, |names| 1 + 2 * names.len());
    let parents: HashSet<&str> = variants.iter().map(|variant| variant.parent_sku.as_str()).collect();

    let for_products: usize = products
        .iter()
        .map(|plan| 1 + 2 * usize::from(plan.stock.is_some()) + links(&plan.categories) + links(&plan.tags))
        .sum();

    20 + for_products + variants.len() * 3 + parents.len() * 6
}

#[derive(Default)]
struct Report {
    products_added: usize,
    products_updated: usize,
    variants_added: usize,
    variants_updated: usize,
}

/// What is kept at the main location, so a row's stock can be compared with it without asking again.
struct Shelf {
    location: i64,
    levels: HashMap<(i64, i64), (i64, i64)>,
}

impl Shelf {
    fn load(product_ids: Vec<Value>) -> Res<Self> {
        let location = catalog::default_location()?;
        let levels = all(|| {
            table("stock_levels")
                .eq("location_id", location)
                .within("product_id", product_ids.clone())
        })?
        .iter()
        .map(|level| {
            (
                (int(level, "product_id"), int(level, "variant_id")),
                (int(level, "id"), int(level, "quantity")),
            )
        })
        .collect();

        Ok(Self { location, levels })
    }

    fn held(&self, product: i64, variant: i64) -> i64 {
        self.levels
            .get(&(product, variant))
            .map_or(0, |(_, quantity)| *quantity)
    }

    /// Set what is on the shelf, and note the difference in the stock history.
    fn put(&self, product: i64, variant: i64, quantity: i64) -> Res<()> {
        let before = self.held(product, variant);

        match self.levels.get(&(product, variant)) {
            Some((level, _)) if quantity != before => {
                table("stock_levels")
                    .eq("id", *level)
                    .update(json!({ "quantity": quantity }))?;
            }
            Some(_) => {}
            None => {
                host::insert(
                    "stock_levels",
                    json!({ "product_id": product, "variant_id": variant, "location_id": self.location, "quantity": quantity }),
                )?;
            }
        }

        if quantity != before {
            catalog::record(
                product,
                variant,
                self.location,
                quantity - before,
                "adjust",
                "",
                "Imported from a file",
            )?;
        }

        Ok(())
    }
}

/// The ids of the categories or tags with these names, adding the ones the shop doesn't have yet.
fn terms(kind: &'static str, known: &mut HashMap<String, i64>, names: &[String]) -> Res<Vec<i64>> {
    let mut ids = Vec::new();

    for name in names {
        let slug = slugify(name);
        let id = match known.get(&slug) {
            Some(id) => *id,
            None => {
                let mut values = json!({ "name": name, "slug": slug });
                if kind == "categories" {
                    values["description"] = json!("");
                    values["position"] = json!(known.len() as i64);
                }

                let id = host::insert(kind, values)?;
                known.insert(slug, id);
                id
            }
        };
        ids.push(id);
    }

    Ok(ids)
}

fn link(table_name: &'static str, column: &str, product: i64, ids: &[i64], replace: bool) -> Res<()> {
    if replace {
        table(table_name).eq("product_id", product).delete()?;
    }
    for id in ids {
        host::insert_ignore(table_name, json!({ "product_id": product, column: id }))?;
    }

    Ok(())
}

fn write(
    products: Vec<ProductPlan>,
    variants: Vec<VariantPlan>,
    known: &HashMap<String, Value>,
    known_variants: &[Value],
) -> Res<Report> {
    let mut report = Report::default();

    let by_slug = |rows: Vec<Value>| -> HashMap<String, i64> {
        rows.iter()
            .map(|row| (text(row, "slug").to_owned(), int(row, "id")))
            .collect()
    };
    let mut categories = by_slug(table("categories").limit(1000).get()?);
    let mut tags = by_slug(table("tags").limit(1000).get()?);

    let shelf = Shelf::load(known.values().map(|product| json!(int(product, "id"))).collect())?;
    let mut ids: HashMap<String, i64> = known
        .iter()
        .map(|(sku, product)| (sku.clone(), int(product, "id")))
        .collect();

    for mut plan in products {
        let id = match &plan.existing {
            Some(product) => {
                let id = int(product, "id");
                if let Some(stock) = plan.stock {
                    let total = int(product, "stock") + stock - shelf.held(id, 0);
                    plan.values.insert("stock".into(), json!(total));
                }
                if !plan.values.is_empty() {
                    table("products").eq("id", id).update(Value::Object(plan.values))?;
                }
                report.products_updated += 1;
                id
            }
            None => {
                plan.values.insert("stock".into(), json!(plan.stock.unwrap_or(0)));
                report.products_added += 1;
                host::insert("products", Value::Object(plan.values))?
            }
        };
        ids.insert(plan.sku, id);

        if let Some(stock) = plan.stock {
            shelf.put(id, 0, stock)?;
        }
        if let Some(names) = &plan.categories {
            let chosen = terms("categories", &mut categories, names)?;
            link(
                "product_categories",
                "category_id",
                id,
                &chosen,
                plan.existing.is_some(),
            )?;
        }
        if let Some(names) = &plan.tags {
            let chosen = terms("tags", &mut tags, names)?;
            link("product_tags", "tag_id", id, &chosen, plan.existing.is_some())?;
        }
    }

    let mut parents: Vec<i64> = Vec::new();
    let mut counted: HashSet<i64> = HashSet::new();
    let mut added_to: HashMap<i64, i64> = HashMap::new();

    for mut plan in variants {
        let Some(product) = ids.get(&plan.parent_sku).copied() else {
            return Err(format!("the product {} was not written", plan.parent_sku));
        };
        if !parents.contains(&product) {
            parents.push(product);
        }

        let id = match &plan.existing {
            Some(variant) => {
                let id = int(variant, "id");
                if let Some(stock) = plan.stock {
                    let total = int(variant, "stock") + stock - shelf.held(product, id);
                    plan.values.insert("stock".into(), json!(total));
                }
                if !plan.values.is_empty() {
                    table("variants").eq("id", id).update(Value::Object(plan.values))?;
                }
                report.variants_updated += 1;
                id
            }
            None => {
                let already = known_variants
                    .iter()
                    .filter(|variant| int(variant, "product_id") == product)
                    .count() as i64;
                let position = added_to.entry(product).or_insert(already);

                plan.values.insert("product_id".into(), json!(product));
                plan.values.insert("position".into(), json!(*position));
                plan.values.insert("stock".into(), json!(plan.stock.unwrap_or(0)));
                plan.values.entry("barcode").or_insert(json!(""));
                *position += 1;
                report.variants_added += 1;

                host::insert("variants", Value::Object(plan.values))?
            }
        };

        if let Some(stock) = plan.stock {
            shelf.put(product, id, stock)?;
            counted.insert(product);
        }
    }

    // A product that gained variants keeps its stock on them from now on...
    for product in parents {
        let was_variable = known
            .values()
            .any(|known| int(known, "id") == product && text(known, "kind") == "variable");

        if !was_variable {
            table("stock_levels")
                .eq("product_id", product)
                .eq("variant_id", 0)
                .delete()?;
        }
        let mut changes = json!({ "kind": "variable" });
        if counted.contains(&product) {
            changes["manage_stock"] = json!(true);
        }
        table("products").eq("id", product).update(changes)?;
        catalog::recount(product, 0)?;
    }

    Ok(report)
}

/// Read the file into rows, by the column names in its first line.
fn read(file: &str) -> Result<Vec<Row>, String> {
    let mut lines = parse(file)?.into_iter();
    let Some((_, header)) = lines.next() else {
        return Err("That file is empty.".into());
    };

    let mut columns: Vec<Option<&'static str>> = Vec::new();
    for title in &header {
        let title = title.trim().to_lowercase().replace([' ', '-'], "_");
        let column = COLUMNS.iter().map(|(name, _)| *name).find(|name| *name == title);

        if column.is_some() && columns.contains(&column) {
            return Err(format!("The column {title} appears twice."));
        }
        columns.push(column);
    }
    if !columns.contains(&Some("sku")) {
        return Err(
            "The first row must name the columns, and one of them must be sku. Download the template to see how."
                .into(),
        );
    }

    Ok(lines
        .map(|(line, fields)| Row {
            line,
            cells: columns
                .iter()
                .zip(fields.into_iter().chain(std::iter::repeat(String::new())))
                .filter_map(|(column, field)| Some(((*column)?, field.trim().to_owned())))
                .collect(),
        })
        .collect())
}

/// The separator spreadsheets used for this file: a comma, or a semicolon or tab where commas
/// write decimals.
fn separator(file: &str) -> char {
    let header = file.lines().next().unwrap_or_default();
    let times = |separator: char| header.matches(separator).count();

    [';', '\t']
        .into_iter()
        .filter(|candidate| times(*candidate) > times(','))
        .max_by_key(|candidate| times(*candidate))
        .unwrap_or(',')
}

/// CSV as spreadsheets write it: values may be quoted, a quoted value may hold separators and
/// line breaks, and a doubled quote stands for one. Each row comes with the line it started on.
fn parse(file: &str) -> Result<Vec<(usize, Vec<String>)>, String> {
    let file = file.strip_prefix('\u{feff}').unwrap_or(file);
    let separator = separator(file);

    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let (mut line, mut started, mut quoted) = (1, 1, false);
    let mut chars = file.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '\n' {
            line += 1;
        }

        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    field.push('"');
                }
                '"' => quoted = false,
                _ => field.push(c),
            }
            continue;
        }

        match c {
            '"' if field.trim().is_empty() => {
                field.clear();
                quoted = true;
            }
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push((started, std::mem::take(&mut row)));
                started = line;
            }
            c if c == separator => row.push(std::mem::take(&mut field)),
            _ => field.push(c),
        }
    }

    if quoted {
        return Err(format!("A quoted value that starts on line {started} is never closed."));
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push((started, row));
    }

    rows.retain(|(_, fields)| fields.iter().any(|field| !field.trim().is_empty()));

    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_is_read_as_spreadsheets_write_it() {
        let file = "\u{feff}sku,name,description\r\nA-1,\"Mug, large\",\"Says \"\"hi\"\"\non two lines\"\r\n\r\nA-2,Plate,\r\n";
        let rows = parse(file).expect("valid");

        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows[1],
            (
                2,
                vec![
                    "A-1".to_owned(),
                    "Mug, large".to_owned(),
                    "Says \"hi\"\non two lines".to_owned()
                ]
            )
        );
        // The blank line is dropped, and the next row still knows where it is in the file.
        assert_eq!(rows[2].0, 5);

        assert!(parse("sku,name\nA-1,\"never closed").is_err());
    }

    #[test]
    fn semicolons_and_tabs_are_recognized_from_the_header() {
        let rows = read("SKU;Name;Price\nA-1;Mug;12,50\n").expect("valid");
        assert_eq!(rows[0].cell("price"), Some("12,50"));
        assert_eq!(rows[0].cell("stock"), None);

        let rows = read("sku\tparent sku\tunknown\nA-1\tA\tx\n").expect("valid");
        assert_eq!(rows[0].filled("parent_sku"), Some("A"));
        assert_eq!(rows[0].cells.len(), 2);
    }

    #[test]
    fn a_file_needs_a_sku_column_named_once() {
        assert!(read("name,price\nMug,1\n").is_err());
        assert!(read("sku,name,sku\nA,Mug,B\n").is_err());
        assert!(read("").is_err());
    }

    #[test]
    fn names_are_split_trimmed_and_named_once() {
        assert_eq!(names(" Shirts | Summer || shirts "), ["Shirts", "Summer"]);
        assert!(names(" | ").is_empty());
    }
}
