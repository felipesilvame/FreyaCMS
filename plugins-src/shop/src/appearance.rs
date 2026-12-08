//! How the shop's pages look: the page templates that frame them, the menus shown around them,
//! and whether the site's own header, navigation and footer appear. The Appearance screen sets
//! it all, and the `options` table keeps it.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::admin::ui;
use crate::host::{self, Res, int, table, text};
use crate::util::{Req, redirect_with, status};

pub struct Appearance {
    /// Page templates, by the pages they frame. 0 is the shop's standard layout.
    pub catalog_template: i64,
    pub product_template: i64,
    pub pages_template: i64,
    /// Menus shown in place of the site's own while a visitor is in the shop. 0 keeps the site's.
    pub navigation_menu: i64,
    pub footer_menu: i64,
    /// The site's frame around pages without a template. A template brings its own choices.
    pub show_header: bool,
    pub show_navigation: bool,
    pub show_footer: bool,
    /// The shop's own bar: Shop, My orders, Cart.
    pub shop_bar: bool,
}

impl Appearance {
    /// A shop nobody styled yet shows everything and frames nothing.
    pub fn load() -> Res<Self> {
        let stored: BTreeMap<String, String> = table("options")
            .get()?
            .iter()
            .map(|row| (text(row, "name").to_owned(), text(row, "value").to_owned()))
            .collect();
        let id = |name: &str| stored.get(name).and_then(|value| value.parse().ok()).unwrap_or(0);
        let on = |name: &str| stored.get(name).is_none_or(|value| value != "0");

        Ok(Self {
            catalog_template: id("catalog_template"),
            product_template: id("product_template"),
            pages_template: id("pages_template"),
            navigation_menu: id("navigation_menu"),
            footer_menu: id("footer_menu"),
            show_header: on("show_header"),
            show_navigation: on("show_navigation"),
            show_footer: on("show_footer"),
            shop_bar: on("shop_bar"),
        })
    }
}

pub fn handle(req: &Req, action: &str) -> Res<Value> {
    match action {
        "index" => show(req),
        "update" => update(req),
        _ => Ok(status(404)),
    }
}

/// A dropdown of the site's templates or menus, after the choice that keeps things as they are.
fn choice(name: &str, label: &str, standard: &str, rows: &[Value], title: &str) -> Value {
    let options = std::iter::once(json!({ "value": "", "label": standard }))
        .chain(
            rows.iter()
                .map(|row| json!({ "value": int(row, "id").to_string(), "label": text(row, title) })),
        )
        .collect();

    ui::choices(name, label, "select", options)
}

fn show(req: &Req) -> Res<Value> {
    let look = Appearance::load()?;
    let templates = host::templates();
    let menus = host::menus();
    let chosen = |id: i64| if id > 0 { id.to_string() } else { String::new() };

    let fields = vec![
        ui::heading(
            "Page layout",
            "A template frames the page with its own blocks. Its Content block is where the shop's standard page goes, unless the template places the Catalog or Product blocks itself.",
        ),
        choice(
            "catalog_template",
            "Catalog, categories and tags",
            "Standard layout",
            &templates,
            "title",
        ),
        choice(
            "product_template",
            "Product pages",
            "Standard layout",
            &templates,
            "title",
        ),
        choice(
            "pages_template",
            "Cart, checkout, orders and account",
            "Standard layout",
            &templates,
            "title",
        ),
        ui::heading(
            "Menus",
            "Shown in place of the site's own menus on every page of the shop. Build them under Menus, where the shop's front page, categories and tags can be added.",
        ),
        choice(
            "navigation_menu",
            "Navigation menu",
            "The site's own menu",
            &menus,
            "name",
        ),
        choice("footer_menu", "Footer menu", "The site's own menu", &menus, "name"),
        ui::heading(
            "Header, navigation and footer",
            "For pages without a template. A template decides these for the pages it frames.",
        ),
        ui::field("show_header", "Show the site's header", "toggle"),
        ui::field("show_navigation", "Show the site's navigation", "toggle"),
        ui::field("show_footer", "Show the site's footer", "toggle"),
        ui::help(
            ui::field("shop_bar", "Show the shop's bar: Shop, My orders, Cart", "toggle"),
            "Left out on pages whose template has a Shop menu block.",
        ),
    ];

    let intro = if templates.is_empty() {
        "There are no templates yet. Create a page under Pages, mark it as a template, and add the shop's blocks to it: the pieces of a product, the pieces of the catalog, the shop menu, search, categories and tags."
    } else {
        "Templates are pages marked as templates under Pages. Add the shop's blocks to one to lay out the catalog or a product your own way, and choose on the template whether the site's header, navigation and footer show."
    };

    Ok(ui::screen(
        "Appearance",
        vec![
            ui::notice("info", intro),
            json!({
                "type": "form",
                "action": format!("{}/appearance", req.ctx.admin),
                "method": "post",
                "submit": "Save",
                "columns": 2,
                "fields": fields,
                "values": {
                    "catalog_template": chosen(look.catalog_template),
                    "product_template": chosen(look.product_template),
                    "pages_template": chosen(look.pages_template),
                    "navigation_menu": chosen(look.navigation_menu),
                    "footer_menu": chosen(look.footer_menu),
                    "show_header": look.show_header,
                    "show_navigation": look.show_navigation,
                    "show_footer": look.show_footer,
                    "shop_bar": look.shop_bar,
                },
            }),
            json!({
                "type": "actions",
                "items": [ui::go("Pages and templates", "/admin/pages".into()), ui::go("Menus", "/admin/menus".into())],
            }),
        ],
    ))
}

fn update(req: &Req) -> Res<Value> {
    let templates = host::ids(&host::templates(), "id");
    let menus = host::ids(&host::menus(), "id");

    // A template or menu deleted since the form was opened is not kept.
    let one_of = |name: &str, known: &[Value]| {
        let id = req.field_int(name);
        if known.contains(&json!(id)) { id } else { 0 }.to_string()
    };
    let on = |name: &str| if req.field_on(name) { "1" } else { "0" }.to_owned();

    let options = [
        ("catalog_template", one_of("catalog_template", &templates)),
        ("product_template", one_of("product_template", &templates)),
        ("pages_template", one_of("pages_template", &templates)),
        ("navigation_menu", one_of("navigation_menu", &menus)),
        ("footer_menu", one_of("footer_menu", &menus)),
        ("show_header", on("show_header")),
        ("show_navigation", on("show_navigation")),
        ("show_footer", on("show_footer")),
        ("shop_bar", on("shop_bar")),
    ];

    table("options").delete()?;
    for (name, value) in options {
        host::insert("options", json!({ "name": name, "value": value }))?;
    }

    Ok(redirect_with(
        &format!("{}/appearance", req.ctx.admin),
        "The shop's appearance was saved.",
    ))
}
