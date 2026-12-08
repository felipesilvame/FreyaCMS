//! The shop's blocks. Some stand on their own anywhere on the site: a product, a grid, the shop
//! menu, a search box. Others show one piece of the page being viewed, such as the product's
//! pictures or the catalog's results, and are what a page template lays the shop's pages out with.

use serde_json::Value;

use crate::catalog;
use crate::host::{self, Res, int, table, text};
use crate::listing::{Listing, Taxonomy};
use crate::util::{Ctx, escape};
use crate::views;

/// What a block can tell about the page it is drawn on. On the shop's own pages that is the
/// product or the listing being viewed and whose cart it is. Inside a post there is none of it.
pub struct Scene<'a> {
    pub ctx: &'a Ctx,
    /// Drawn for a visitor right now. Otherwise the editor is showing the block, and a piece
    /// with no page to take its product from draws an example instead of nothing.
    pub live: bool,
    pub product: Option<&'a Value>,
    pub listing: Option<&'a Listing>,
    /// How many things are in the visitor's cart, when the shop knows who is looking.
    pub cart_count: Option<i64>,
    pub signed_in: bool,
}

/// The blocks that place the pieces of the product being viewed. A template holding one of them
/// lays the product page out itself, so the shop adds nothing of its own.
pub const PRODUCT_PIECES: [&str; 7] = [
    "product_gallery",
    "product_title",
    "product_price",
    "product_buy",
    "product_summary",
    "product_description",
    "product_meta",
];

/// The same for the catalog page.
pub const CATALOG_PIECES: [&str; 4] = [
    "catalog_intro",
    "catalog_toolbar",
    "catalog_products",
    "catalog_pagination",
];

const NOTHING_CHOSEN: &str = r#"<p class="shop-notice shop-notice-error">Choose a product that is on sale.</p>"#;
const NOTHING_TO_SHOW: &str = r#"<p class="shop-empty">Add a product to the shop to see this block.</p>"#;

pub fn render(scene: &Scene, name: &str, data: &Value) -> Res<String> {
    let ctx = scene.ctx;

    match name {
        // A whole product page inside a post: the article sells what it writes about.
        "product" => match chosen(data)? {
            Some(product) => views::product(ctx, &product, true),
            None => Ok(NOTHING_CHOSEN.to_owned()),
        },
        "buy_button" => match chosen(data)? {
            Some(product) => {
                let variants = catalog::active_variants(int(&product, "id"))?;
                let price = catalog::price(ctx, &product, None);

                Ok(format!(
                    r#"<div class="shop-buy-box"><p class="shop-buy-box-name"><a href="{}">{}</a> {}</p>{}</div>"#,
                    escape(&catalog::product_url(ctx, &product)),
                    escape(text(&product, "name")),
                    views::price_html(ctx, &price, catalog::is_variable(&product)),
                    views::buy_form(ctx, &product, &variants, written(data, "label", "Add to cart")),
                ))
            }
            None => Ok(NOTHING_CHOSEN.to_owned()),
        },
        "product_grid" => {
            let within = match data["category"].as_i64().filter(|id| *id > 0) {
                Some(category) => Some(catalog::linked_products("product_categories", "category_id", category)?),
                None => None,
            };

            let products = table("products")
                .eq("status", "active")
                .when(data["featured_only"] == true, |query| query.eq("featured", true))
                .when(within.is_some(), |query| {
                    query.within("id", within.clone().unwrap_or_default())
                })
                .order("featured", "desc")
                .order("id", "desc")
                .limit(count(data, 4, 24))
                .get()?;

            Ok(format!(
                "{}{}",
                heading(data, "shop-grid-title"),
                views::grid(ctx, &products, 0)?
            ))
        }

        "shop_menu" => {
            let categories = if data["categories"] == true {
                Taxonomy::Category.terms()?
            } else {
                Vec::new()
            };

            Ok(views::bar(
                ctx,
                &views::Bar {
                    categories: &categories,
                    // The editor shows the link, so the bar looks as a signed-in customer sees it.
                    account: data["account"] != false && (scene.signed_in || !scene.live),
                    cart: data["cart"] != false,
                    count: scene.cart_count,
                },
            ))
        }
        "search" => {
            let placeholder = escape(written(data, "placeholder", "Search products"));

            Ok(format!(
                r#"<form class="shop-toolbar" method="get" action="{site}"><input class="shop-input shop-search" type="search" name="q" value="{q}" placeholder="{placeholder}" aria-label="{placeholder}"><button class="shop-button" type="submit">Search</button></form>"#,
                site = ctx.site,
                q = escape(scene.listing.map(|listing| listing.search.as_str()).unwrap_or_default()),
            ))
        }
        "categories" => terms(scene, Taxonomy::Category, data),
        "tags" => terms(scene, Taxonomy::Tag, data),
        "breadcrumbs" => breadcrumbs(scene),

        "catalog_intro" => on_listing(scene, |listing| {
            let title = if data["title"] == true {
                format!(r#"<h2 class="shop-catalog-title">{}</h2>"#, escape(&listing.title(ctx)))
            } else {
                String::new()
            };

            Ok(format!("{title}{}", listing.intro()))
        }),
        "catalog_toolbar" => on_listing(scene, |listing| Ok(listing.toolbar())),
        "catalog_products" => on_listing(scene, |listing| {
            listing.results(
                ctx,
                data["columns"]
                    .as_str()
                    .and_then(|columns| columns.parse().ok())
                    .unwrap_or(0),
            )
        }),
        "catalog_pagination" => on_listing(scene, |listing| Ok(listing.pager())),

        "product_gallery" => on_product(scene, data, |product| Ok(views::gallery(product))),
        "product_title" => on_product(scene, data, |product| Ok(views::name(ctx, product))),
        "product_price" => on_product(scene, data, |product| {
            let variants = catalog::active_variants(int(product, "id"))?;
            Ok(views::price_line(ctx, product, &variants))
        }),
        "product_buy" => on_product(scene, data, |product| {
            let variants = catalog::active_variants(int(product, "id"))?;
            Ok(views::buy_box(
                ctx,
                product,
                &variants,
                written(data, "label", "Add to cart"),
            ))
        }),
        "product_summary" => on_product(scene, data, |product| Ok(views::summary(product))),
        "product_description" => on_product(scene, data, |product| {
            Ok(format!("{}{}", views::description(product), views::article(product)))
        }),
        "product_meta" => on_product(scene, data, |product| views::meta(ctx, product)),
        "related_products" => on_product(scene, data, |product| related(scene, product, data)),

        _ => Ok(String::new()),
    }
}

/// The product picked in the block's own settings, while it is on sale.
fn chosen(data: &Value) -> Res<Option<Value>> {
    Ok(host::find("products", data["product"].as_i64().unwrap_or(0))?
        .filter(|product| text(product, "status") == "active"))
}

/// The product a block is about: the one picked in the block, else the one on the page. The
/// editor has no page, so there the newest product stands in as an example.
fn product_for(scene: &Scene, data: &Value) -> Res<Option<Value>> {
    if data["product"].as_i64().is_some_and(|id| id > 0) {
        return chosen(data);
    }
    if let Some(product) = scene.product {
        return Ok(Some(product.clone()));
    }
    if scene.live {
        return Ok(None);
    }

    table("products").eq("status", "active").order("id", "desc").first()
}

/// Draw a piece of that product. A visitor sees nothing when there is none, and the editor is told why.
fn on_product(scene: &Scene, data: &Value, draw: impl FnOnce(&Value) -> Res<String>) -> Res<String> {
    match product_for(scene, data)? {
        Some(product) => draw(&product),
        None if scene.live => Ok(String::new()),
        None if data["product"].is_null() => Ok(NOTHING_TO_SHOW.to_owned()),
        None => Ok(NOTHING_CHOSEN.to_owned()),
    }
}

/// Draw with the listing being viewed. The editor gets the first page of the whole catalog.
fn on_listing(scene: &Scene, draw: impl FnOnce(&Listing) -> Res<String>) -> Res<String> {
    match scene.listing {
        Some(listing) => draw(listing),
        None if scene.live => Ok(String::new()),
        None => draw(&Listing::load(scene.ctx, None, "", "", 1)?),
    }
}

/// Every category or tag as a link, with the one being browsed marked.
fn terms(scene: &Scene, taxonomy: Taxonomy, data: &Value) -> Res<String> {
    let rows = taxonomy.terms()?;
    if rows.is_empty() {
        return Ok(String::new());
    }

    let current = |term: &Value| scene.listing.is_some_and(|listing| listing.is_at(taxonomy, term));
    let links = if data["style"] == "list" {
        let items: String = rows
            .iter()
            .map(|term| {
                format!(
                    r#"<li class="shop-term{}"><a href="{}">{}</a></li>"#,
                    if current(term) { " shop-term-current" } else { "" },
                    escape(&taxonomy.url(scene.ctx, term)),
                    escape(text(term, "name")),
                )
            })
            .collect();

        format!(r#"<ul class="shop-terms">{items}</ul>"#)
    } else {
        let chips: String = rows
            .iter()
            .map(|term| views::chip(&taxonomy.url(scene.ctx, term), text(term, "name"), current(term)))
            .collect();

        format!(r#"<p class="shop-chips">{chips}</p>"#)
    };

    Ok(format!("{}{links}", heading(data, "shop-block-title")))
}

/// The way back from where the visitor is: the shop, the category, the product.
fn breadcrumbs(scene: &Scene) -> Res<String> {
    let ctx = scene.ctx;
    let mut trail = Vec::new();

    if let Some(listing) = scene.listing {
        match &listing.term {
            Some((_, term)) => trail.push((None, text(term, "name").to_owned())),
            None => return Ok(String::new()),
        }
    } else {
        let Some(product) = product_for(scene, &Value::Null)? else {
            return Ok(String::new());
        };

        if let Some(category) = catalog::categories_of(int(&product, "id"))?.first() {
            trail.push((
                Some(Taxonomy::Category.url(ctx, category)),
                text(category, "name").to_owned(),
            ));
        }
        trail.push((None, text(&product, "name").to_owned()));
    }

    let steps: String = trail
        .iter()
        .map(|(href, label)| {
            let step = match href {
                Some(href) => format!(r#"<a href="{}">{}</a>"#, escape(href), escape(label)),
                None => format!(r#"<span class="shop-crumb-current">{}</span>"#, escape(label)),
            };
            format!(r#"<span class="shop-crumb-divider" aria-hidden="true">›</span>{step}"#)
        })
        .collect();

    Ok(format!(
        r#"<nav class="shop-crumbs" aria-label="Breadcrumb"><a href="{}">{}</a>{steps}</nav>"#,
        ctx.site,
        escape(&ctx.settings.text("catalog_title", "Shop")),
    ))
}

/// Other products from the same categories, then the shop's newest ones when those run short.
fn related(scene: &Scene, product: &Value, data: &Value) -> Res<String> {
    let id = int(product, "id");
    let wanted = count(data, 4, 12);

    let categories = host::ids(&table("product_categories").eq("product_id", id).get()?, "category_id");
    let mut alike = if categories.is_empty() {
        Vec::new()
    } else {
        host::ids(
            &table("product_categories").within("category_id", categories).get()?,
            "product_id",
        )
    };
    alike.retain(|other| other.as_i64() != Some(id));

    let others = || {
        table("products")
            .eq("status", "active")
            .wh("id", "!=", id)
            .order("featured", "desc")
            .order("id", "desc")
    };
    let mut products = if alike.is_empty() {
        Vec::new()
    } else {
        others().within("id", alike).limit(wanted).get()?
    };

    if (products.len() as u64) < wanted {
        let shown: Vec<i64> = products.iter().map(|product| int(product, "id")).collect();
        let newest = others().limit(wanted + shown.len() as u64).get()?;

        products.extend(
            newest
                .into_iter()
                .filter(|other| !shown.contains(&int(other, "id")))
                .take(wanted as usize - shown.len()),
        );
    }

    if products.is_empty() {
        return Ok(String::new());
    }

    Ok(format!(
        "{}{}",
        heading(data, "shop-grid-title"),
        views::grid(scene.ctx, &products, 0)?
    ))
}

/// The text typed into one of the block's fields, or `default` when it was left empty.
fn written<'a>(data: &'a Value, field: &str, default: &'a str) -> &'a str {
    match data[field].as_str().map(str::trim) {
        Some(text) if !text.is_empty() => text,
        _ => default,
    }
}

fn heading(data: &Value, class: &str) -> String {
    match written(data, "title", "") {
        "" => String::new(),
        title => format!(r#"<h3 class="{class}">{}</h3>"#, escape(title)),
    }
}

fn count(data: &Value, default: u64, most: u64) -> u64 {
    data["count"]
        .as_f64()
        .map(|count| count as u64)
        .unwrap_or(default)
        .clamp(1, most)
}
