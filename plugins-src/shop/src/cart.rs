//! The cart a visitor carries between visits, and what it adds up to: discounts, shipping and tax.

use serde_json::{Value, json};

use crate::catalog;
use crate::host::{self, Res, flag, int, table, text};
use crate::util::{Ctx, Req};

pub struct Line {
    pub item_id: i64,
    pub product: Value,
    pub variant: Option<Value>,
    pub quantity: i64,
    pub unit: i64,
    pub total: i64,
    pub available: Option<i64>,
}

impl Line {
    pub fn product_id(&self) -> i64 {
        int(&self.product, "id")
    }

    pub fn variant_id(&self) -> i64 {
        self.variant.as_ref().map(|variant| int(variant, "id")).unwrap_or(0)
    }

    pub fn name(&self) -> String {
        match &self.variant {
            Some(variant) => format!("{} – {}", text(&self.product, "name"), text(variant, "name")),
            None => text(&self.product, "name").to_owned(),
        }
    }

    pub fn sku(&self) -> &str {
        match self.variant.as_ref().map(|variant| text(variant, "sku")) {
            Some(sku) if !sku.is_empty() => sku,
            _ => text(&self.product, "sku"),
        }
    }

    pub fn is_digital(&self) -> bool {
        catalog::is_digital(&self.product)
    }

    /// Grams for the whole line.
    pub fn weight(&self) -> i64 {
        let own = self.variant.as_ref().and_then(|variant| variant["weight"].as_i64());

        own.unwrap_or_else(|| int(&self.product, "weight")) * self.quantity
    }

    pub fn tax_class(&self) -> &str {
        match text(&self.product, "tax_class") {
            "" => "standard",
            class => class,
        }
    }

    pub fn short(&self) -> bool {
        self.available.is_some_and(|available| available < self.quantity)
    }
}

pub struct Cart {
    pub row: Value,
    pub lines: Vec<Line>,
}

impl Cart {
    pub fn id(&self) -> i64 {
        int(&self.row, "id")
    }

    pub fn subtotal(&self) -> i64 {
        self.lines.iter().map(|line| line.total).sum()
    }

    pub fn count(&self) -> i64 {
        self.lines.iter().map(|line| line.quantity).sum()
    }

    pub fn weight(&self) -> i64 {
        self.lines
            .iter()
            .filter(|line| !line.is_digital())
            .map(Line::weight)
            .sum()
    }

    pub fn needs_shipping(&self) -> bool {
        self.lines.iter().any(|line| !line.is_digital())
    }

    pub fn coupon_code(&self) -> &str {
        text(&self.row, "coupon_code")
    }
}

/// The visitor's open cart. A signed-in customer on a new device picks up the cart they left.
pub fn open(req: &Req, create: bool) -> Res<Option<Cart>> {
    let visitor = req.visitor();
    if visitor.is_empty() {
        return Ok(None);
    }

    let mut row = table("carts")
        .eq("token", visitor)
        .within("status", vec![json!("open"), json!("abandoned")])
        .first()?;

    // Coming back to a cart the shop had given up on counts as recovering it.
    if let Some(found) = row.as_mut().filter(|found| text(found, "status") == "abandoned") {
        table("carts")
            .eq("id", int(found, "id"))
            .update(json!({ "status": "open", "recovered": true }))?;
        found["status"] = json!("open");
    }

    if row.is_none()
        && let Some(user_id) = req.user_id()
    {
        row = table("carts")
            .eq("user_id", user_id)
            .eq("status", "open")
            .order("touched_at", "desc")
            .first()?;

        if let Some(found) = &row {
            table("carts")
                .eq("id", int(found, "id"))
                .update(json!({ "token": visitor }))?;
        }
    }

    if row.is_none() && create {
        // A cart that was ordered or abandoned keeps the visitor's token, so it makes way first...
        table("carts")
            .eq("token", visitor)
            .update(json!({ "token": format!("{visitor}:{}", req.ctx.now) }))?;

        let id = host::insert(
            "carts",
            json!({
                "token": visitor,
                "user_id": req.user_id(),
                "email": req.user_email(),
                "status": "open",
                "recovery_token": host::token()?,
                "touched_at": req.ctx.now,
            }),
        )?;
        row = host::find("carts", id)?;
    }

    match row {
        Some(row) => Ok(Some(load(&req.ctx, row)?)),
        None => Ok(None),
    }
}

pub fn load(ctx: &Ctx, row: Value) -> Res<Cart> {
    let items = table("cart_items")
        .eq("cart_id", int(&row, "id"))
        .order("id", "asc")
        .get()?;
    let products = table("products").within("id", host::ids(&items, "product_id")).get()?;
    let variants = table("variants").within("id", host::ids(&items, "variant_id")).get()?;

    let mut lines = Vec::new();
    for item in &items {
        let product = products
            .iter()
            .find(|product| int(product, "id") == int(item, "product_id"));
        let variant = variants
            .iter()
            .find(|variant| int(variant, "id") == int(item, "variant_id"));
        let gone = int(item, "variant_id") > 0 && variant.is_none_or(|variant| !flag(variant, "active"));

        let Some(product) = product.filter(|product| text(product, "status") == "active" && !gone) else {
            table("cart_items").eq("id", int(item, "id")).delete()?;
            continue;
        };

        let price = catalog::price(ctx, product, variant);
        let quantity = int(item, "quantity").max(1);

        lines.push(Line {
            item_id: int(item, "id"),
            product: product.clone(),
            variant: variant.cloned(),
            quantity,
            unit: price.current,
            total: price.current * quantity,
            available: catalog::available(product, variant),
        });
    }

    Ok(Cart { row, lines })
}

/// Add a product to the cart, or more of one that is already in it.
pub fn add(req: &Req, product_id: i64, variant_id: i64, quantity: i64) -> Res<Result<(), String>> {
    let Some(product) = host::find("products", product_id)?.filter(|product| text(product, "status") == "active")
    else {
        return Ok(Err("That product is no longer available.".into()));
    };

    let variant = match (catalog::is_variable(&product), variant_id) {
        (false, _) => None,
        (true, 0) => return Ok(Err("Choose an option first.".into())),
        (true, id) => {
            let variant = host::find("variants", id)?
                .filter(|variant| int(variant, "product_id") == product_id && flag(variant, "active"));
            if variant.is_none() {
                return Ok(Err("That option is no longer available.".into()));
            }
            variant
        }
    };
    let variant_id = variant.as_ref().map(|variant| int(variant, "id")).unwrap_or(0);

    let Some(cart) = open(req, true)? else {
        return Ok(Err("Your browser has to accept cookies to keep a cart.".into()));
    };

    let existing = cart
        .lines
        .iter()
        .find(|line| line.product_id() == product_id && line.variant_id() == variant_id);
    let wanted = existing.map(|line| line.quantity).unwrap_or(0) + quantity.clamp(1, 999);

    if let Some(available) = catalog::available(&product, variant.as_ref())
        && wanted > available
    {
        return Ok(Err(match available {
            0 => "That product is sold out.".to_owned(),
            1 => "Only 1 is left in stock.".to_owned(),
            left => format!("Only {left} are left in stock."),
        }));
    }

    match existing {
        Some(line) => {
            table("cart_items")
                .eq("id", line.item_id)
                .update(json!({ "quantity": wanted }))?;
        }
        None => {
            host::insert(
                "cart_items",
                json!({ "cart_id": cart.id(), "product_id": product_id, "variant_id": variant_id, "quantity": wanted }),
            )?;
        }
    }

    touch(req, cart.id())?;

    Ok(Ok(()))
}

/// Change a line's quantity. Zero removes it, and stock caps it.
pub fn set_quantity(cart: &Cart, item_id: i64, quantity: i64) -> Res<()> {
    let Some(line) = cart.lines.iter().find(|line| line.item_id == item_id) else {
        return Ok(());
    };

    let quantity = match line.available {
        Some(available) => quantity.min(available),
        None => quantity,
    }
    .clamp(0, 999);

    if quantity == 0 {
        table("cart_items").eq("id", item_id).delete()?;
    } else {
        table("cart_items")
            .eq("id", item_id)
            .update(json!({ "quantity": quantity }))?;
    }

    Ok(())
}

/// Note what the cart holds now, for the cart recovery emails and the abandoned carts screen.
pub fn touch(req: &Req, cart_id: i64) -> Res<()> {
    let Some(row) = host::find("carts", cart_id)? else {
        return Ok(());
    };
    let cart = load(&req.ctx, row)?;

    let mut changes = json!({
        "item_count": cart.count(),
        "subtotal": cart.subtotal(),
        "touched_at": req.ctx.now,
        "reminded_at": null,
    });
    if let Some(user_id) = req.user_id() {
        changes["user_id"] = json!(user_id);
        if text(&cart.row, "email").is_empty() {
            changes["email"] = json!(req.user_email());
        }
    }

    table("carts").eq("id", cart_id).update(changes)?;

    Ok(())
}

pub struct Destination {
    pub country: String,
    pub region: String,
}

pub struct Rate {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub amount: i64,
    pub pickup_location: Option<i64>,
}

pub struct Totals {
    pub subtotal: i64,
    pub discount: i64,
    pub shipping: i64,
    pub tax: i64,
    pub total: i64,
    pub tax_included: bool,
    /// Each line's share of the tax, in the order of the cart's lines.
    pub line_taxes: Vec<(i64, i64)>,
}

/// A coupon the cart may use right now, or why not.
pub fn coupon(ctx: &Ctx, cart: &Cart, email: &str) -> Res<Option<Result<Value, String>>> {
    let code = cart.coupon_code();
    if code.is_empty() {
        return Ok(None);
    }

    let Some(coupon) = table("coupons")
        .eq("code", code)
        .first()?
        .filter(|coupon| flag(coupon, "active"))
    else {
        return Ok(Some(Err("That coupon doesn't exist.".into())));
    };

    let refusal = if coupon["starts_at"].as_i64().is_some_and(|at| at > ctx.now) {
        Some("That coupon isn't valid yet.".to_owned())
    } else if coupon["expires_at"].as_i64().is_some_and(|at| at <= ctx.now) {
        Some("That coupon has expired.".to_owned())
    } else if coupon["usage_limit"]
        .as_i64()
        .is_some_and(|limit| int(&coupon, "used") >= limit)
    {
        Some("That coupon has been used up.".to_owned())
    } else if cart.subtotal() < int(&coupon, "min_subtotal") {
        Some(format!(
            "That coupon needs an order of at least {}.",
            ctx.money(int(&coupon, "min_subtotal"))
        ))
    } else if eligible(&coupon, cart).is_empty() {
        Some("That coupon doesn't apply to anything in your cart.".to_owned())
    } else {
        None
    };
    if let Some(refusal) = refusal {
        return Ok(Some(Err(refusal)));
    }

    if let Some(limit) = coupon["per_customer_limit"].as_i64()
        && !email.is_empty()
    {
        let used = table("orders")
            .eq("email", email)
            .eq("coupon_code", code)
            .wh("status", "!=", "canceled")
            .count()?;
        if used >= limit {
            return Ok(Some(Err("You have already used that coupon.".into())));
        }
    }

    Ok(Some(Ok(coupon)))
}

fn eligible<'a>(coupon: &Value, cart: &'a Cart) -> Vec<&'a Line> {
    let only = coupon["product_id"].as_i64().filter(|id| *id > 0);

    cart.lines
        .iter()
        .filter(|line| only.is_none_or(|id| id == line.product_id()))
        .collect()
}

/// How much each line gets off, in the order of the cart's lines.
fn discounts(coupon: Option<&Value>, cart: &Cart) -> Vec<i64> {
    let mut discounts = vec![0; cart.lines.len()];
    let Some(coupon) = coupon else {
        return discounts;
    };

    let lines = eligible(coupon, cart);
    let base: i64 = lines.iter().map(|line| line.total).sum();
    let amount = int(coupon, "amount");

    let total = match text(coupon, "kind") {
        "percent" => base * amount.clamp(0, 100) / 100,
        "fixed" => amount.min(base),
        _ => 0,
    };

    let mut handed_out = 0;
    for (index, line) in cart.lines.iter().enumerate() {
        if !lines.iter().any(|eligible| eligible.item_id == line.item_id) {
            continue;
        }

        discounts[index] = match text(coupon, "kind") {
            // Buy one, get one free: every second unit of a line costs nothing.
            "bogo" => line.quantity / 2 * line.unit,
            _ if base > 0 => total * line.total / base,
            _ => 0,
        };
        handed_out += discounts[index];
    }

    // Rounding leaves a few cents over, and the first eligible line takes them.
    if text(coupon, "kind") != "bogo"
        && let Some(index) = cart
            .lines
            .iter()
            .position(|line| lines.iter().any(|eligible| eligible.item_id == line.item_id))
    {
        discounts[index] += total - handed_out;
    }

    discounts
}

/// The tax rate, in hundredths of a percent, for a class of goods sent to a place. The most
/// specific rate wins: region, then country, then the catch-all `*`.
pub fn tax_rate(rates: &[Value], destination: &Destination, class: &str) -> (i64, bool) {
    rates
        .iter()
        .filter(|rate| text(rate, "tax_class") == class)
        .filter_map(|rate| {
            let country = text(rate, "country").to_uppercase();
            let region = text(rate, "region").to_uppercase();

            let score = match (country.as_str(), region.as_str()) {
                (country, region) if country == destination.country && !region.is_empty() => {
                    (region == destination.region).then_some(3)?
                }
                (country, "") if country == destination.country => 2,
                ("*", "") => 1,
                _ => return None,
            };

            Some((score, int(rate, "rate"), flag(rate, "applies_to_shipping")))
        })
        .max_by_key(|(score, _, _)| *score)
        .map(|(_, rate, shipping)| (rate, shipping))
        .unwrap_or((0, false))
}

pub fn totals(
    ctx: &Ctx,
    cart: &Cart,
    coupon: Option<&Value>,
    destination: &Destination,
    rate: Option<&Rate>,
) -> Res<Totals> {
    let subtotal = cart.subtotal();
    let discounts = discounts(coupon, cart);
    let discount: i64 = discounts.iter().sum();

    let free_shipping = coupon.is_some_and(|coupon| text(coupon, "kind") == "free_shipping");
    let shipping = match rate {
        Some(rate) if !free_shipping => rate.amount,
        _ => 0,
    };

    let included = ctx.settings.prices_include_tax();
    let mut tax = 0;
    let mut line_taxes = Vec::new();

    if ctx.settings.tax_enabled() && !destination.country.is_empty() {
        let rates = table("tax_rates").get()?;
        let share = |amount: i64, rate: i64| {
            if included {
                amount - amount * 10_000 / (10_000 + rate)
            } else {
                (amount * rate + 5_000) / 10_000
            }
        };

        for (line, discount) in cart.lines.iter().zip(&discounts) {
            let (rate, _) = tax_rate(&rates, destination, line.tax_class());
            let amount = share(line.total - discount, rate);
            line_taxes.push((amount, rate));
            tax += amount;
        }

        let (rate, on_shipping) = tax_rate(&rates, destination, "standard");
        if on_shipping {
            tax += share(shipping, rate);
        }
    } else {
        line_taxes = vec![(0, 0); cart.lines.len()];
    }

    let total = subtotal - discount + shipping + if included { 0 } else { tax };

    Ok(Totals {
        subtotal,
        discount,
        shipping,
        tax,
        total: total.max(0),
        tax_included: included,
        line_taxes,
    })
}

/// Where tax is charged: where the goods go, or where the shop is.
pub fn tax_destination(ctx: &Ctx, shipping_to: &Destination) -> Destination {
    if ctx.settings.text("tax_based_on", "shipping") == "store" || shipping_to.country.is_empty() {
        Destination {
            country: ctx.settings.country(),
            region: ctx.settings.region(),
        }
    } else {
        Destination {
            country: shipping_to.country.clone(),
            region: shipping_to.region.clone(),
        }
    }
}

/// The ways this cart can reach this address: the shop's own rates for the zone, collecting it at
/// a pickup location, and whatever couriers other plugins quote.
pub fn rates(ctx: &Ctx, cart: &Cart, destination: &Destination, goods: i64) -> Res<Vec<Rate>> {
    if !cart.needs_shipping() {
        return Ok(vec![Rate {
            id: "none".into(),
            label: "No shipping needed".into(),
            hint: "Delivered by email".into(),
            amount: 0,
            pickup_location: None,
        }]);
    }

    let weight = cart.weight();
    let mut offered = Vec::new();

    if !destination.country.is_empty() {
        let zones = table("shipping_zones")
            .order("position", "asc")
            .order("id", "asc")
            .get()?;
        let serves = |zone: &&Value| {
            let countries = host::list(zone, "countries");
            let regions = host::list(zone, "regions");

            countries
                .iter()
                .any(|country| country.eq_ignore_ascii_case(&destination.country))
                && (regions.is_empty()
                    || regions
                        .iter()
                        .any(|region| region.eq_ignore_ascii_case(&destination.region)))
        };
        let zone = zones
            .iter()
            .find(serves)
            .or_else(|| zones.iter().find(|zone| host::list(zone, "countries").is_empty()));

        if let Some(zone) = zone {
            for rate in table("shipping_rates")
                .eq("zone_id", int(zone, "id"))
                .eq("active", true)
                .order("id", "asc")
                .get()?
            {
                let too_heavy = rate["max_weight"].as_i64().is_some_and(|max| max > 0 && weight > max);
                let amount = match text(&rate, "kind") {
                    "free_over" if goods >= int(&rate, "min_subtotal") => Some(0),
                    "free_over" => None,
                    "weight" => Some(int(&rate, "amount") + int(&rate, "per_kg") * ((weight + 999) / 1000)),
                    _ => Some(int(&rate, "amount")),
                };

                if let Some(amount) = amount.filter(|_| !too_heavy) {
                    offered.push(Rate {
                        id: format!("rate:{}", int(&rate, "id")),
                        label: text(&rate, "name").to_owned(),
                        hint: String::new(),
                        amount,
                        pickup_location: None,
                    });
                }
            }
        }

        offered.extend(courier_rates(ctx, cart, destination, goods, weight));
    }

    if ctx.settings.on("pickup_enabled", true) {
        for location in table("locations").eq("active", true).eq("is_pickup", true).get()? {
            offered.push(Rate {
                id: format!("pickup:{}", int(&location, "id")),
                label: format!("Pick up at {}", text(&location, "name")),
                hint: text(&location, "address").to_owned(),
                amount: 0,
                pickup_location: Some(int(&location, "id")),
            });
        }
    }

    Ok(offered)
}

/// Live quotes from the plugins that answer `shop.shipping_rates`, such as a courier's API.
fn courier_rates(ctx: &Ctx, cart: &Cart, destination: &Destination, goods: i64, weight: i64) -> Vec<Rate> {
    let items: Vec<Value> = cart
        .lines
        .iter()
        .filter(|line| !line.is_digital())
        .map(|line| json!({ "sku": line.sku(), "name": line.name(), "quantity": line.quantity, "weight": line.weight() }))
        .collect();

    let answer = host::filter(
        "shipping_rates",
        json!({
            "rates": [],
            "destination": { "country": destination.country, "region": destination.region },
            "origin": { "country": ctx.settings.country(), "region": ctx.settings.region() },
            "weight": weight,
            "subtotal": goods,
            "currency": ctx.settings.currency(),
            "items": items,
        }),
    );

    answer["rates"]
        .as_array()
        .into_iter()
        .flatten()
        .take(20)
        .filter_map(|rate| {
            let id = rate["id"].as_str().filter(|id| !id.is_empty() && id.len() <= 80)?;
            let label = rate["label"].as_str().filter(|label| !label.is_empty())?;

            Some(Rate {
                id: format!("courier:{id}"),
                label: label.chars().take(100).collect(),
                hint: rate["hint"].as_str().unwrap_or_default().chars().take(150).collect(),
                amount: rate["amount"].as_i64().filter(|amount| *amount >= 0)?,
                pickup_location: None,
            })
        })
        .collect()
}
