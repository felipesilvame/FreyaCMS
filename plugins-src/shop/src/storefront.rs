//! The shop's public pages: the catalog, a product, the cart, and the feeds other sites read.

use serde_json::{Map, Value, json};

use crate::appearance::Appearance;
use crate::blocks::{self, Scene};
use crate::cart::{self, Cart};
use crate::catalog;
use crate::checkout;
use crate::host::{self, Res, int, table, text};
use crate::listing::{Listing, Taxonomy};
use crate::util::{Ctx, Req, decimal, escape, redirect, status, truncate};
use crate::views;

/// One visit to the shop: the request, and what the visitor's session remembers between pages.
pub struct Store<'a> {
    pub req: &'a Req<'a>,
    pub session: Map<String, Value>,
    /// A message left by the previous request, shown once.
    pub flash: Value,
}

/// What a page is about, which decides the template that frames it and what its blocks can show.
enum Showing<'a> {
    Catalog(&'a Listing),
    Product(&'a Value),
    Other,
}

impl Showing<'_> {
    fn template(&self, look: &Appearance) -> i64 {
        match self {
            Self::Catalog(_) => look.catalog_template,
            Self::Product(_) => look.product_template,
            Self::Other => look.pages_template,
        }
    }

    /// Whether a block of the template places a piece of this page, so the shop must not add
    /// its own copy. A product piece set to one particular product is not about this page.
    fn is_placed_by(&self, block: &Value) -> bool {
        let name = text(block, "block");

        match self {
            Self::Catalog(_) => blocks::CATALOG_PIECES.contains(&name),
            Self::Product(_) => blocks::PRODUCT_PIECES.contains(&name) && block["data"]["product"].is_null(),
            Self::Other => false,
        }
    }
}

pub fn handle(req: &Req) -> Res<Value> {
    let mut session = req.session();
    let flash = session.remove("flash").unwrap_or(Value::Null);
    let mut store = Store { req, session, flash };

    let mut output = match req.route() {
        "catalog" => store.listing(None)?,
        "category" => store.listing(Some(Taxonomy::Category))?,
        "tag" => store.listing(Some(Taxonomy::Tag))?,
        "product" => store.product()?,
        "cart" => store.cart()?,
        "cart.add" => store.add_to_cart()?,
        "cart.update" => store.update_cart()?,
        "cart.coupon" => store.apply_coupon()?,
        "cart.recover" => store.recover_cart()?,
        "account" => store.account()?,
        "feed.google" => store.google_feed()?,
        "feed.meta" => store.meta_feed()?,
        route => checkout::handle(&mut store, route)?,
    };

    output["session"] = Value::Object(store.session);

    Ok(output)
}

/// What the shop offers the site's menu builder: its own pages, then every category and tag.
pub fn menu_links(ctx: &Ctx) -> Res<Vec<Value>> {
    let site = &ctx.site;
    let terms = |taxonomy: Taxonomy| -> Res<Vec<Value>> {
        Ok(taxonomy
            .terms()?
            .iter()
            .map(|term| json!({ "label": text(term, "name"), "path": taxonomy.url(ctx, term) }))
            .collect())
    };

    Ok(vec![
        json!({ "label": "Shop", "links": [
            { "label": ctx.settings.text("catalog_title", "Shop"), "path": site },
            { "label": "Cart", "path": format!("{site}/cart") },
            { "label": "My orders", "path": format!("{site}/account") },
        ] }),
        json!({ "label": "Shop categories", "links": terms(Taxonomy::Category)? }),
        json!({ "label": "Shop tags", "links": terms(Taxonomy::Tag)? }),
    ])
}

impl Store<'_> {
    pub fn site(&self) -> &str {
        &self.req.ctx.site
    }

    pub fn notify(&mut self, message: &str) {
        self.session.insert("flash".into(), json!({ "notice": message }));
    }

    pub fn warn(&mut self, message: &str) {
        self.session.insert("flash".into(), json!({ "error": message }));
    }

    /// A page of the shop inside the site's theme, under the shop's own small menu.
    pub fn page(&self, title: &str, body: &str) -> Res<Value> {
        self.frame(title, Showing::Other, "", || Ok(body.to_owned()))
    }

    /// Put a page together the way the Appearance screen says. With a page template, the shop
    /// draws its own blocks in it for this very request, and FreyaCMS puts the page's markup
    /// where the template's Content block is. `always` is shown either way. `standard` is the
    /// page as the shop lays it out, left out when the template places those pieces itself.
    fn frame(&self, title: &str, showing: Showing, always: &str, standard: impl FnOnce() -> Res<String>) -> Res<Value> {
        let ctx = &self.req.ctx;
        let look = Appearance::load()?;
        let scene = Scene {
            ctx,
            live: true,
            product: match showing {
                Showing::Product(product) => Some(product),
                _ => None,
            },
            listing: match showing {
                Showing::Catalog(listing) => Some(listing),
                _ => None,
            },
            cart_count: Some(cart::open(self.req, false)?.map(|cart| cart.count()).unwrap_or(0)),
            signed_in: self.req.user_id().is_some(),
        };

        let template = Some(showing.template(&look)).filter(|id| *id > 0);
        let own_blocks = template.and_then(host::template_blocks);
        let mut page = json!({ "title": title });

        let (with_bar, placed) = match &own_blocks {
            Some(own) => {
                let mut drawn = Map::new();
                for block in own {
                    drawn.insert(
                        text(block, "id").to_owned(),
                        json!(blocks::render(&scene, text(block, "block"), &block["data"])?),
                    );
                }
                page["template"] = json!(template);
                page["blocks"] = Value::Object(drawn);

                (
                    look.shop_bar && !own.iter().any(|block| text(block, "block") == "shop_menu"),
                    own.iter().any(|block| showing.is_placed_by(block)),
                )
            }
            None => {
                page["width"] = json!("wide");
                page["show_header"] = json!(look.show_header);
                page["show_navigation"] = json!(look.show_navigation);
                page["show_footer"] = json!(look.show_footer);

                (look.shop_bar, false)
            }
        };

        let bar = if with_bar {
            views::bar(
                ctx,
                &views::Bar {
                    categories: &[],
                    account: scene.signed_in,
                    cart: true,
                    count: scene.cart_count,
                },
            )
        } else {
            String::new()
        };
        let body = format!(
            "{bar}{}{}{always}{}",
            views::notice("error", self.flash["error"].as_str().unwrap_or_default()),
            views::notice("success", self.flash["notice"].as_str().unwrap_or_default()),
            if placed { String::new() } else { standard()? },
        );
        page["html"] = json!(if body.is_empty() {
            body
        } else {
            format!(r#"<div class="shop-shell">{body}</div>"#)
        });

        let mut menus = Map::new();
        if look.navigation_menu > 0 {
            menus.insert("primary".into(), json!(look.navigation_menu));
            menus.insert("mobile".into(), json!(look.navigation_menu));
        }
        if look.footer_menu > 0 {
            menus.insert("footer".into(), json!(look.footer_menu));
        }
        page["menus"] = Value::Object(menus);

        Ok(json!({ "page": page }))
    }

    /// Count the visitor once a day, so the dashboard can say how many of them bought something.
    fn count_visit(&self) -> Res<()> {
        if !self.req.visitor().is_empty() && self.req.user_id().is_none_or(|_| !self.req.can("view_reports")) {
            host::insert_ignore(
                "visits",
                json!({ "day": self.req.ctx.today(), "visitor": self.req.visitor() }),
            )?;
        }

        Ok(())
    }

    fn listing(&mut self, taxonomy: Option<Taxonomy>) -> Res<Value> {
        let ctx = &self.req.ctx;

        let term = match taxonomy {
            Some(taxonomy) => match table(taxonomy.table()).eq("slug", self.req.param("slug")).first()? {
                Some(term) => Some((taxonomy, term)),
                None => return Ok(status(404)),
            },
            None => None,
        };
        let listing = Listing::load(ctx, term, self.req.query("q"), self.req.query("sort"), self.req.page())?;

        self.count_visit()?;

        let mut output = self.frame(&listing.title(ctx), Showing::Catalog(&listing), "", || {
            listing.standard(ctx)
        })?;
        output["page"]["canonical"] = json!(listing.here);
        output["page"]["noindex"] = json!(!listing.search.is_empty());
        if !listing.description().is_empty() {
            output["page"]["description"] = json!(truncate(listing.description(), 300));
        }

        Ok(output)
    }

    fn product(&mut self) -> Res<Value> {
        let ctx = &self.req.ctx;
        let found = table("products").eq("slug", self.req.param("slug")).first()?;

        // Staff can look at a draft before it goes on sale.
        let Some(product) =
            found.filter(|product| text(product, "status") == "active" || self.req.can("manage_catalog"))
        else {
            return Ok(status(404));
        };

        self.count_visit()?;

        let draft = if text(&product, "status") == "active" {
            String::new()
        } else {
            views::notice("error", "This product is not on sale yet. Only you can see this page.")
        };
        let mut output = self.frame(text(&product, "name"), Showing::Product(&product), &draft, || {
            Ok(format!(
                "{}{}",
                views::product(ctx, &product, false)?,
                views::article(&product)
            ))
        })?;

        let price = catalog::price(ctx, &product, None);
        let url = catalog::product_url(ctx, &product);
        let description = match text(&product, "summary") {
            "" => truncate(text(&product, "description"), 300),
            summary => truncate(summary, 300),
        };
        let sold_out = catalog::available(&product, None).is_some_and(|left| left <= 0);

        let page = &mut output["page"];
        page["canonical"] = json!(url);
        page["description"] = json!(description);
        page["noindex"] = json!(text(&product, "status") != "active");
        if let Some(image) = catalog::image_url(ctx, &product) {
            page["image"] = json!(image);
        }
        let mut schema = json!({
            "@type": "Product",
            "name": text(&product, "name"),
            "description": description,
            "sku": text(&product, "sku"),
            "gtin": text(&product, "barcode"),
            "image": catalog::image_url(ctx, &product),
            "offers": {
                "@type": "Offer",
                "price": decimal(price.current),
                "priceCurrency": ctx.settings.currency(),
                "availability": if sold_out { "https://schema.org/OutOfStock" } else { "https://schema.org/InStock" },
                "url": ctx.absolute(&url),
            },
        });
        // The site refuses structured data with blank properties...
        if let Some(properties) = schema.as_object_mut() {
            properties.retain(|_, value| !value.is_null() && value.as_str() != Some(""));
        }
        page["schema"] = schema;

        Ok(output)
    }

    fn cart(&mut self) -> Res<Value> {
        let ctx = &self.req.ctx;
        let site = self.site();

        let Some(cart) = cart::open(self.req, false)?.filter(|cart| !cart.lines.is_empty()) else {
            return self.page("Your cart", &views::empty("Your cart is empty.", ctx));
        };

        let rows: String = cart
            .lines
            .iter()
            .map(|line| {
                let short = if line.short() {
                    format!(
                        r#"<small class="shop-line-warning">Only {} left</small>"#,
                        line.available.unwrap_or(0).max(0)
                    )
                } else {
                    String::new()
                };
                format!(
                    r#"<tr class="shop-line"><td class="shop-line-product">{image}<span><a href="{url}">{name}</a>{short}</span></td><td class="shop-line-price">{unit}</td><td class="shop-line-qty"><input class="shop-input shop-input-qty" type="number" name="qty_{id}" value="{quantity}" min="0" max="999" inputmode="numeric" aria-label="Quantity"></td><td class="shop-line-total">{total}</td><td class="shop-line-remove"><button class="shop-link" type="submit" name="remove" value="{id}" aria-label="Remove {name}">Remove</button></td></tr>"#,
                    image = views::image_html(&line.product, "shop-line-image"),
                    url = escape(&catalog::product_url(ctx, &line.product)),
                    name = escape(&line.name()),
                    unit = ctx.money(line.unit),
                    id = line.item_id,
                    quantity = line.quantity,
                    total = ctx.money(line.total),
                )
            })
            .collect();

        let coupon = cart::coupon(ctx, &cart, text(&cart.row, "email"))?;
        let totals = cart::totals(
            ctx,
            &cart,
            coupon.as_ref().and_then(|coupon| coupon.as_ref().ok()),
            &cart::tax_destination(
                ctx,
                &cart::Destination {
                    country: String::new(),
                    region: String::new(),
                },
            ),
            None,
        )?;

        let coupon_form = match &coupon {
            Some(Ok(coupon)) => format!(
                r#"<form class="shop-coupon" method="post" action="{site}/cart/coupon"><p>Coupon <strong>{}</strong> applied.</p><button class="shop-link" type="submit" name="remove" value="1">Remove</button></form>"#,
                escape(text(coupon, "code")),
            ),
            other => format!(
                r#"{}<form class="shop-coupon" method="post" action="{site}/cart/coupon"><input class="shop-input" type="text" name="code" placeholder="Coupon code" aria-label="Coupon code" maxlength="60"><button class="shop-button" type="submit">Apply</button></form>"#,
                match other {
                    Some(Err(reason)) => views::notice("error", reason),
                    _ => String::new(),
                },
            ),
        };

        let body = format!(
            r#"<div class="shop-cart"><form class="shop-cart-lines" method="post" action="{site}/cart/update"><table class="shop-table"><thead><tr><th>Product</th><th>Price</th><th>Quantity</th><th>Total</th><th></th></tr></thead><tbody>{rows}</tbody></table><p class="shop-cart-actions"><button class="shop-button" type="submit">Update cart</button></p></form><aside class="shop-summary">{coupon_form}{summary}<p class="shop-summary-note">Shipping and taxes are worked out at checkout.</p><p><a class="shop-button shop-button-primary shop-button-wide" href="{site}/checkout">Checkout</a></p></aside></div>"#,
            summary = checkout::summary_rows(ctx, &totals, false),
        );

        let mut output = self.page("Your cart", &body)?;
        output["page"]["noindex"] = json!(true);

        Ok(output)
    }

    fn add_to_cart(&mut self) -> Res<Value> {
        let added = cart::add(
            self.req,
            self.req.field_int("product_id"),
            self.req.field_int("variant_id"),
            self.req.field_int("quantity").max(1),
        )?;

        match added {
            Ok(()) => self.notify("Added to your cart."),
            Err(reason) => self.warn(&reason),
        }

        Ok(redirect(&format!("{}/cart", self.site())))
    }

    fn update_cart(&mut self) -> Res<Value> {
        if let Some(cart) = cart::open(self.req, false)? {
            let removed = self.req.field_int("remove");

            for line in &cart.lines {
                let field = format!("qty_{}", line.item_id);
                if line.item_id == removed {
                    cart::set_quantity(&cart, line.item_id, 0)?;
                } else if self.req.has(&field) {
                    cart::set_quantity(&cart, line.item_id, self.req.field_int(&field))?;
                }
            }

            cart::touch(self.req, cart.id())?;
            self.notify("Your cart was updated.");
        }

        Ok(redirect(&format!("{}/cart", self.site())))
    }

    fn apply_coupon(&mut self) -> Res<Value> {
        let back = redirect(&format!("{}/cart", self.site()));
        let Some(cart) = cart::open(self.req, false)? else {
            return Ok(back);
        };

        let code = if self.req.has("remove") {
            String::new()
        } else {
            truncate(&self.req.field("code").to_uppercase(), 60)
        };
        table("carts")
            .eq("id", cart.id())
            .update(json!({ "coupon_code": code }))?;

        if !code.is_empty() {
            let cart = Cart {
                row: host::find("carts", cart.id())?.unwrap_or(Value::Null),
                lines: cart.lines,
            };

            match cart::coupon(&self.req.ctx, &cart, text(&cart.row, "email"))? {
                Some(Err(reason)) => {
                    table("carts")
                        .eq("id", cart.id())
                        .update(json!({ "coupon_code": "" }))?;
                    self.warn(&reason);
                }
                _ => self.notify("Coupon applied."),
            }
        }

        Ok(back)
    }

    /// The link in a "you left something in your cart" email: hand that cart to whoever opens it.
    fn recover_cart(&mut self) -> Res<Value> {
        let visitor = self.req.visitor();
        let found = table("carts")
            .eq("recovery_token", self.req.param("token"))
            .within("status", vec![json!("open"), json!("abandoned")])
            .first()?;

        let Some(found) = found.filter(|_| !visitor.is_empty()) else {
            self.warn("That cart is no longer available.");
            return Ok(redirect(self.site()));
        };

        if text(&found, "token") != visitor {
            // Whatever this browser had in its own cart makes way for the one being recovered...
            table("carts").eq("token", visitor).update(json!({
                "token": format!("{visitor}:{}", self.req.ctx.now),
                "status": "abandoned",
            }))?;
        }
        table("carts").eq("id", int(&found, "id")).update(json!({
            "token": visitor,
            "status": "open",
            "recovered": true,
            "touched_at": self.req.ctx.now,
        }))?;

        self.notify("Welcome back! Your cart is as you left it.");

        Ok(redirect(&format!("{}/cart", self.site())))
    }

    fn account(&mut self) -> Res<Value> {
        let ctx = &self.req.ctx;
        let Some(user_id) = self.req.user_id() else {
            return Ok(redirect("/login"));
        };

        let orders = table("orders")
            .any(vec![
                json!(["user_id", "=", user_id]),
                json!(["email", "=", self.req.user_email()]),
            ])
            .order("id", "desc")
            .limit(100)
            .get()?;

        if orders.is_empty() {
            return self.page("My orders", &views::empty("You haven't ordered anything yet.", ctx));
        }

        let rows: String = orders
            .iter()
            .map(|order| {
                format!(
                    r#"<tr><td><a href="{}">#{}</a></td><td>{}</td><td><span class="shop-status shop-status-{status}">{}</span></td><td class="shop-line-total">{}</td></tr>"#,
                    escape(&crate::orders::url(ctx, order)),
                    escape(text(order, "number")),
                    ctx.date(int(order, "created_at")),
                    crate::orders::label(text(order, "status")),
                    ctx.money(int(order, "total")),
                    status = text(order, "status"),
                )
            })
            .collect();

        let body = format!(
            r#"<table class="shop-table"><thead><tr><th>Order</th><th>Date</th><th>Status</th><th>Total</th></tr></thead><tbody>{rows}</tbody></table>"#
        );
        let mut output = self.page("My orders", &body)?;
        output["page"]["noindex"] = json!(true);

        Ok(output)
    }

    /// What the product feeds list: every active product, and each option of the ones that have them.
    fn feed_items(&self) -> Res<Vec<FeedItem>> {
        let ctx = &self.req.ctx;
        let products = table("products")
            .eq("status", "active")
            .order("id", "asc")
            .limit(1000)
            .get()?;
        let variants = table("variants")
            .within("product_id", host::ids(&products, "id"))
            .eq("active", true)
            .get()?;

        let mut items = Vec::new();
        for product in &products {
            let own: Vec<&Value> = variants
                .iter()
                .filter(|variant| int(variant, "product_id") == int(product, "id"))
                .collect();
            let base = |variant: Option<&Value>| {
                let price = catalog::price(ctx, product, variant);
                let stock = catalog::available(product, variant);
                let description = match text(product, "summary") {
                    "" => text(product, "description"),
                    summary => summary,
                };

                FeedItem {
                    id: match variant {
                        Some(variant) => format!("{}-{}", int(product, "id"), int(variant, "id")),
                        None => int(product, "id").to_string(),
                    },
                    group: variant.map(|_| int(product, "id").to_string()),
                    title: match variant {
                        Some(variant) => format!("{} – {}", text(product, "name"), text(variant, "name")),
                        None => text(product, "name").to_owned(),
                    },
                    description: truncate(description, 4000),
                    link: ctx.absolute(&catalog::product_url(ctx, product)),
                    image: catalog::image_url(ctx, product).unwrap_or_default(),
                    price: format!("{} {}", decimal(price.regular), ctx.settings.currency()),
                    sale_price: price
                        .on_sale()
                        .then(|| format!("{} {}", decimal(price.current), ctx.settings.currency())),
                    in_stock: stock.is_none_or(|left| left > 0),
                    sku: match variant.map(|variant| text(variant, "sku")) {
                        Some(sku) if !sku.is_empty() => sku.to_owned(),
                        _ => text(product, "sku").to_owned(),
                    },
                    barcode: match variant.map(|variant| text(variant, "barcode")) {
                        Some(barcode) if !barcode.is_empty() => barcode.to_owned(),
                        _ => text(product, "barcode").to_owned(),
                    },
                    brand: ctx.settings.text("store_name", ""),
                    weight: int(product, "weight"),
                    digital: catalog::is_digital(product),
                }
            };

            if own.is_empty() || !catalog::is_variable(product) {
                items.push(base(None));
            } else {
                items.extend(own.into_iter().map(|variant| base(Some(variant))));
            }
        }

        Ok(items)
    }

    /// The catalog as Google Merchant Center reads it.
    fn google_feed(&mut self) -> Res<Value> {
        let ctx = &self.req.ctx;
        let mut xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><rss version="2.0" xmlns:g="http://base.google.com/ns/1.0"><channel><title>{}</title><link>{}</link><description>Products</description>"#,
            escape(&ctx.settings.text("store_name", "Shop")),
            escape(&ctx.absolute(&ctx.site)),
        );

        for item in self.feed_items()? {
            let mut entry = format!(
                "<item><g:id>{}</g:id><g:title>{}</g:title><g:description>{}</g:description><g:link>{}</g:link><g:availability>{}</g:availability><g:condition>new</g:condition><g:price>{}</g:price>",
                escape(&item.id),
                escape(&item.title),
                escape(&item.description),
                escape(&item.link),
                if item.in_stock { "in_stock" } else { "out_of_stock" },
                escape(&item.price),
            );

            let mut optional = |tag: &str, value: &str| {
                if !value.is_empty() {
                    entry.push_str(&format!("<g:{tag}>{}</g:{tag}>", escape(value)));
                }
            };
            optional("image_link", &item.image);
            optional("sale_price", item.sale_price.as_deref().unwrap_or_default());
            optional("item_group_id", item.group.as_deref().unwrap_or_default());
            optional("brand", &item.brand);
            optional("gtin", &item.barcode);
            optional("mpn", &item.sku);
            if item.barcode.is_empty() && item.sku.is_empty() {
                optional("identifier_exists", "no");
            }
            if item.weight > 0 && !item.digital {
                optional("shipping_weight", &format!("{} g", item.weight));
            }

            entry.push_str("</item>");
            xml.push_str(&entry);
        }

        xml.push_str("</channel></rss>");

        Ok(json!({ "body": xml, "content_type": "application/xml" }))
    }

    /// The catalog as Meta's Commerce Manager (Facebook and Instagram shops) reads it.
    fn meta_feed(&mut self) -> Res<Value> {
        let quoted = |value: &str| format!("\"{}\"", value.replace('"', "\"\"").replace(['\n', '\r'], " "));
        let mut csv = String::from(
            "id,title,description,availability,condition,price,sale_price,link,image_link,brand,item_group_id\n",
        );

        for item in self.feed_items()? {
            let columns = [
                quoted(&item.id),
                quoted(&item.title),
                quoted(&item.description),
                quoted(if item.in_stock { "in stock" } else { "out of stock" }),
                quoted("new"),
                quoted(&item.price),
                quoted(item.sale_price.as_deref().unwrap_or_default()),
                quoted(&item.link),
                quoted(&item.image),
                quoted(&item.brand),
                quoted(item.group.as_deref().unwrap_or_default()),
            ];
            csv.push_str(&columns.join(","));
            csv.push('\n');
        }

        Ok(json!({ "body": csv, "content_type": "text/csv" }))
    }
}

struct FeedItem {
    id: String,
    group: Option<String>,
    title: String,
    description: String,
    link: String,
    image: String,
    price: String,
    sale_price: Option<String>,
    in_stock: bool,
    sku: String,
    barcode: String,
    brand: String,
    weight: i64,
    digital: bool,
}
