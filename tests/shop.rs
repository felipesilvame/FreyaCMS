//! The Shop plugin, end to end: the real module from `plugins-src/shop`, installed the way an
//! administrator installs it, serving a catalog, taking orders and keeping stock.
//! Rebuild the modules with `tests/fixtures/plugins/build.sh` after changing a plugin.

use std::io::{Cursor, Write};

use app::actions::plugins::{self, database};
use app::models::{ContentWidth, Menu, MenuItem, Plugin, PluginDatum, Post, User, Webhook};
use app::support::plugins::Frequency;
use laravel::http::client::{self, Attachment};
use laravel::mail::{self, Message};
use laravel::model::create;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

const SHOP: &str = include_str!("../plugins-src/shop/plugin.toml");
const SHOP_MODULE: &[u8] = include_bytes!("fixtures/plugins/shop.wasm");
const SHOP_STYLE: &[u8] = include_bytes!("../plugins-src/shop/style.css");
const DEMOPAY: &str = include_str!("../plugins-src/demopay/plugin.toml");
const DEMOPAY_MODULE: &[u8] = include_bytes!("fixtures/plugins/demopay.wasm");

const ADA: &str = "adaadaadaadaadaadaadaadaadaada12";
const BOB: &str = "bobbobbobbobbobbobbobbobbobbob12";

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

async fn install(app: &Application, admin: &User, slug: &str, files: &[(&str, &[u8])]) {
    app.post("/admin/plugins")
        .acting_as(admin)
        .attach("file", Attachment::from_data(zip(files), "plugin.zip"))
        .await
        .assert_redirect();
    app.post(format!("/admin/plugins/{slug}/activation"))
        .acting_as(admin)
        .await
        .assert_redirect();
}

/// A shop that delivers in the United States for a flat 5.00.
async fn open_shop(app: &Application) -> laravel::Result<User> {
    storage::fake("plugins")?;
    let admin = User::factory().administrator().create().await?;

    install(
        app,
        &admin,
        "shop",
        &[
            ("plugin.toml", SHOP.as_bytes()),
            ("plugin.wasm", SHOP_MODULE),
            ("style.css", SHOP_STYLE),
        ],
    )
    .await;

    manage(
        app,
        &admin,
        "/shipping",
        json!({ "name": "United States", "countries": ["US"], "regions": "" }),
    )
    .await;
    manage(
        app,
        &admin,
        "/shipping-rates",
        json!({ "name": "Standard", "zone_id": "1", "kind": "flat", "amount": "5.00", "active": true }),
    )
    .await;

    Ok(admin)
}

/// Submit one of the shop's admin forms.
async fn manage(app: &Application, admin: &User, path: &str, input: Value) {
    app.post(format!("/admin/x/shop{path}"))
        .acting_as(admin)
        .json(input)
        .await
        .assert_redirect();
}

async fn configure(app: &Application, admin: &User, plugin: &str, settings: Value) {
    app.put(format!("/admin/plugins/{plugin}/settings"))
        .acting_as(admin)
        .json(json!({ "settings": settings }))
        .await
        .assert_redirect();
}

async fn rows(table: &str) -> Vec<Value> {
    let shop = Plugin::query()
        .filter(Plugin::slug.eq("shop"))
        .first()
        .await
        .unwrap()
        .expect("the shop is installed");
    let request = json!({ "table": table, "order": [["id", "asc"]] });

    database::run(&shop.manifest, "db.select", &request).await.unwrap()["rows"]
        .as_array()
        .cloned()
        .unwrap()
}

async fn product(app: &Application, admin: &User, name: &str, price: &str, stock: i64) -> Value {
    manage(
        app,
        admin,
        "/products",
        json!({ "name": name, "price": price, "status": "active", "kind": "simple", "manage_stock": true, "stock": stock, "sku": name.to_uppercase() }),
    )
    .await;

    rows("products").await.pop().expect("the product was saved")
}

async fn add_to_cart(app: &Application, visitor: &str, product: &Value, quantity: i64) {
    app.post("/shop/cart/items")
        .cookie("visitor", visitor)
        .json(json!({ "product_id": product["id"], "quantity": quantity }))
        .await
        .assert_redirect_to("/shop/cart");
}

fn address(email: &str, payment: &str) -> Value {
    json!({
        "email": email,
        "name": "Ada Lovelace",
        "phone": "+1 415 555 0100",
        "line1": "1 Market St",
        "city": "San Francisco",
        "region": "CA",
        "postal_code": "94103",
        "country": "US",
        "shipping": "rate:1",
        "payment": payment,
        "intent": "place",
    })
}

async fn check_out(app: &Application, visitor: &str, details: Value) -> TestResponse {
    app.post("/shop/checkout")
        .cookie("visitor", visitor)
        .json(details)
        .await
}

async fn stock_of(product: &Value) -> i64 {
    rows("products")
        .await
        .iter()
        .find(|row| row["id"] == product["id"])
        .and_then(|row| row["stock"].as_i64())
        .expect("the product exists")
}

fn subjects(mail: &mail::MailFake, to: &str) -> Vec<String> {
    mail.queued::<Message>()
        .iter()
        .filter(|queued| queued.has_to(to))
        .map(|queued| queued.subject().to_owned())
        .collect()
}

#[laravel::test]
async fn the_catalog_shows_what_the_admin_puts_on_sale(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;

    app.get("/shop")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Site/PluginPage")
        .equals("plugin.slug", "shop")
        .satisfies("page.html", |html: String| html.contains("No products found."));

    manage(&app, &admin, "/categories", json!({ "name": "Shirts" })).await;
    manage(
        &app,
        &admin,
        "/products",
        json!({
            "name": "Blue Shirt", "price": "25.00", "sale_price": "19.99", "status": "active", "kind": "simple",
            "summary": "Soft cotton.", "manage_stock": true, "stock": 3, "categories": ["1"], "sku": "SHIRT-1",
        }),
    )
    .await;
    manage(
        &app,
        &admin,
        "/products",
        json!({ "name": "Secret Draft", "price": "9.00", "status": "draft" }),
    )
    .await;

    app.get("/shop")
        .await
        .assert_ok()
        .assert_see("Blue Shirt")
        .assert_see("$19.99")
        .assert_dont_see("Secret Draft");
    app.get("/shop/category/shirts")
        .await
        .assert_ok()
        .assert_see("Blue Shirt");
    app.get("/shop/category/hats").await.assert_not_found();
    app.get("/shop/product/secret-draft").await.assert_not_found();

    app.get("/shop/product/blue-shirt")
        .await
        .assert_ok()
        .assert_see("Soft cotton.")
        .assert_see("application/ld+json")
        .assert_inertia()
        .satisfies("page.html", |html: String| {
            html.contains(r#"action="/shop/cart/items""#) && html.contains("Only 3 left") && !html.contains("<script")
        });

    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_see("/shop/product/blue-shirt");
    app.get("/shop/feed/google.xml")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "application/xml")
        .assert_see("<g:price>25.00 USD</g:price>")
        .assert_see("<g:sale_price>19.99 USD</g:sale_price>");
    app.get("/plugins/shop/style.css")
        .await
        .assert_ok()
        .assert_see(".plugin-shop .shop-grid");

    // The mount belongs to the shop while it is on, and to nobody once it is turned off.
    app.delete("/admin/plugins/shop/activation")
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.get("/shop").await.assert_not_found();
    app.get("/shop/product/blue-shirt").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_guest_buys_a_product_and_follows_the_order_to_delivery(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    configure(
        &app,
        &admin,
        "shop",
        json!({ "order_email": "owner@example.com", "bank_instructions": "IBAN XX00 1234" }),
    )
    .await;
    let shirt = product(&app, &admin, "Shirt", "25.00", 5).await;
    let mail = mail::fake();

    add_to_cart(&app, ADA, &shirt, 2).await;
    app.get("/shop/cart")
        .cookie("visitor", ADA)
        .await
        .assert_ok()
        .assert_see("$50.00");
    // Another browser has its own, empty cart.
    app.get("/shop/cart")
        .cookie("visitor", BOB)
        .await
        .assert_see("Your cart is empty.");

    app.get("/shop/checkout")
        .cookie("visitor", ADA)
        .await
        .assert_ok()
        .assert_see("Standard")
        .assert_see("Bank transfer");

    check_out(
        &app,
        ADA,
        json!({ "email": "nope", "country": "US", "intent": "place" }),
    )
    .await
    .assert_redirect_to("/shop/checkout");
    assert!(rows("orders").await.is_empty());

    check_out(&app, ADA, address("ada@example.com", "bank"))
        .await
        .assert_redirect();

    let order = rows("orders").await.pop().expect("an order");
    assert_eq!(order["number"], "1001");
    assert_eq!(
        (order["status"].as_str(), order["payment_status"].as_str()),
        (Some("pending"), Some("unpaid"))
    );
    assert_eq!(
        (
            order["subtotal"].as_i64(),
            order["shipping"].as_i64(),
            order["total"].as_i64()
        ),
        (Some(5000), Some(500), Some(5500))
    );
    assert_eq!(stock_of(&shirt).await, 3);
    assert_eq!(
        subjects(&mail, "ada@example.com"),
        ["We received your order – order #1001"]
    );
    assert_eq!(subjects(&mail, "owner@example.com"), ["New order #1001"]);

    let page = format!("/shop/order/{}", order["token"].as_str().unwrap());
    app.get(&page)
        .await
        .assert_ok()
        .assert_see("IBAN XX00 1234")
        .assert_see("Pending payment");
    app.get(format!("{page}/invoice"))
        .await
        .assert_ok()
        .assert_see("Invoice INV-1001");
    app.get("/shop/order/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        .await
        .assert_not_found();
    // The cart was used up by the order.
    app.get("/shop/cart")
        .cookie("visitor", ADA)
        .await
        .assert_see("Your cart is empty.");

    let desk = format!("/orders/{}", order["id"]);
    manage(
        &app,
        &admin,
        &format!("{desk}/paid"),
        json!({ "reference": "TRANSFER-9" }),
    )
    .await;
    manage(
        &app,
        &admin,
        &format!("{desk}/status"),
        json!({ "status": "shipped", "carrier": "UPS", "tracking_number": "1Z999", "tracking_url": "https://example.com/t/1Z999" }),
    )
    .await;
    manage(
        &app,
        &admin,
        &format!("{desk}/status"),
        json!({ "status": "delivered" }),
    )
    .await;

    // An order that arrived can't be sent back to an earlier step.
    app.post(format!("/admin/x/shop{desk}/status"))
        .acting_as(&admin)
        .json(json!({ "status": "processing" }))
        .await
        .assert_invalid(&["status"]);

    let order = rows("orders").await.pop().expect("an order");
    assert_eq!(
        (order["status"].as_str(), order["payment_status"].as_str()),
        (Some("delivered"), Some("paid"))
    );
    assert_eq!(order["payment_reference"], "TRANSFER-9");
    assert_eq!(
        subjects(&mail, "ada@example.com")[1..],
        [
            "Payment received – order #1001",
            "Your order is on its way – order #1001",
            "Your order was delivered – order #1001",
        ]
    );
    app.get(&page).await.assert_see("1Z999").assert_see("Delivered");
    app.get(format!("{page}/invoice")).await.assert_see("Receipt INV-1001");

    app.get(format!("/admin/x/shop{desk}"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Plugins/Screen")
        .equals("screen.title", "Order #1001");
    app.get("/admin/x/shop")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("screen.view.1.items.0.value", "$55.00");

    Ok(())
}

#[laravel::test]
async fn the_last_unit_is_never_sold_twice(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    let lamp = product(&app, &admin, "Lamp", "40.00", 1).await;
    let mail = mail::fake();

    add_to_cart(&app, ADA, &lamp, 1).await;
    add_to_cart(&app, BOB, &lamp, 1).await;

    check_out(&app, ADA, address("ada@example.com", "bank"))
        .await
        .assert_redirect();
    assert_eq!(stock_of(&lamp).await, 0);

    // Bob's order fails halfway through, and everything it had written is undone.
    check_out(&app, BOB, address("bob@example.com", "bank"))
        .await
        .assert_redirect_to("/shop/cart");

    assert_eq!(rows("orders").await.len(), 1);
    assert_eq!(rows("order_items").await.len(), 1);
    assert_eq!(stock_of(&lamp).await, 0);
    assert!(subjects(&mail, "bob@example.com").is_empty());

    app.post("/shop/cart/items")
        .cookie("visitor", "carolcarolcarolcarolcarolcarol12")
        .json(json!({ "product_id": lamp["id"], "quantity": 1 }))
        .follow_redirects()
        .await
        .assert_see("That product is sold out.");

    // Canceling Ada's order puts the lamp back on the shelf.
    let order = rows("orders").await.pop().expect("an order");
    manage(
        &app,
        &admin,
        &format!("/orders/{}/status", order["id"]),
        json!({ "status": "canceled" }),
    )
    .await;
    assert_eq!(stock_of(&lamp).await, 1);

    Ok(())
}

#[laravel::test]
async fn coupons_shipping_and_taxes_add_up(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    configure(&app, &admin, "shop", json!({ "tax_enabled": true })).await;
    manage(
        &app,
        &admin,
        "/taxes",
        json!({ "name": "Sales tax", "rate": "10", "country": "US", "tax_class": "standard" }),
    )
    .await;
    manage(
        &app,
        &admin,
        "/coupons",
        json!({ "code": "save20", "kind": "percent", "amount": "20", "usage_limit": 1, "active": true }),
    )
    .await;
    let desk = product(&app, &admin, "Desk", "50.00", 10).await;

    add_to_cart(&app, ADA, &desk, 2).await;
    app.post("/shop/cart/coupon")
        .cookie("visitor", ADA)
        .json(json!({ "code": "nothing" }))
        .follow_redirects()
        .await
        .assert_see("That coupon doesn't exist.");
    app.post("/shop/cart/coupon")
        .cookie("visitor", ADA)
        .json(json!({ "code": "save20" }))
        .follow_redirects()
        .await
        .assert_see("Coupon applied.");

    check_out(&app, ADA, address("ada@example.com", "cod"))
        .await
        .assert_redirect();

    // 100.00 of desks, 20% off, 5.00 shipping, and 10% tax on the 80.00 of goods.
    let order = rows("orders").await.pop().expect("an order");
    assert_eq!(
        ["subtotal", "discount", "shipping", "tax", "total"].map(|key| order[key].as_i64().unwrap()),
        [10_000, 2_000, 500, 800, 9_300]
    );
    assert_eq!(
        (order["status"].as_str(), order["coupon_code"].as_str()),
        (Some("processing"), Some("SAVE20"))
    );

    // The coupon had one use.
    add_to_cart(&app, BOB, &desk, 1).await;
    app.post("/shop/cart/coupon")
        .cookie("visitor", BOB)
        .json(json!({ "code": "SAVE20" }))
        .follow_redirects()
        .await
        .assert_see("That coupon has been used up.");

    Ok(())
}

#[laravel::test]
async fn refunds_return_money_and_stock(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    let mug = product(&app, &admin, "Mug", "10.00", 5).await;

    add_to_cart(&app, ADA, &mug, 3).await;
    check_out(&app, ADA, address("ada@example.com", "bank"))
        .await
        .assert_redirect();
    let order = rows("orders").await.pop().expect("an order");
    let desk = format!("/orders/{}", order["id"]);
    let item = rows("order_items").await.pop().expect("an item");

    // Nothing was paid yet, so there is nothing to give back.
    app.post(format!("/admin/x/shop{desk}/refund"))
        .acting_as(&admin)
        .json(json!({ "amount": "10.00" }))
        .await
        .assert_invalid(&["amount"]);

    manage(&app, &admin, &format!("{desk}/paid"), json!({})).await;
    assert_eq!(stock_of(&mug).await, 2);

    let mut refund = json!({ "amount": "10.00", "reason": "One arrived broken" });
    refund[format!("restock_{}", item["id"])] = json!(1);
    manage(&app, &admin, &format!("{desk}/refund"), refund).await;

    let order = rows("orders").await.pop().expect("an order");
    assert_eq!(
        (order["refunded"].as_i64(), order["payment_status"].as_str()),
        (Some(1000), Some("partially_refunded"))
    );
    assert_eq!(stock_of(&mug).await, 3);

    app.post(format!("/admin/x/shop{desk}/refund"))
        .acting_as(&admin)
        .json(json!({ "amount": "999.00" }))
        .await
        .assert_invalid(&["amount"]);
    manage(&app, &admin, &format!("{desk}/refund"), json!({ "amount": "25.00" })).await;

    let order = rows("orders").await.pop().expect("an order");
    assert_eq!(
        (order["status"].as_str(), order["payment_status"].as_str()),
        (Some("refunded"), Some("refunded"))
    );
    assert_eq!(rows("refunds").await.len(), 2);

    Ok(())
}

#[laravel::test]
async fn products_with_options_and_downloads_sell_their_own_way(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    manage(
        &app,
        &admin,
        "/products",
        json!({
            "name": "Hoodie", "price": "60.00", "status": "active", "kind": "variable", "manage_stock": true,
            "options": "Size", "variants": [
                { "name": "M", "sku": "HOOD-M", "price": "", "stock": 2, "active": true },
                { "name": "XL", "sku": "HOOD-XL", "price": "65.00", "stock": 0, "active": true },
            ],
        }),
    )
    .await;
    manage(
        &app,
        &admin,
        "/products",
        json!({ "name": "Ebook", "price": "12.00", "status": "active", "kind": "digital", "download_url": "/storage/ebook.pdf" }),
    )
    .await;

    let products = rows("products").await;
    let variants = rows("variants").await;
    assert_eq!(products[0]["stock"], 2);

    app.post("/shop/cart/items")
        .cookie("visitor", ADA)
        .json(json!({ "product_id": products[0]["id"] }))
        .follow_redirects()
        .await
        .assert_see("Choose an option first.");
    app.post("/shop/cart/items")
        .cookie("visitor", ADA)
        .json(json!({ "product_id": products[0]["id"], "variant_id": variants[1]["id"] }))
        .follow_redirects()
        .await
        .assert_see("That product is sold out.");
    app.post("/shop/cart/items")
        .cookie("visitor", ADA)
        .json(json!({ "product_id": products[0]["id"], "variant_id": variants[0]["id"], "quantity": 2 }))
        .await
        .assert_redirect();
    check_out(&app, ADA, address("ada@example.com", "cod"))
        .await
        .assert_redirect();

    let variants = rows("variants").await;
    assert_eq!(
        (
            variants[0]["stock"].as_i64(),
            rows("products").await[0]["stock"].as_i64()
        ),
        (Some(0), Some(0))
    );
    assert_eq!(rows("order_items").await[0]["name"], "Hoodie – M");

    // A download needs no shipping, and unlocks when it is paid.
    add_to_cart(&app, BOB, &products[1], 1).await;
    let mut details = address("bob@example.com", "bank");
    details["shipping"] = json!("none");
    check_out(&app, BOB, details).await.assert_redirect();

    let order = rows("orders").await.pop().expect("an order");
    let item = rows("order_items").await.pop().expect("an item");
    let download = format!("/shop/download/{}/{}", order["token"].as_str().unwrap(), item["id"]);
    assert_eq!(order["shipping"], 0);

    app.get(&download)
        .await
        .assert_redirect_to(format!("/shop/order/{}", order["token"].as_str().unwrap()));
    manage(&app, &admin, &format!("/orders/{}/paid", order["id"]), json!({})).await;
    app.get(&download).await.assert_redirect_to("/storage/ebook.pdf");
    assert_eq!(rows("orders").await.pop().expect("an order")["status"], "delivered");

    Ok(())
}

#[laravel::test]
async fn plugin_roles_open_only_their_own_screens(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    let clerk = User::factory().create().await?;
    let stranger = User::factory().create().await?;

    app.get("/admin/x/shop/orders").await.assert_redirect_to("/login");
    app.get("/admin/x/shop/orders")
        .acting_as(&clerk)
        .await
        .assert_forbidden();

    app.put(format!("/admin/users/{}", clerk.id))
        .acting_as(&admin)
        .json(json!({
            "name": &clerk.name, "email": &clerk.email, "role": "subscriber",
            "plugin_roles": ["shop:order_manager", "shop:emperor", "other:order_manager"],
        }))
        .await
        .assert_redirect();

    let clerk = User::find_or_fail(clerk.id).await?;
    assert_eq!(clerk.plugin_roles, Some(json!(["shop:order_manager"])));

    app.get("/admin/x/shop/orders")
        .acting_as(&clerk)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Plugins/Screen")
        .has_count("plugins.menus.0.items", 2)
        .equals("plugins.menus.0.items.0.icon", "chart")
        .equals("plugins.menus.0.items.1.icon", "orders");
    app.get("/admin/x/shop").acting_as(&clerk).await.assert_ok();
    app.get("/admin/x/shop/products")
        .acting_as(&clerk)
        .await
        .assert_forbidden();
    app.post("/admin/x/shop/coupons")
        .acting_as(&clerk)
        .json(json!({ "code": "FREE", "kind": "percent", "amount": "100" }))
        .await
        .assert_forbidden();
    assert!(rows("coupons").await.is_empty());

    app.get("/admin/x/shop/orders")
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    app.get("/admin/x/shop/nowhere")
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.get("/admin/x/missing").acting_as(&admin).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_payment_plugin_extends_the_checkout(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    install(
        &app,
        &admin,
        "demopay",
        &[("plugin.toml", DEMOPAY.as_bytes()), ("plugin.wasm", DEMOPAY_MODULE)],
    )
    .await;
    let bag = product(&app, &admin, "Bag", "30.00", 5).await;

    add_to_cart(&app, ADA, &bag, 1).await;
    app.get("/shop/checkout")
        .cookie("visitor", ADA)
        .await
        .assert_ok()
        .assert_see("Card (demo)")
        .assert_see("Demo Express");

    // The buyer is sent to the provider and comes back paid. No card number touches the site.
    let mut details = address("ada@example.com", "demopay");
    details["shipping"] = json!("courier:demo-express");
    let sent_away = check_out(&app, ADA, details).await;

    let order = rows("orders").await.pop().expect("an order");
    let page = format!("/shop/order/{}", order["token"].as_str().unwrap());
    sent_away.assert_redirect_to(format!("{page}/return?demo=approved"));
    assert_eq!(
        (order["payment_status"].as_str(), order["shipping"].as_i64()),
        (Some("unpaid"), Some(1500))
    );

    app.get(format!("{page}/return?demo=approved"))
        .await
        .assert_redirect_to(&page);
    let order = rows("orders").await.pop().expect("an order");
    assert_eq!(
        (order["status"].as_str(), order["payment_reference"].as_str()),
        (Some("paid"), Some("DEMO-1001"))
    );

    // The shop announced the payment, and the other plugin heard it.
    let heard = PluginDatum::query()
        .filter(PluginDatum::key.eq("last_paid_order"))
        .first()
        .await?
        .map(|datum| datum.value);
    assert_eq!(heard.as_deref(), Some("1001"));

    manage(&app, &admin, &format!("/orders/{}/label", order["id"]), json!({})).await;
    manage(
        &app,
        &admin,
        &format!("/orders/{}/refund", order["id"]),
        json!({ "amount": "45.00" }),
    )
    .await;
    let order = rows("orders").await.pop().expect("an order");
    assert_eq!(order["tracking_number"], "DX1001");
    assert_eq!(rows("refunds").await[0]["reference"], "DEMO-REFUND-1001");

    // A declined payment leaves the order unpaid until the provider's signed webhook settles it.
    configure(
        &app,
        &admin,
        "demopay",
        json!({ "decline": true, "webhook_secret": "s3cret", "express": true }),
    )
    .await;
    add_to_cart(&app, BOB, &bag, 1).await;
    check_out(&app, BOB, address("bob@example.com", "demopay"))
        .await
        .assert_redirect();
    let second = rows("orders").await.pop().expect("an order");
    let page = format!("/shop/order/{}", second["token"].as_str().unwrap());

    app.get(format!("{page}/return?demo=declined"))
        .follow_redirects()
        .await
        .assert_see("The payment didn't go through.");

    let call = json!({ "order": "1002", "status": "paid", "reference": "PSP-77" }).to_string();
    app.post("/api/x/shop/webhooks/demopay")
        .header("content-type", "application/json")
        .header("x-demo-signature", "forged")
        .body(call.clone())
        .await
        .assert_bad_request();
    assert_eq!(
        rows("orders").await.pop().expect("an order")["payment_status"],
        "unpaid"
    );

    app.post("/api/x/shop/webhooks/demopay")
        .header("content-type", "application/json")
        .header("x-demo-signature", "s3cret")
        .body(call)
        .await
        .assert_ok();
    let second = rows("orders").await.pop().expect("an order");
    assert_eq!(
        (second["payment_status"].as_str(), second["payment_reference"].as_str()),
        (Some("paid"), Some("PSP-77"))
    );

    Ok(())
}

#[laravel::test]
async fn orders_are_announced_to_signed_webhooks(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    let http = client::fake();

    app.post("/admin/webhooks")
        .acting_as(&admin)
        .json(json!({ "name": "ERP", "url": "https://erp.example.com/hook", "events": ["shop.order.*"], "enabled": true }))
        .await
        .assert_redirect();
    app.post("/admin/webhooks")
        .acting_as(&admin)
        .json(json!({ "name": "Bad", "url": "ftp://erp.example.com", "events": ["*"] }))
        .await
        .assert_invalid(&["url"]);
    let webhook = Webhook::query().first().await?.expect("a webhook");

    let pen = product(&app, &admin, "Pen", "2.00", 50).await;
    add_to_cart(&app, ADA, &pen, 1).await;
    check_out(&app, ADA, address("ada@example.com", "bank"))
        .await
        .assert_redirect();

    http.assert_sent(|request| {
        let body = String::from_utf8_lossy(request.body()).into_owned();

        request.url() == "https://erp.example.com/hook"
            && request.header("x-freya-event") == Some("shop.order.created")
            && request.header("x-freya-signature")
                == Some(app::actions::webhooks::signature(&webhook.secret, &body).as_str())
            && body.contains(r#""number":"1001""#)
    });
    // The product being saved was not an order event, so it was not sent.
    http.assert_sent_count(1);

    let webhook = Webhook::find_or_fail(webhook.id).await?;
    assert_eq!((webhook.last_status, webhook.failures), (Some(200), 0));

    Ok(())
}

#[laravel::test]
async fn the_shop_api_serves_the_catalog_and_guards_the_rest(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    let cap = product(&app, &admin, "Cap", "15.00", 4).await;

    app.get("/api/x/shop/products")
        .await
        .assert_ok()
        .assert_json_path("total", 1)
        .assert_json_path("data.0.sku", "CAP")
        .assert_json_path("data.0.price", 1500)
        .assert_json_path("data.0.stock", 4);
    app.get(format!("/api/x/shop/products/{}", cap["id"])).await.assert_ok();
    app.get("/api/x/shop/products/999").await.assert_not_found();

    // Without a key in the settings, orders and stock stay closed to everyone.
    app.get("/api/x/shop/orders").await.assert_unauthorized();
    app.get("/api/x/shop/orders").token("").await.assert_unauthorized();

    configure(&app, &admin, "shop", json!({ "api_key": "a-long-enough-api-key" })).await;
    app.get("/api/x/shop/orders")
        .token("a-wrong-enough-api-key")
        .await
        .assert_unauthorized();
    app.get("/api/x/shop/orders")
        .token("a-long-enough-api-key")
        .await
        .assert_ok()
        .assert_json_path("total", 0);

    app.put("/api/x/shop/stock")
        .token("a-long-enough-api-key")
        .json(json!({ "sku": "CAP", "quantity": 40 }))
        .await
        .assert_ok()
        .assert_json_path("stock", 40);
    assert_eq!(stock_of(&cap).await, 40);
    app.put("/api/x/shop/stock")
        .json(json!({ "sku": "CAP", "quantity": 0 }))
        .await
        .assert_unauthorized();

    app.delete("/api/x/shop/products").await.assert_status(405);
    app.get("/api/x/nothing/products").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_product_block_sells_from_inside_a_post(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    let vase = product(&app, &admin, "Vase", "80.00", 2).await;

    let post = create!(Post::factory().published() {
        author: &admin,
        slug: "about-our-vase",
        blocks: json!([{ "id": "b1", "type": "plugin", "plugin": "shop", "block": "product", "version": "1.0.0", "data": { "product": vase["id"] }, "html": "" }]),
    })
    .await?;

    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("post.blocks.0.html", |html: String| {
            html.contains("$80.00") && html.contains(r#"action="/shop/cart/items""#) && html.contains("Only 2 left")
        });

    // The block is drawn for each visitor, so it always shows today's price and stock.
    manage(
        &app,
        &admin,
        &format!("/products/{}", vase["id"]),
        json!({ "name": "Vase", "price": "95.00", "status": "active", "kind": "simple", "manage_stock": true, "stock": 0 }),
    )
    .await;

    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_inertia()
        .satisfies("post.blocks.0.html", |html: String| {
            html.contains("$95.00") && html.contains("Sold out")
        });

    Ok(())
}

#[laravel::test]
async fn an_abandoned_cart_gets_one_reminder_that_brings_it_back(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    let book = product(&app, &admin, "Book", "20.00", 9).await;
    let mail = mail::fake();

    add_to_cart(&app, ADA, &book, 1).await;
    // Ada starts checking out, leaves her address, and wanders off.
    check_out(&app, ADA, json!({ "email": "ada@example.com", "country": "US" }))
        .await
        .assert_redirect();

    plugins::run_schedule(Frequency::Hourly).await?;
    assert!(subjects(&mail, "ada@example.com").is_empty());

    app.travel(5.hours());
    plugins::run_schedule(Frequency::Hourly).await?;
    plugins::run_schedule(Frequency::Hourly).await?;
    assert_eq!(subjects(&mail, "ada@example.com"), ["You left something in your cart"]);

    let cart = rows("carts").await.pop().expect("a cart");
    assert_eq!(cart["status"], "abandoned");

    // She opens the link on her phone, and the cart is there.
    app.get(format!("/shop/recover/{}", cart["recovery_token"].as_str().unwrap()))
        .cookie("visitor", BOB)
        .follow_redirects()
        .await
        .assert_see("Welcome back!")
        .assert_see("Book");

    Ok(())
}

#[laravel::test]
async fn the_shop_prepares_its_data_when_it_is_first_turned_on(app: Application) -> laravel::Result<()> {
    open_shop(&app).await?;

    let shop = Plugin::query()
        .filter(Plugin::slug.eq("shop"))
        .first()
        .await?
        .expect("the shop");
    assert_eq!(shop.data_version.as_deref(), Some(shop.version.as_str()));

    // Nothing was sold or stocked yet, and the first warehouse is already there.
    let locations = rows("locations").await;
    assert_eq!(locations.len(), 1);
    assert_eq!(
        (locations[0]["name"].as_str(), locations[0]["is_default"].as_bool()),
        (Some("Main warehouse"), Some(true))
    );

    Ok(())
}

async fn import(app: &Application, admin: &User, file: &str, update: bool) -> TestResponse {
    app.post("/admin/x/shop/products/import")
        .acting_as(admin)
        .json(json!({ "file": file, "update": update }))
        .await
}

fn by_sku<'a>(rows: &'a [Value], sku: &str) -> &'a Value {
    rows.iter()
        .find(|row| row["sku"] == sku)
        .unwrap_or_else(|| panic!("no row has the SKU {sku}"))
}

#[laravel::test]
async fn a_catalog_is_imported_from_a_csv_file(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    let reader = User::factory().create().await?;

    app.get("/admin/x/shop/products/import")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("screen.title", "Import products")
        .equals("screen.view.0.fields.0.kind", "file");
    app.get("/admin/x/shop/products/import/template.csv")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_header_contains("content-type", "text/csv")
        .assert_see("sku,parent_sku,name,price");
    import(&app, &reader, "sku,name,price\nX-1,Thing,5\n", true)
        .await
        .assert_forbidden();

    // A spreadsheet's export: quotes around a value with a comma, and a variant under its product.
    let catalog = "sku,parent_sku,name,price,sale_price,status,stock,categories,tags,summary\r\n\
        MUG-01,,\"Coffee mug, large\",12.50,,active,40,Kitchen | Gifts,ceramic,Holds 350 ml.\r\n\
        SHIRT-01,,Linen shirt,49.00,39.00,active,,Shirts,,\r\n\
        SHIRT-01-M,SHIRT-01,M,,,,12,,,\r\n\
        SHIRT-01-L,SHIRT-01,L,52.00,,,8,,,\r\n";
    import(&app, &admin, catalog, true)
        .await
        .assert_redirect_to("/admin/x/shop/products");

    let products = rows("products").await;
    let (mug, shirt) = (by_sku(&products, "MUG-01"), by_sku(&products, "SHIRT-01"));
    assert_eq!(products.len(), 2);
    assert_eq!(
        (
            mug["name"].as_str(),
            mug["slug"].as_str(),
            mug["price"].as_i64(),
            mug["stock"].as_i64()
        ),
        (
            Some("Coffee mug, large"),
            Some("coffee-mug-large"),
            Some(1250),
            Some(40)
        )
    );
    assert_eq!(
        (
            shirt["kind"].as_str(),
            shirt["sale_price"].as_i64(),
            shirt["stock"].as_i64(),
            shirt["manage_stock"].as_bool()
        ),
        (Some("variable"), Some(3900), Some(20), Some(true))
    );

    let variants = rows("variants").await;
    let large = by_sku(&variants, "SHIRT-01-L");
    assert_eq!(
        (
            large["product_id"].as_i64(),
            large["price"].as_i64(),
            large["stock"].as_i64()
        ),
        (shirt["id"].as_i64(), Some(5200), Some(8))
    );
    assert_eq!(by_sku(&variants, "SHIRT-01-M")["price"], Value::Null);

    assert_eq!(rows("categories").await.len(), 3);
    assert_eq!(rows("product_categories").await.len(), 3);
    assert_eq!(rows("stock_levels").await.len(), 3);

    app.get("/shop")
        .await
        .assert_ok()
        .assert_see("Coffee mug, large")
        .assert_see("Linen shirt");
    app.get("/shop/category/kitchen")
        .await
        .assert_ok()
        .assert_see("Coffee mug, large");

    // Only the columns in the file change. This one came from a spreadsheet that writes 13,00.
    import(&app, &admin, "SKU;Price\nMUG-01;13,00\n", true)
        .await
        .assert_redirect();
    import(
        &app,
        &admin,
        "sku,parent_sku,stock\nMUG-01,,35\nSHIRT-01-M,SHIRT-01,10\n",
        true,
    )
    .await
    .assert_redirect();

    let products = rows("products").await;
    let mug = by_sku(&products, "MUG-01");
    assert_eq!(
        (
            mug["name"].as_str(),
            mug["price"].as_i64(),
            mug["stock"].as_i64(),
            mug["status"].as_str()
        ),
        (Some("Coffee mug, large"), Some(1300), Some(35), Some("active"))
    );
    assert_eq!(by_sku(&products, "SHIRT-01")["stock"], 18);
    assert_eq!(by_sku(&rows("variants").await, "SHIRT-01-M")["stock"], 10);
    assert_eq!(rows("product_categories").await.len(), 3);
    // Every change of stock is in the history: three when the catalog came in, two just now.
    assert_eq!(rows("stock_movements").await.len(), 5);

    // One bad row stops the whole file, and says which rows to fix.
    import(
        &app,
        &admin,
        "sku,name,price\nNEW-1,Thing,abc\nNEW-2,,4\nNEW-3,Fine,5\n",
        true,
    )
    .await
    .assert_invalid(&["file", "row_000", "row_001"]);
    import(&app, &admin, "sku,parent_sku,name\nCAP-S,CAP-01,S\n", true)
        .await
        .assert_invalid(&["file", "row_000"]);
    import(&app, &admin, "name,price\nThing,5\n", true)
        .await
        .assert_invalid(&["file"]);
    import(&app, &admin, "sku,name\nA-1,Thing\nA-1,Again\n", true)
        .await
        .assert_invalid(&["file"]);
    assert_eq!(rows("products").await.len(), 2);

    // Without updating, what the shop has is left alone and only new products come in, as drafts.
    import(
        &app,
        &admin,
        "sku,name,price\nMUG-01,Renamed,1\nLAMP-01,Lamp,20\n",
        false,
    )
    .await
    .assert_redirect();

    let products = rows("products").await;
    assert_eq!(by_sku(&products, "MUG-01")["name"], "Coffee mug, large");
    assert_eq!(by_sku(&products, "LAMP-01")["status"], "draft");
    app.get("/shop").await.assert_dont_see("Lamp");

    Ok(())
}

/// One of the shop's blocks, as the editor stores it in a page.
fn shop_block(id: &str, block: &str, data: Value) -> Value {
    json!({ "id": id, "type": "plugin", "plugin": "shop", "block": block, "version": "1.2.0", "data": data, "html": "saved" })
}

#[laravel::test]
async fn a_page_template_lays_out_the_product_page(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    manage(&app, &admin, "/categories", json!({ "name": "Home" })).await;
    manage(
        &app,
        &admin,
        "/products",
        json!({
            "name": "Vase", "price": "80.00", "status": "active", "kind": "simple", "summary": "Hand thrown.",
            "manage_stock": true, "stock": 2, "categories": ["1"],
        }),
    )
    .await;
    let lamp = product(&app, &admin, "Lamp", "40.00", 9).await;

    let layout = create!(Post::factory().template() {
        author: &admin,
        title: "Product layout",
        blocks: json!([
            shop_block("menu", "shop_menu", json!({ "categories": true })),
            shop_block("crumbs", "breadcrumbs", json!({})),
            { "id": "cols", "type": "columns", "columns": [
                { "id": "left", "blocks": [shop_block("pictures", "product_gallery", json!({}))] },
                { "id": "right", "blocks": [
                    shop_block("price", "product_price", json!({})),
                    shop_block("buy", "product_buy", json!({ "label": "Take it home" })),
                    shop_block("other", "product_price", json!({ "product": lamp["id"] })),
                ] },
            ] },
            { "id": "note", "type": "paragraph", "html": "Free returns." },
            shop_block("more", "related_products", json!({ "title": "More like this" })),
            shop_block("listing", "catalog_products", json!({})),
        ]),
        show_header: false,
        show_title: false,
        content_width: ContentWidth::Full,
    })
    .await?;

    app.get("/admin/x/shop/appearance")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("screen.title", "Appearance")
        .equals("screen.view.1.fields.2.options.1.label", "Product layout");
    manage(
        &app,
        &admin,
        "/appearance",
        json!({ "product_template": layout.id.to_string(), "show_header": true, "show_navigation": true, "show_footer": true, "shop_bar": true }),
    )
    .await;

    add_to_cart(&app, ADA, &lamp, 3).await;

    // The shop draws its blocks in the template for this product and this visitor.
    app.get("/shop/product/vase")
        .cookie("visitor", ADA)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Site/PluginPage")
        .equals("page.html", "")
        .equals("page.show_title", false)
        .equals("page.width", "full")
        .equals("chrome.show_header", false)
        .equals("chrome.show_footer", true)
        .has_count("page.blocks", 6)
        .satisfies("page.blocks.0.html", |html: String| {
            html.contains(r#"href="/shop/category/home""#) && html.contains(r#"<span class="shop-nav-count">3</span>"#)
        })
        .satisfies("page.blocks.1.html", |html: String| {
            html.contains(r#"href="/shop/category/home""#) && html.contains(">Home</a>") && html.contains("Vase")
        })
        .satisfies("page.blocks.2.columns.0.blocks.0.html", |html: String| {
            html.contains("shop-gallery")
        })
        .satisfies("page.blocks.2.columns.1.blocks.0.html", |html: String| {
            html.contains("$80.00")
        })
        .satisfies("page.blocks.2.columns.1.blocks.1.html", |html: String| {
            html.contains("Only 2 left")
                && html.contains("Take it home")
                && html.contains(r#"action="/shop/cart/items""#)
        })
        .satisfies("page.blocks.2.columns.1.blocks.2.html", |html: String| {
            html.contains("$40.00")
        })
        .equals("page.blocks.3.html", "Free returns.")
        .satisfies("page.blocks.4.html", |html: String| {
            html.contains("More like this") && html.contains("Lamp") && !html.contains("Vase")
        })
        // A catalog block has nothing to show on a product page.
        .equals("page.blocks.5.html", "");

    // The other pages keep the standard layout, and say so to the site's frame.
    app.get("/shop")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("page.blocks", Value::Null)
        .equals("page.width", "wide")
        .equals("chrome.show_header", true)
        .satisfies("page.html", |html: String| {
            html.contains("shop-nav") && html.contains("Vase")
        });

    // A template that places nothing of the product frames the standard page at its Content block.
    let frame = create!(Post::factory().template() {
        author: &admin,
        title: "Shop frame",
        blocks: json!([
            shop_block("search", "search", json!({ "placeholder": "Find a gift" })),
            { "id": "slot", "type": "content" },
            shop_block("tags", "tags", json!({})),
        ]),
    })
    .await?;
    manage(
        &app,
        &admin,
        "/appearance",
        json!({ "catalog_template": frame.id.to_string(), "product_template": frame.id.to_string(), "pages_template": "999", "shop_bar": false }),
    )
    .await;

    app.get("/shop/product/vase")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("page.blocks", 3)
        .satisfies("page.blocks.0.html", |html: String| {
            html.contains(r#"placeholder="Find a gift""#) && html.contains(r#"action="/shop""#)
        })
        .equals("page.blocks.1.id", "page")
        .satisfies("page.blocks.1.html", |html: String| {
            html.contains("shop-product") && html.contains("Hand thrown.") && !html.contains("shop-nav")
        });
    app.get("/shop?q=lamp")
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("page.blocks.0.html", |html: String| html.contains(r#"value="lamp""#))
        .satisfies("page.blocks.1.html", |html: String| {
            html.contains("Lamp") && !html.contains("Vase")
        });

    // A template that was never there, or was deleted since, leaves the standard layout.
    app.get("/shop/cart")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("page.blocks", Value::Null)
        .satisfies("page.html", |html: String| html.contains("Your cart is empty."));

    Ok(())
}

#[laravel::test]
async fn a_page_template_lays_out_the_catalog(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    manage(
        &app,
        &admin,
        "/categories",
        json!({ "name": "Shirts", "description": "Cotton and linen." }),
    )
    .await;
    manage(
        &app,
        &admin,
        "/products",
        json!({ "name": "Blue Shirt", "price": "25.00", "status": "active", "kind": "simple", "categories": ["1"] }),
    )
    .await;
    product(&app, &admin, "Mug", "9.00", 5).await;

    let layout = create!(Post::factory().template() {
        author: &admin,
        title: "Catalog layout",
        blocks: json!([
            { "id": "cols", "type": "columns", "columns": [
                { "id": "side", "blocks": [shop_block("cats", "categories", json!({ "title": "Browse", "style": "list" }))] },
                { "id": "main", "blocks": [
                    shop_block("intro", "catalog_intro", json!({ "title": true })),
                    shop_block("results", "catalog_products", json!({ "columns": "3" })),
                    shop_block("pager", "catalog_pagination", json!({})),
                ] },
            ] },
            shop_block("price", "product_price", json!({})),
        ]),
        show_footer: false,
    })
    .await?;
    manage(
        &app,
        &admin,
        "/appearance",
        json!({ "catalog_template": layout.id.to_string(), "shop_bar": false }),
    )
    .await;
    configure(&app, &admin, "shop", json!({ "products_per_page": 1 })).await;

    app.get("/shop/category/shirts")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("chrome.show_footer", false)
        // The template places the catalog itself, so the shop adds no page of its own.
        .has_count("page.blocks", 2)
        .satisfies("page.blocks.0.columns.0.blocks.0.html", |html: String| {
            html.contains("Browse")
                && html.contains(r#"<li class="shop-term shop-term-current"><a href="/shop/category/shirts""#)
        })
        .satisfies("page.blocks.0.columns.1.blocks.0.html", |html: String| {
            html.contains("Shirts</h2>") && html.contains("Cotton and linen.")
        })
        .satisfies("page.blocks.0.columns.1.blocks.1.html", |html: String| {
            html.contains("shop-grid-3") && html.contains("Blue Shirt") && !html.contains("Mug")
        })
        .equals("page.blocks.0.columns.1.blocks.2.html", "")
        .equals("page.blocks.1.html", "");

    app.get("/shop?page=2")
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("page.blocks.0.columns.1.blocks.1.html", |html: String| {
            html.contains("Blue Shirt")
        })
        .satisfies("page.blocks.0.columns.1.blocks.2.html", |html: String| {
            html.contains("Page 2 of 2") && html.contains("/shop?page=1")
        });

    Ok(())
}

#[laravel::test]
async fn the_shop_shows_its_own_menus_and_hides_the_sites_frame(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;
    let editor = User::factory().editor().create().await?;
    manage(&app, &admin, "/categories", json!({ "name": "Shirts" })).await;
    manage(&app, &admin, "/tags", json!({ "name": "Summer" })).await;

    // The menu builder offers the shop's front page, its categories and its tags.
    app.get("/admin/menus")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("plugin_links", 3)
        .equals("plugin_links.0.label", "Shop")
        .equals("plugin_links.0.links.0.url", "/shop")
        .equals("plugin_links.1.links.0.label", "Shirts")
        .equals("plugin_links.1.links.0.url", "/shop/category/shirts")
        .equals("plugin_links.2.links.0.url", "/shop/tag/summer");

    let menu = create!(Menu { name: "Shop menu" }).await?;
    create!(MenuItem {
        menu: &menu,
        label: "Shirts",
        url: "/shop/category/shirts"
    })
    .await?;

    app.post("/admin/x/shop/appearance")
        .acting_as(&editor)
        .json(json!({ "navigation_menu": menu.id.to_string() }))
        .await
        .assert_forbidden();
    manage(
        &app,
        &admin,
        "/appearance",
        json!({ "navigation_menu": menu.id.to_string(), "footer_menu": "999", "show_header": true, "show_navigation": true, "show_footer": false, "shop_bar": false }),
    )
    .await;

    app.get("/shop")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("chrome.show_header", true)
        .equals("chrome.show_footer", false)
        .equals("chrome.menus.primary.0.url", "/shop/category/shirts")
        .equals("chrome.menus.mobile.0.label", "Shirts")
        .missing("chrome.menus.footer")
        .satisfies("page.html", |html: String| !html.contains("shop-nav"));

    // The rest of the site keeps its own menus.
    app.get("/").await.assert_inertia().missing("chrome");

    Ok(())
}

#[laravel::test]
async fn product_pieces_show_an_example_to_editors_and_nothing_to_visitors(app: Application) -> laravel::Result<()> {
    let admin = open_shop(&app).await?;

    let preview = |block: &'static str, data: Value| {
        app.post("/admin/plugins/shop/preview")
            .acting_as(&admin)
            .json(json!({ "block": block, "data": data }))
    };

    preview("product_price", json!({}))
        .await
        .assert_ok()
        .assert_json_path_where("html", |html: String| html.contains("Add a product to the shop"));

    let vase = product(&app, &admin, "Vase", "80.00", 2).await;
    let mug = product(&app, &admin, "Mug", "9.00", 5).await;

    // With no page to take a product from, the editor sees the newest one.
    preview("product_price", json!({}))
        .await
        .assert_json_path_where("html", |html: String| html.contains("$9.00"));
    preview("catalog_products", json!({ "columns": "2" }))
        .await
        .assert_json_path_where("html", |html: String| {
            html.contains("shop-grid-2") && html.contains("Vase") && html.contains("Mug")
        });

    let post = create!(Post::factory().published() {
        author: &admin,
        slug: "our-vase",
        blocks: json!([
            shop_block("b1", "product_price", json!({})),
            shop_block("b2", "product_price", json!({ "product": vase["id"] })),
            shop_block("b3", "shop_menu", json!({})),
        ]),
    })
    .await?;

    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("post.blocks.0.html", "")
        .satisfies("post.blocks.1.html", |html: String| html.contains("$80.00"))
        .satisfies("post.blocks.2.html", |html: String| {
            html.contains(r#"href="/shop/cart""#) && !html.contains("My orders")
        });
    app.get(format!("/admin/posts/{}/preview", post.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("post.blocks.0.html", |html: String| html.contains("$9.00"));

    assert_eq!(mug["name"], "Mug");

    Ok(())
}
