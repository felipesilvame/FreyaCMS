//! The markup the shop's pages and blocks share. Every class starts with `shop-`, the only kind
//! FreyaCMS lets a plugin use, and every piece of text that came from a person is escaped.

use serde_json::Value;

use crate::catalog::{self, Price};
use crate::host::{self, Res, flag, int, table, text};
use crate::util::{Ctx, escape, paragraphs};

pub fn price_html(ctx: &Ctx, price: &Price, from: bool) -> String {
    let prefix = if from {
        r#"<span class="shop-price-from">From </span>"#
    } else {
        ""
    };

    if price.on_sale() {
        format!(
            r#"<span class="shop-price shop-price-sale">{prefix}<del class="shop-price-was">{}</del> <strong class="shop-price-now">{}</strong></span>"#,
            ctx.money(price.regular),
            ctx.money(price.current),
        )
    } else {
        format!(
            r#"<span class="shop-price">{prefix}<strong class="shop-price-now">{}</strong></span>"#,
            ctx.money(price.current)
        )
    }
}

/// The lowest price among a product's options, and whether they differ.
fn starting_price(ctx: &Ctx, product: &Value, variants: &[Value]) -> (Price, bool) {
    let mut prices: Vec<Price> = variants
        .iter()
        .map(|variant| catalog::price(ctx, product, Some(variant)))
        .collect();

    if prices.is_empty() {
        return (catalog::price(ctx, product, None), false);
    }

    prices.sort_by_key(|price| price.current);
    let differ = prices.first().map(|price| price.current) != prices.last().map(|price| price.current);

    (prices.swap_remove(0), differ)
}

fn in_stock(product: &Value, variants: &[Value]) -> bool {
    if !flag(product, "manage_stock") {
        return true;
    }
    if catalog::is_variable(product) {
        return variants.iter().any(|variant| int(variant, "stock") > 0);
    }

    int(product, "stock") > 0
}

pub fn image_html(product: &Value, class: &str) -> String {
    match text(product, "image") {
        "" => format!(r#"<div class="{class} shop-image-empty" aria-hidden="true"></div>"#),
        image => format!(
            r#"<img class="{class}" src="{}" alt="{}">"#,
            escape(image),
            escape(text(product, "name"))
        ),
    }
}

/// A product as the catalog shows it.
pub fn card(ctx: &Ctx, product: &Value, variants: &[Value]) -> String {
    let (price, differ) = starting_price(ctx, product, variants);
    let badge = if !in_stock(product, variants) {
        r#"<span class="shop-badge shop-badge-out">Sold out</span>"#
    } else if price.on_sale() {
        r#"<span class="shop-badge shop-badge-sale">Sale</span>"#
    } else {
        ""
    };

    format!(
        r#"<article class="shop-card"><a class="shop-card-link" href="{url}">{image}{badge}<h3 class="shop-card-name">{name}</h3></a><p class="shop-card-price">{price}</p></article>"#,
        url = escape(&catalog::product_url(ctx, product)),
        image = image_html(product, "shop-card-image"),
        name = escape(text(product, "name")),
        price = price_html(ctx, &price, differ),
    )
}

/// Product cards side by side: as many as fit, or a fixed number of `columns` (2 to 4).
pub fn grid(ctx: &Ctx, products: &[Value], columns: u64) -> Res<String> {
    let variants = table("variants")
        .within("product_id", host::ids(products, "id"))
        .eq("active", true)
        .get()?;

    let cards: String = products
        .iter()
        .map(|product| {
            let own: Vec<Value> = variants
                .iter()
                .filter(|variant| int(variant, "product_id") == int(product, "id"))
                .cloned()
                .collect();
            card(ctx, product, &own)
        })
        .collect();
    let fixed = match columns {
        2..=4 => format!(" shop-grid-{columns}"),
        _ => String::new(),
    };

    Ok(format!(r#"<div class="shop-grid{fixed}">{cards}</div>"#))
}

/// The form that puts a product in the cart: its options, a quantity, and the button.
pub fn buy_form(ctx: &Ctx, product: &Value, variants: &[Value], label: &str) -> String {
    if !in_stock(product, variants) {
        return r#"<p class="shop-stock shop-stock-out">Sold out</p>"#.to_owned();
    }

    let mut fields = format!(
        r#"<input type="hidden" name="product_id" value="{}">"#,
        int(product, "id")
    );

    if catalog::is_variable(product) {
        let options: String = variants
            .iter()
            .map(|variant| {
                let price = catalog::price(ctx, product, Some(variant));
                let gone = flag(product, "manage_stock") && int(variant, "stock") <= 0;
                format!(
                    r#"<option value="{}"{}>{} – {}{}</option>"#,
                    int(variant, "id"),
                    if gone { " disabled" } else { "" },
                    escape(text(variant, "name")),
                    ctx.money(price.current),
                    if gone { " (sold out)" } else { "" },
                )
            })
            .collect();
        let legend = match host::list(product, "options").join(" / ") {
            names if names.is_empty() => "Option".to_owned(),
            names => names,
        };

        fields.push_str(&format!(
            r#"<label class="shop-field"><span class="shop-label">{}</span><select class="shop-input" name="variant_id" required><option value="">Choose…</option>{options}</select></label>"#,
            escape(&legend),
        ));
    }

    let max = match catalog::available(product, None).filter(|_| !catalog::is_variable(product)) {
        Some(available) => format!(r#" max="{}""#, available.clamp(1, 999)),
        None => r#" max="999""#.to_owned(),
    };

    format!(
        r#"<form class="shop-buy" method="post" action="{site}/cart/items">{fields}<label class="shop-field shop-field-qty"><span class="shop-label">Quantity</span><input class="shop-input" type="number" name="quantity" value="1" min="1"{max} inputmode="numeric"></label><button class="shop-button shop-button-primary" type="submit">{label}</button></form>"#,
        site = ctx.site,
        label = escape(label),
    )
}

fn stock_note(ctx: &Ctx, product: &Value, variants: &[Value]) -> String {
    if !flag(product, "manage_stock") || catalog::is_variable(product) || !in_stock(product, variants) {
        return String::new();
    }

    let threshold = match int(product, "low_stock_threshold") {
        0 => ctx.settings.number("low_stock_threshold", 5),
        own => own,
    };

    match int(product, "stock") {
        left if left <= threshold => format!(r#"<p class="shop-stock shop-stock-low">Only {left} left</p>"#),
        _ => r#"<p class="shop-stock shop-stock-in">In stock</p>"#.to_owned(),
    }
}

// The pieces of a product. The standard product page shows them all, and each has a block of its
// own, so a template can arrange them differently.

pub fn gallery(product: &Value) -> String {
    let thumbnails: String = host::list(product, "gallery")
        .iter()
        .take(12)
        .map(|image| format!(r#"<img class="shop-gallery-thumb" src="{}" alt="">"#, escape(image)))
        .collect();

    format!(
        r#"<div class="shop-gallery">{}{}</div>"#,
        image_html(product, "shop-gallery-main"),
        if thumbnails.is_empty() {
            String::new()
        } else {
            format!(r#"<div class="shop-gallery-thumbs">{thumbnails}</div>"#)
        },
    )
}

/// The product's name as a heading that links to its page.
pub fn name(ctx: &Ctx, product: &Value) -> String {
    format!(
        r#"<h2 class="shop-product-name"><a href="{}">{}</a></h2>"#,
        escape(&catalog::product_url(ctx, product)),
        escape(text(product, "name"))
    )
}

pub fn price_line(ctx: &Ctx, product: &Value, variants: &[Value]) -> String {
    let (price, differ) = starting_price(ctx, product, variants);

    format!(
        r#"<p class="shop-product-price">{}</p>"#,
        price_html(ctx, &price, differ)
    )
}

fn kind_note(product: &Value) -> &'static str {
    if catalog::is_digital(product) {
        r#"<p class="shop-product-kind">Digital product, delivered by email after payment.</p>"#
    } else {
        ""
    }
}

/// What is left, the form to buy, and for a download how it is delivered.
pub fn buy_box(ctx: &Ctx, product: &Value, variants: &[Value], label: &str) -> String {
    format!(
        "{}{}{}",
        stock_note(ctx, product, variants),
        buy_form(ctx, product, variants, label),
        kind_note(product),
    )
}

pub fn summary(product: &Value) -> String {
    match text(product, "summary") {
        "" => String::new(),
        summary => format!(r#"<p class="shop-product-summary">{}</p>"#, escape(summary)),
    }
}

/// The SKU, and the categories and tags the product is filed under.
pub fn meta(ctx: &Ctx, product: &Value) -> Res<String> {
    let id = int(product, "id");
    let sku = match text(product, "sku") {
        "" => String::new(),
        sku => format!(r#"<p class="shop-product-sku">SKU: {}</p>"#, escape(sku)),
    };

    let links = |rows: Vec<Value>, path: &str| -> String {
        rows.iter()
            .map(|row| {
                chip(
                    &format!("{}/{path}/{}", ctx.site, text(row, "slug")),
                    text(row, "name"),
                    false,
                )
            })
            .collect()
    };
    let taxonomy = format!(
        "{}{}",
        links(catalog::categories_of(id)?, "category"),
        links(catalog::tags_of(id)?, "tag")
    );
    let taxonomy = if taxonomy.is_empty() {
        taxonomy
    } else {
        format!(r#"<p class="shop-chips">{taxonomy}</p>"#)
    };

    Ok(format!("{sku}{taxonomy}"))
}

pub fn description(product: &Value) -> String {
    match text(product, "description") {
        "" => String::new(),
        description => format!(
            r#"<div class="shop-product-description">{}</div>"#,
            paragraphs(description)
        ),
    }
}

/// A link to the article written about the product, when it has one that is published.
pub fn article(product: &Value) -> String {
    let Some(post_id) = product["post_id"].as_i64().filter(|id| *id > 0) else {
        return String::new();
    };

    host::posts()
        .iter()
        .find(|post| post["id"].as_i64() == Some(post_id))
        .map(|post| {
            format!(
                r#"<p class="shop-product-article"><a href="{}">Read more: {}</a></p>"#,
                escape(post["path"].as_str().unwrap_or_default()),
                escape(post["title"].as_str().unwrap_or_default()),
            )
        })
        .unwrap_or_default()
}

/// A whole product: pictures, price, what it is, and the form to buy it. The product page and
/// the Product block both show this.
pub fn product(ctx: &Ctx, product: &Value, with_title: bool) -> Res<String> {
    let variants = catalog::active_variants(int(product, "id"))?;
    let title = if with_title { name(ctx, product) } else { String::new() };

    Ok(format!(
        r#"<div class="shop-product">{gallery}<div class="shop-product-info">{title}{price}{stock}{summary}{buy}{kind}{meta}</div>{description}</div>"#,
        gallery = gallery(product),
        price = price_line(ctx, product, &variants),
        stock = stock_note(ctx, product, &variants),
        summary = summary(product),
        buy = buy_form(ctx, product, &variants, "Add to cart"),
        kind = kind_note(product),
        meta = meta(ctx, product)?,
        description = description(product),
    ))
}

pub fn chip(href: &str, label: &str, current: bool) -> String {
    format!(
        r#"<a class="shop-chip{}" href="{}">{}</a>"#,
        if current { " shop-chip-current" } else { "" },
        escape(href),
        escape(label),
    )
}

/// The shop's own bar: its front page, some categories, the visitor's orders and their cart.
pub struct Bar<'a> {
    pub categories: &'a [Value],
    pub account: bool,
    pub cart: bool,
    /// How many things are in the cart, when the shop knows whose cart it is.
    pub count: Option<i64>,
}

pub fn bar(ctx: &Ctx, bar: &Bar) -> String {
    let site = &ctx.site;
    let categories: String = bar
        .categories
        .iter()
        .map(|category| {
            format!(
                r#"<a class="shop-nav-link" href="{site}/category/{}">{}</a>"#,
                escape(text(category, "slug")),
                escape(text(category, "name")),
            )
        })
        .collect();
    let account = if bar.account {
        format!(r#"<a class="shop-nav-link" href="{site}/account">My orders</a>"#)
    } else {
        String::new()
    };
    let cart = match (bar.cart, bar.count) {
        (false, _) => String::new(),
        (true, Some(count)) => format!(
            r#"<a class="shop-nav-link shop-nav-cart" href="{site}/cart">Cart <span class="shop-nav-count">{count}</span></a>"#
        ),
        (true, None) => format!(r#"<a class="shop-nav-link shop-nav-cart" href="{site}/cart">Cart</a>"#),
    };

    format!(
        r#"<nav class="shop-nav" aria-label="Shop"><a class="shop-nav-link" href="{site}">Shop</a>{categories}{account}{cart}</nav>"#
    )
}

pub fn notice(tone: &str, message: &str) -> String {
    if message.is_empty() {
        return String::new();
    }

    format!(
        r#"<p class="shop-notice shop-notice-{tone}" role="status">{}</p>"#,
        escape(message)
    )
}

pub fn empty(message: &str, ctx: &Ctx) -> String {
    format!(
        r#"<div class="shop-empty"><p>{}</p><p><a class="shop-button" href="{}">Browse the shop</a></p></div>"#,
        escape(message),
        ctx.site
    )
}
