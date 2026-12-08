//! Checkout, payment and the pages a customer follows an order on.

use serde_json::{Map, Value, json};

use crate::cart::{self, Cart, Destination, Rate, Totals};
use crate::geo;
use crate::host::{self, Res, int, table, text};
use crate::orders::{self, Details};
use crate::storefront::Store;
use crate::util::{Ctx, Errors, as_text, escape, is_email, redirect, status, truncate};
use crate::views;

const FIELDS: [&str; 14] = [
    "email",
    "name",
    "phone",
    "company",
    "tax_id",
    "country",
    "region",
    "city",
    "postal_code",
    "line1",
    "line2",
    "note",
    "shipping",
    "payment",
];

pub fn handle(store: &mut Store, route: &str) -> Res<Value> {
    match route {
        "checkout" => show(store),
        "checkout.submit" => submit(store),
        "order" => order_page(store),
        "order.return" => payment_return(store),
        "order.pay" => pay_again(store),
        "order.cancel" => cancel(store),
        "order.invoice" => invoice(store),
        "order.download" => download(store),
        _ => Ok(status(404)),
    }
}

pub struct Method {
    pub id: String,
    pub label: String,
    pub description: String,
}

/// The ways to pay: the two the shop handles itself, then whatever payment plugins offer.
/// Card details never pass through here. A payment plugin sends the buyer to its provider's page.
pub fn payment_methods(ctx: &Ctx, total: i64, country: &str, pickup: bool) -> Vec<Method> {
    let mut methods = Vec::new();

    if ctx.settings.on("bank_transfer_enabled", true) {
        methods.push(Method {
            id: "bank".into(),
            label: "Bank transfer".into(),
            description: "We send you our bank details and ship when the transfer arrives.".into(),
        });
    }
    if ctx.settings.on("cod_enabled", true) {
        methods.push(Method {
            id: "cod".into(),
            label: if pickup { "Pay at pickup" } else { "Pay on delivery" }.into(),
            description: "Pay in cash when you receive your order.".into(),
        });
    }

    let offered = host::filter(
        "payment_methods",
        json!({ "methods": [], "total": total, "currency": ctx.settings.currency(), "country": country }),
    );
    for method in offered["methods"].as_array().into_iter().flatten().take(20) {
        let id = method["id"].as_str().unwrap_or_default();
        let valid = !id.is_empty()
            && id.len() <= 40
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
            && !matches!(id, "bank" | "cod");

        if valid && let Some(label) = method["label"].as_str().filter(|label| !label.is_empty()) {
            methods.push(Method {
                id: id.to_owned(),
                label: truncate(label, 80),
                description: truncate(method["description"].as_str().unwrap_or_default(), 200),
            });
        }
    }

    methods
}

/// What the buyer has typed so far, kept in the session so nothing is lost between steps.
fn form(store: &Store) -> Map<String, Value> {
    let mut form = store
        .session
        .get("checkout")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    if !form.contains_key("email") && !store.req.user_email().is_empty() {
        form.insert("email".into(), json!(store.req.user_email()));
        form.insert("name".into(), json!(store.req.user_name()));
    }
    if as_text(form.get("country").unwrap_or(&Value::Null)).is_empty() {
        let allowed = store.req.ctx.settings.allowed_countries();
        let home = store.req.ctx.settings.country();
        let country = if allowed.is_empty() || allowed.contains(&home) {
            home
        } else {
            allowed[0].clone()
        };
        form.insert("country".into(), json!(country));
    }

    form
}

fn value(form: &Map<String, Value>, name: &str) -> String {
    form.get(name).map(as_text).unwrap_or_default()
}

struct Quote {
    cart: Cart,
    coupon: Option<Value>,
    rates: Vec<Rate>,
    chosen: Option<usize>,
    totals: Totals,
    methods: Vec<Method>,
}

/// Work out what this cart costs for what the buyer has entered so far.
fn quote(store: &Store, cart: Cart, form: &Map<String, Value>) -> Res<Quote> {
    let ctx = &store.req.ctx;
    let destination = Destination {
        country: value(form, "country").to_uppercase(),
        region: value(form, "region").to_uppercase(),
    };

    let coupon = cart::coupon(ctx, &cart, &value(form, "email"))?.and_then(Result::ok);
    let before = cart::totals(
        ctx,
        &cart,
        coupon.as_ref(),
        &cart::tax_destination(ctx, &destination),
        None,
    )?;
    let rates = cart::rates(ctx, &cart, &destination, before.subtotal - before.discount)?;

    let wanted = value(form, "shipping");
    let chosen = rates
        .iter()
        .position(|rate| rate.id == wanted)
        .or(if rates.is_empty() { None } else { Some(0) });
    let rate = chosen.map(|index| &rates[index]);

    // Goods collected in the shop are taxed where the shop is.
    let taxed_at = match rate.and_then(|rate| rate.pickup_location) {
        Some(_) => cart::tax_destination(
            ctx,
            &Destination {
                country: String::new(),
                region: String::new(),
            },
        ),
        None => cart::tax_destination(ctx, &destination),
    };
    let totals = cart::totals(ctx, &cart, coupon.as_ref(), &taxed_at, rate)?;
    let pickup = rate.is_some_and(|rate| rate.pickup_location.is_some());
    let methods = payment_methods(ctx, totals.total, &destination.country, pickup);

    Ok(Quote {
        cart,
        coupon,
        rates,
        chosen,
        totals,
        methods,
    })
}

pub fn summary_rows(ctx: &Ctx, totals: &Totals, complete: bool) -> String {
    let mut rows = String::new();
    let mut row = |label: &str, amount: String, class: &str| {
        rows.push_str(&format!(
            r#"<div class="shop-summary-row {class}"><dt>{label}</dt><dd>{amount}</dd></div>"#
        ));
    };

    row("Subtotal", ctx.money(totals.subtotal), "");
    if totals.discount > 0 {
        row("Discount", ctx.money(-totals.discount), "shop-summary-discount");
    }
    if complete {
        row(
            "Shipping",
            if totals.shipping == 0 {
                "Free".to_owned()
            } else {
                ctx.money(totals.shipping)
            },
            "",
        );
    }
    if totals.tax > 0 {
        row(
            if totals.tax_included { "Includes tax" } else { "Tax" },
            ctx.money(totals.tax),
            "",
        );
    }
    row(
        if complete { "Total" } else { "Estimated total" },
        ctx.money(totals.total),
        "shop-summary-total",
    );

    format!(r#"<dl class="shop-summary-rows">{rows}</dl>"#)
}

fn input(form: &Map<String, Value>, errors: &Value, name: &str, label: &str, kind: &str, extra: &str) -> String {
    let error = match errors[name].as_str() {
        Some(message) => format!(r#"<small class="shop-error">{}</small>"#, escape(message)),
        None => String::new(),
    };

    format!(
        r#"<label class="shop-field shop-field-{name}"><span class="shop-label">{label}</span><input class="shop-input" type="{kind}" name="{name}" value="{}" {extra}>{error}</label>"#,
        escape(&value(form, name)),
    )
}

fn show(store: &mut Store) -> Res<Value> {
    let ctx = &store.req.ctx;
    let site = store.site().to_owned();

    let Some(cart) = cart::open(store.req, false)?.filter(|cart| !cart.lines.is_empty()) else {
        return Ok(redirect(&format!("{site}/cart")));
    };
    if !ctx.settings.on("guest_checkout", true) && store.req.user_id().is_none() {
        return Ok(json!({ "redirect": "/login", "flash": "Sign in to check out." }));
    }

    let form = form(store);
    let quote = quote(store, cart, &form)?;
    let errors = store.flash["errors"].clone();
    let steps = ctx.settings.text("checkout_style", "one_page") == "steps";
    let step = if steps {
        form.get("step").and_then(Value::as_i64).unwrap_or(1)
    } else {
        0
    };

    let countries: String = geo::sold_to(&ctx.settings.allowed_countries())
        .iter()
        .map(|(code, name)| {
            format!(
                r#"<option value="{code}"{}>{}</option>"#,
                if value(&form, "country").eq_ignore_ascii_case(code) {
                    " selected"
                } else {
                    ""
                },
                escape(name),
            )
        })
        .collect();
    let country_error = match errors["country"].as_str() {
        Some(message) => format!(r#"<small class="shop-error">{}</small>"#, escape(message)),
        None => String::new(),
    };

    let details = format!(
        r#"<fieldset class="shop-fieldset"><legend>Contact</legend>{email}{phone}</fieldset><fieldset class="shop-fieldset"><legend>Address</legend>{name}{company}{line1}{line2}{city}{region}{postal}<label class="shop-field shop-field-country"><span class="shop-label">Country</span><select class="shop-input" name="country" required data-autosubmit>{countries}</select>{country_error}</label>{tax_id}</fieldset>"#,
        email = input(
            &form,
            &errors,
            "email",
            "Email",
            "email",
            r#"required autocomplete="email" maxlength="254""#
        ),
        phone = input(
            &form,
            &errors,
            "phone",
            "Phone",
            "tel",
            r#"autocomplete="tel" maxlength="30""#
        ),
        name = input(
            &form,
            &errors,
            "name",
            "Full name",
            "text",
            r#"required autocomplete="name" maxlength="120""#
        ),
        company = input(
            &form,
            &errors,
            "company",
            "Company (optional)",
            "text",
            r#"autocomplete="organization" maxlength="120""#
        ),
        line1 = input(
            &form,
            &errors,
            "line1",
            "Street address",
            "text",
            r#"required autocomplete="address-line1" maxlength="160""#
        ),
        line2 = input(
            &form,
            &errors,
            "line2",
            "Apartment, suite (optional)",
            "text",
            r#"autocomplete="address-line2" maxlength="160""#
        ),
        city = input(
            &form,
            &errors,
            "city",
            "City",
            "text",
            r#"required autocomplete="address-level2" maxlength="100""#
        ),
        region = input(
            &form,
            &errors,
            "region",
            "State / province",
            "text",
            r#"autocomplete="address-level1" maxlength="100""#
        ),
        postal = input(
            &form,
            &errors,
            "postal_code",
            "Postal code",
            "text",
            r#"autocomplete="postal-code" maxlength="12""#
        ),
        tax_id = input(
            &form,
            &errors,
            "tax_id",
            "Tax ID (optional)",
            "text",
            r#"maxlength="40""#
        ),
    );

    let shipping_options: String = quote
        .rates
        .iter()
        .enumerate()
        .map(|(index, rate)| {
            let free = quote.coupon.as_ref().is_some_and(|coupon| text(coupon, "kind") == "free_shipping");
            let price = if rate.amount == 0 || free { "Free".to_owned() } else { ctx.money(rate.amount) };
            let hint = if rate.hint.is_empty() {
                String::new()
            } else {
                format!(r#"<small class="shop-choice-hint">{}</small>"#, escape(&rate.hint))
            };
            format!(
                r#"<label class="shop-choice"><input type="radio" name="shipping" value="{}"{} data-autosubmit><span class="shop-choice-label">{}{hint}</span><span class="shop-choice-price">{price}</span></label>"#,
                escape(&rate.id),
                if quote.chosen == Some(index) { " checked" } else { "" },
                escape(&rate.label),
            )
        })
        .collect();
    let shipping_options = if quote.rates.is_empty() {
        views::notice(
            "error",
            "We don't deliver to that address yet. Choose another country or contact us.",
        )
    } else {
        shipping_options
    };

    let wanted = value(&form, "payment");
    let payment_options: String = quote
        .methods
        .iter()
        .enumerate()
        .map(|(index, method)| {
            let checked = method.id == wanted || (index == 0 && !quote.methods.iter().any(|method| method.id == wanted));
            format!(
                r#"<label class="shop-choice"><input type="radio" name="payment" value="{}"{}><span class="shop-choice-label">{}<small class="shop-choice-hint">{}</small></span></label>"#,
                escape(&method.id),
                if checked { " checked" } else { "" },
                escape(&method.label),
                escape(&method.description),
            )
        })
        .collect();
    let payment_options = if quote.totals.total == 0 {
        r#"<p class="shop-summary-note">Nothing to pay for this order.</p>"#.to_owned()
    } else if quote.methods.is_empty() {
        views::notice("error", "No payment method is available right now. Please contact us.")
    } else {
        payment_options
    };

    let delivery = format!(
        r#"<fieldset class="shop-fieldset"><legend>Delivery</legend>{shipping_options}{}</fieldset><fieldset class="shop-fieldset"><legend>Payment</legend>{payment_options}{}</fieldset><label class="shop-field"><span class="shop-label">Order notes (optional)</span><textarea class="shop-input" name="note" rows="3" maxlength="1000">{}</textarea></label>"#,
        error_for(&errors, "shipping"),
        error_for(&errors, "payment"),
        escape(&value(&form, "note")),
    );

    let lines: String = quote
        .cart
        .lines
        .iter()
        .map(|line| {
            format!(
                r#"<li class="shop-summary-line"><span>{} × {}</span><span>{}</span></li>"#,
                line.quantity,
                escape(&line.name()),
                ctx.money(line.total)
            )
        })
        .collect();
    let summary = format!(
        r#"<aside class="shop-summary"><h3 class="shop-summary-title">Your order</h3><ul class="shop-summary-lines">{lines}</ul>{}</aside>"#,
        summary_rows(ctx, &quote.totals, true),
    );

    let place = r#"<button class="shop-button shop-button-primary shop-button-wide" type="submit" name="intent" value="place">Place order</button>"#;
    let (fields, buttons) = match step {
        1 => (
            details,
            r#"<button class="shop-button shop-button-primary shop-button-wide" type="submit" name="intent" value="continue">Continue to delivery</button>"#.to_owned(),
        ),
        2 => (
            delivery,
            format!(r#"{place}<button class="shop-link" type="submit" name="intent" value="back">← Back to your details</button>"#),
        ),
        _ => (format!("{details}{delivery}"), place.to_owned()),
    };
    let progress = match step {
        0 => String::new(),
        step => format!(r#"<p class="shop-steps">Step {step} of 2</p>"#),
    };

    let body = format!(
        r#"<div class="shop-checkout">{progress}<form class="shop-checkout-form" method="post" action="{site}/checkout">{fields}<p class="shop-checkout-actions">{buttons}</p></form>{summary}</div>"#
    );

    let mut output = store.page("Checkout", &body)?;
    output["page"]["noindex"] = json!(true);

    Ok(output)
}

fn error_for(errors: &Value, name: &str) -> String {
    match errors[name].as_str() {
        Some(message) => format!(r#"<small class="shop-error">{}</small>"#, escape(message)),
        None => String::new(),
    }
}

fn submit(store: &mut Store) -> Res<Value> {
    let ctx = &store.req.ctx;
    let site = store.site().to_owned();
    let back = redirect(&format!("{site}/checkout"));

    let Some(cart) = cart::open(store.req, false)?.filter(|cart| !cart.lines.is_empty()) else {
        return Ok(redirect(&format!("{site}/cart")));
    };
    if !ctx.settings.on("guest_checkout", true) && store.req.user_id().is_none() {
        return Ok(redirect("/login"));
    }

    // Each step sends only its own fields, and the rest stay as they were.
    let mut form = form(store);
    for name in FIELDS {
        if store.req.has(name) {
            form.insert(
                name.into(),
                json!(truncate(&store.req.long(name), if name == "note" { 1000 } else { 200 })),
            );
        }
    }

    let steps = ctx.settings.text("checkout_style", "one_page") == "steps";
    let intent = store.req.field("intent");
    let mut errors = Errors::new();

    let email = value(&form, "email").to_lowercase();
    let check_details = matches!(intent.as_str(), "place" | "continue");
    if check_details {
        if !is_email(&email) {
            errors.insert("email".into(), "Enter your email address.".into());
        }

        let (name, phone, country) = (
            value(&form, "name"),
            value(&form, "phone"),
            value(&form, "country").to_uppercase(),
        );
        let (region, city) = (value(&form, "region"), value(&form, "city"));
        let (postal_code, line1) = (value(&form, "postal_code"), value(&form, "line1"));
        geo::validate(
            &geo::Address {
                name: &name,
                phone: &phone,
                country: &country,
                region: &region,
                city: &city,
                postal_code: &postal_code,
                line1: &line1,
            },
            &ctx.settings.allowed_countries(),
            &mut errors,
        );
    }

    // Remember the address on the cart, so an abandoned checkout can be followed up once.
    if is_email(&email) {
        table("carts").eq("id", cart.id()).update(json!({ "email": email }))?;
    }

    let step = match (steps, intent.as_str()) {
        (true, "continue") if errors.is_empty() => 2,
        (true, "continue" | "back") => 1,
        (true, "place") if !errors.is_empty() => 1,
        (true, _) => form.get("step").and_then(Value::as_i64).unwrap_or(1),
        (false, _) => 0,
    };
    form.insert("step".into(), json!(step));

    if intent != "place" || !errors.is_empty() {
        store.session.insert("checkout".into(), Value::Object(form));
        if !errors.is_empty() {
            store.session.insert(
                "flash".into(),
                json!({ "error": "Please check the highlighted fields.", "errors": errors }),
            );
        }
        return Ok(back);
    }

    let quote = quote(store, cart, &form)?;

    let Some(rate) = quote.rates.iter().find(|rate| rate.id == value(&form, "shipping")) else {
        errors.insert("shipping".into(), "Choose how you want to receive your order.".into());
        return refuse(store, form, errors, back);
    };
    let free = quote.totals.total == 0;
    let method = quote.methods.iter().find(|method| method.id == value(&form, "payment"));
    if method.is_none() && !free {
        errors.insert("payment".into(), "Choose how you want to pay.".into());
        return refuse(store, form, errors, back);
    }

    // Plugins for local rules (a tax ID format, an age check) may refuse the checkout here.
    let checked = host::filter(
        "checkout_validate",
        json!({ "errors": {}, "input": form, "total": quote.totals.total }),
    );
    for (field, message) in checked["errors"].as_object().into_iter().flatten().take(20) {
        if let Some(message) = message.as_str() {
            errors.insert(truncate(field, 60), truncate(message, 300));
        }
    }
    if !errors.is_empty() {
        return refuse(store, form, errors, back);
    }

    let details = Details {
        email,
        address: json!({
            "name": value(&form, "name"),
            "phone": value(&form, "phone"),
            "company": value(&form, "company"),
            "tax_id": value(&form, "tax_id"),
            "line1": value(&form, "line1"),
            "line2": value(&form, "line2"),
            "city": value(&form, "city"),
            "region": value(&form, "region"),
            "postal_code": value(&form, "postal_code"),
            "country": value(&form, "country").to_uppercase(),
        }),
        note: value(&form, "note"),
        method: method.map(|method| method.id.clone()).unwrap_or_else(|| "none".into()),
        method_label: method
            .map(|method| method.label.clone())
            .unwrap_or_else(|| "Nothing to pay".into()),
    };

    let order = match orders::place(
        store.req,
        &quote.cart,
        quote.coupon.as_ref(),
        &quote.totals,
        rate,
        &details,
    )? {
        Ok(order) => order,
        Err(reason) => {
            // Undo the half-made order. The message survives, because the session isn't in the database.
            store.warn(&reason);
            let mut output = redirect(&format!("{site}/cart"));
            output["rollback"] = json!(true);
            return Ok(output);
        }
    };

    store.session.remove("checkout");
    store.notify("Thank you! Your order was placed.");

    let page = orders::url(ctx, &order);

    if free {
        orders::mark_paid(ctx, &order, "Nothing to pay", "system")?;
        return Ok(redirect(&page));
    }

    orders::confirm(ctx, &order)?;

    match details.method.as_str() {
        "bank" => Ok(redirect(&page)),
        "cod" => {
            table("orders")
                .eq("id", int(&order, "id"))
                .update(json!({ "status": "processing" }))?;
            orders::note(
                int(&order, "id"),
                "status",
                "processing",
                "Accepted: to be paid on delivery.",
                "system",
            )?;
            Ok(redirect(&page))
        }
        _ => start_payment(store, &order),
    }
}

fn refuse(store: &mut Store, form: Map<String, Value>, errors: Errors, back: Value) -> Res<Value> {
    store.session.insert("checkout".into(), Value::Object(form));
    store.session.insert(
        "flash".into(),
        json!({ "error": "Please check the highlighted fields.", "errors": errors }),
    );

    Ok(back)
}

/// Hand the buyer to the payment plugin that offered the method they chose. It answers with its
/// provider's hosted page to send them to, so no card number is ever typed on this site.
fn start_payment(store: &mut Store, order: &Value) -> Res<Value> {
    let ctx = &store.req.ctx;
    let page = orders::url(ctx, order);
    let method = text(order, "payment_method");
    let items = orders::items(int(order, "id"))?;

    let answer = host::filter(
        "payment_start",
        json!({
            "method": method,
            "order": orders::resource(ctx, order, &items),
            "return_url": ctx.absolute(&format!("{page}/return")),
            "cancel_url": ctx.absolute(&page),
            "webhook_url": ctx.absolute(&format!("{}/webhooks/{method}", ctx.api)),
            "redirect": null,
            "reference": null,
            "paid": false,
        }),
    );

    if let Some(reference) = answer["reference"].as_str().filter(|reference| !reference.is_empty()) {
        table("orders")
            .eq("id", int(order, "id"))
            .update(json!({ "payment_reference": truncate(reference, 190) }))?;
    }

    if answer["paid"] == true {
        let order = host::find("orders", int(order, "id"))?.unwrap_or_else(|| order.clone());
        orders::mark_paid(ctx, &order, answer["reference"].as_str().unwrap_or_default(), method)?;
        return Ok(redirect(&page));
    }

    match answer["redirect"].as_str() {
        Some(target) if target.starts_with("https://") || target.starts_with('/') => Ok(redirect(target)),
        _ => {
            store.warn("We couldn't reach the payment provider. Your order is saved, and you can try paying again.");
            Ok(redirect(&page))
        }
    }
}

fn find_order(store: &Store) -> Res<Option<Value>> {
    let token = store.req.param("token");
    if token.len() < 20 {
        return Ok(None);
    }

    table("orders").eq("token", token).first()
}

fn pays_online(order: &Value) -> bool {
    !matches!(text(order, "payment_method"), "bank" | "cod" | "none")
}

/// Back from the payment provider: ask its plugin how the payment went.
fn payment_return(store: &mut Store) -> Res<Value> {
    let ctx = &store.req.ctx;
    let Some(order) = find_order(store)? else {
        return Ok(status(404));
    };
    let page = orders::url(ctx, &order);

    if text(&order, "payment_status") == "unpaid" && pays_online(&order) {
        let answer = host::filter(
            "payment_status",
            json!({
                "method": text(&order, "payment_method"),
                "order": text(&order, "number"),
                "reference": text(&order, "payment_reference"),
                "total": int(&order, "total"),
                "currency": text(&order, "currency"),
                "query": store.req.raw["query"],
                "status": "pending",
            }),
        );

        match answer["status"].as_str() {
            Some("paid") => {
                let reference = answer["reference"].as_str().unwrap_or_default();
                orders::mark_paid(ctx, &order, &truncate(reference, 190), text(&order, "payment_method"))?;
                store.notify("Payment received. Thank you!");
            }
            Some("failed") => store.warn("The payment didn't go through. You can try again."),
            _ => store.notify("We are waiting for the payment provider to confirm your payment."),
        }
    }

    Ok(redirect(&page))
}

fn pay_again(store: &mut Store) -> Res<Value> {
    let Some(order) = find_order(store)? else {
        return Ok(status(404));
    };

    if text(&order, "payment_status") != "unpaid" || text(&order, "status") != "pending" || !pays_online(&order) {
        return Ok(redirect(&orders::url(&store.req.ctx, &order)));
    }

    start_payment(store, &order)
}

fn cancel(store: &mut Store) -> Res<Value> {
    let ctx = &store.req.ctx;
    let Some(order) = find_order(store)? else {
        return Ok(status(404));
    };
    let page = orders::url(ctx, &order);

    if text(&order, "status") == "pending" && text(&order, "payment_status") == "unpaid" {
        match orders::advance(ctx, &order, "canceled", "customer", None)? {
            Ok(_) => store.notify("Your order was canceled."),
            Err(reason) => store.warn(&reason),
        }
    } else {
        store.warn("This order can no longer be canceled here. Please contact us.");
    }

    Ok(redirect(&page))
}

fn address_html(address: &Value) -> String {
    let part = |key: &str| escape(address[key].as_str().unwrap_or_default());
    let mut lines = vec![part("name"), part("company"), part("line1"), part("line2")];
    lines.push(
        format!("{} {} {}", part("postal_code"), part("city"), part("region"))
            .trim()
            .to_owned(),
    );
    lines.push(escape(geo::country_name(
        address["country"].as_str().unwrap_or_default(),
    )));
    lines.push(part("phone"));

    lines
        .into_iter()
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("<br>")
}

fn items_table(ctx: &Ctx, items: &[Value], with_tax: bool) -> String {
    let rows: String = items
        .iter()
        .map(|item| {
            let tax = if with_tax {
                format!(
                    r#"<td class="shop-line-total">{}.{:02}%</td>"#,
                    int(item, "tax_rate") / 100,
                    int(item, "tax_rate") % 100
                )
            } else {
                String::new()
            };
            let sku = match text(item, "sku") {
                "" => String::new(),
                sku => format!(r#"<small class="shop-choice-hint">SKU {}</small>"#, escape(sku)),
            };
            format!(
                r#"<tr><td>{}{sku}</td><td class="shop-line-qty">{}</td><td class="shop-line-price">{}</td>{tax}<td class="shop-line-total">{}</td></tr>"#,
                escape(text(item, "name")),
                int(item, "quantity"),
                ctx.money(int(item, "unit_price")),
                ctx.money(int(item, "total")),
            )
        })
        .collect();

    format!(
        r#"<table class="shop-table"><thead><tr><th>Product</th><th>Qty</th><th>Price</th>{}<th>Total</th></tr></thead><tbody>{rows}</tbody></table>"#,
        if with_tax { "<th>Tax rate</th>" } else { "" },
    )
}

fn order_totals(order: &Value) -> Totals {
    Totals {
        subtotal: int(order, "subtotal"),
        discount: int(order, "discount"),
        shipping: int(order, "shipping"),
        tax: int(order, "tax"),
        total: int(order, "total"),
        tax_included: order["prices_include_tax"] == true,
        line_taxes: Vec::new(),
    }
}

/// Where a customer follows their order. Whoever holds the link can see it, like a tracking link.
fn order_page(store: &mut Store) -> Res<Value> {
    let ctx = &store.req.ctx;
    let Some(order) = find_order(store)? else {
        return Ok(status(404));
    };
    let items = orders::items(int(&order, "id"))?;
    let page = orders::url(ctx, &order);
    let current = text(&order, "status");
    let unpaid = text(&order, "payment_status") == "unpaid";

    let path: &[&str] = match current {
        "canceled" => &["pending", "canceled"],
        "refunded" => &["pending", "paid", "refunded"],
        _ => &["pending", "paid", "processing", "shipped", "delivered"],
    };
    let reached = path.iter().position(|step| *step == current).unwrap_or(0);
    let timeline: String = path
        .iter()
        .enumerate()
        .map(|(index, step)| {
            let label = match *step {
                "pending" => "Ordered",
                "shipped" if orders::is_pickup(&order) => "Ready for pickup",
                other => orders::label(other),
            };
            format!(
                r#"<li class="shop-step{}">{label}</li>"#,
                if index <= reached { " shop-step-done" } else { "" }
            )
        })
        .collect();

    let mut notes = String::new();
    if unpaid && current == "pending" && text(&order, "payment_method") == "bank" {
        notes.push_str(&format!(
            r#"<div class="shop-panel"><h3>How to pay</h3><p>{}</p><p>Use order #{} as the payment reference.</p></div>"#,
            escape(&ctx.settings.text("bank_instructions", "We will email you our bank details.")).replace('\n', "<br>"),
            escape(text(&order, "number")),
        ));
    }
    if unpaid && current == "pending" && pays_online(&order) {
        notes.push_str(&format!(
            r#"<div class="shop-panel"><p>This order hasn't been paid yet.</p><p><a class="shop-button shop-button-primary" href="{page}/pay">Pay now</a></p></div>"#
        ));
    }
    if !text(&order, "tracking_number").is_empty() {
        let number = escape(text(&order, "tracking_number"));
        let link = match text(&order, "tracking_url") {
            "" => number,
            url => format!(r#"<a href="{}">{number}</a>"#, escape(url)),
        };
        notes.push_str(&format!(
            r#"<div class="shop-panel"><h3>Tracking</h3><p>{} {link}</p></div>"#,
            escape(text(&order, "carrier")),
        ));
    }

    let downloads: String = items
        .iter()
        .filter(|item| !text(item, "download_url").is_empty())
        .map(|item| {
            format!(
                r#"<li><a href="{}/download/{}/{}">{}</a></li>"#,
                ctx.site,
                escape(text(&order, "token")),
                int(item, "id"),
                escape(text(item, "name"))
            )
        })
        .collect();
    if !downloads.is_empty() && !unpaid && !matches!(current, "canceled" | "refunded") {
        notes.push_str(&format!(
            r#"<div class="shop-panel"><h3>Your downloads</h3><ul>{downloads}</ul></div>"#
        ));
    }

    let cancel = if unpaid && current == "pending" {
        format!(
            r#"<form method="post" action="{page}/cancel" data-confirm="Cancel this order?"><button class="shop-link" type="submit">Cancel this order</button></form>"#
        )
    } else {
        String::new()
    };

    let body = format!(
        r#"<div class="shop-order"><p class="shop-order-meta">Placed on {date} · <span class="shop-status shop-status-{current}">{status}</span></p><ol class="shop-steps-line">{timeline}</ol>{notes}{items}<div class="shop-order-columns"><div class="shop-panel"><h3>Deliver to</h3><p>{address}</p><p>{shipping}</p></div><div class="shop-panel"><h3>Payment</h3><p>{payment} · {payment_status}</p>{totals}</div></div><p class="shop-order-actions"><a class="shop-button" href="{page}/invoice">{document}</a>{cancel}</p></div>"#,
        date = ctx.date(int(&order, "created_at")),
        status = orders::label(current),
        items = items_table(ctx, &items, false),
        address = address_html(&order["billing"]),
        shipping = escape(text(&order, "shipping_method")),
        payment = escape(text(&order, "payment_label")),
        payment_status = orders::label(text(&order, "payment_status")),
        totals = summary_rows(ctx, &order_totals(&order), true),
        document = if unpaid { "Invoice" } else { "Receipt" },
    );

    let mut output = store.page(&format!("Order #{}", text(&order, "number")), &body)?;
    output["page"]["noindex"] = json!(true);

    Ok(output)
}

/// A printable invoice before payment, and a receipt after it.
fn invoice(store: &mut Store) -> Res<Value> {
    let ctx = &store.req.ctx;
    let Some(order) = find_order(store)? else {
        return Ok(status(404));
    };
    let items = orders::items(int(&order, "id"))?;
    let paid = text(&order, "payment_status") != "unpaid";
    let title = if paid { "Receipt" } else { "Invoice" };

    let tax_id = match order["billing"]["tax_id"].as_str().unwrap_or_default() {
        "" => String::new(),
        tax_id => format!("<br>Tax ID: {}", escape(tax_id)),
    };
    let paid_on = match order["paid_at"].as_i64() {
        Some(at) => format!("<br>Paid on {}", ctx.date(at)),
        None => String::new(),
    };
    let refunded = match int(&order, "refunded") {
        0 => String::new(),
        amount => format!(r#"<p class="shop-summary-note">Refunded: {}</p>"#, ctx.money(amount)),
    };

    let body = format!(
        r#"<div class="shop-invoice"><div class="shop-order-columns"><div><h3>{seller}</h3><p>{seller_details}</p></div><div><h3>{title} {prefix}{number}</h3><p>Date: {date}{paid_on}<br>Payment: {payment}</p></div></div><div class="shop-panel"><h3>Billed to</h3><p>{address}{tax_id}<br>{email}</p></div>{items}{totals}{refunded}<p class="shop-order-actions"><a class="shop-button" href="{page}">← Back to the order</a></p></div>"#,
        seller = escape(&ctx.settings.text("store_name", "Shop")),
        seller_details = escape(&ctx.settings.text("invoice_details", "")).replace('\n', "<br>"),
        prefix = escape(&ctx.settings.text("invoice_prefix", "INV-")),
        number = escape(text(&order, "number")),
        date = ctx.date(int(&order, "created_at")),
        payment = escape(text(&order, "payment_label")),
        address = address_html(&order["billing"]),
        email = escape(text(&order, "email")),
        items = items_table(ctx, &items, int(&order, "tax") > 0),
        totals = summary_rows(ctx, &order_totals(&order), true),
        page = orders::url(ctx, &order),
    );

    let mut output = store.page(&format!("{title} #{}", text(&order, "number")), &body)?;
    output["page"]["noindex"] = json!(true);
    output["page"]["width"] = json!("normal");

    Ok(output)
}

/// A paid digital product: send the buyer to its file.
fn download(store: &mut Store) -> Res<Value> {
    let Some(order) = find_order(store)? else {
        return Ok(status(404));
    };
    let item_id: i64 = store.req.param("item").parse().unwrap_or(0);
    let item = orders::items(int(&order, "id"))?
        .into_iter()
        .find(|item| int(item, "id") == item_id && !text(item, "download_url").is_empty());

    let allowed =
        text(&order, "payment_status") == "paid" && !matches!(text(&order, "status"), "canceled" | "refunded");

    match item {
        Some(item) if allowed => Ok(redirect(text(&item, "download_url"))),
        Some(_) => {
            store.warn("Your downloads unlock once the order is paid.");
            Ok(redirect(&orders::url(&store.req.ctx, &order)))
        }
        None => Ok(status(404)),
    }
}
