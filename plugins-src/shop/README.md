# Shop

A store for FreyaCMS: a product catalog with categories and tags, stock in one or more warehouses, a cart
that survives between visits, checkout for guests and members, shipping zones, taxes, coupons, order
management, refunds, invoices, emails, product feeds and a sales dashboard. Its pages can be laid out with
the site's page templates and the shop's own blocks, with their own menus, header and footer.

It is a plugin (API 2). It needs the **database** and **mail** permissions, and serves the store under `/shop`.

- [Installing](#installing)
- [First setup](#first-setup)
- [What it adds](#what-it-adds)
- [Appearance](#appearance)
- [Who can do what](#who-can-do-what)
- [Products and stock](#products-and-stock)
- [Importing products](#importing-products)
- [Checkout, shipping, taxes and coupons](#checkout-shipping-taxes-and-coupons)
- [Orders](#orders)
- [Card data](#card-data)
- [API](#api)
- [Extending the shop](#extending-the-shop)
- [Limits](#limits)

## Installing

```bash
plugins-src/build.sh shop        # writes plugins-src/shop/dist/shop-1.3.0.zip
```

Upload the zip under **Plugins** in the admin and turn it on, or from the server:

```bash
./target/release/portfolio plugin:install plugins-src/shop/dist/shop-1.3.0.zip --enable
```

Turning it on creates its tables (`px_shop__products`, `px_shop__orders`, …) and its first stock location,
*Main warehouse*. Deleting the plugin drops the tables.

## First setup

1. **Plugins → Shop → Settings**: store name, currency, country, the address for new-order emails, and the
   payment methods you take.
2. **Shop → Shipping and taxes**: add a zone (the countries you deliver to) and at least one rate in it.
   Without a rate that matches the buyer's country, physical products can't be checked out.
3. **Shop → Products**: add products one by one, or [import them from a CSV file](#importing-products).
   Only *Active* ones are on sale.
4. **Menus**: under *Add from content*, pick the shop's front page, its categories or its tags to link
   them from a menu.
5. Optionally, **Shop → Appearance**: [lay the shop's pages out your own way](#appearance).

## What it adds

| Where | What |
| --- | --- |
| `/shop` | Catalog with search, sorting, categories and tags |
| `/shop/product/<slug>` | Product page, with Open Graph tags and `Product` structured data |
| `/shop/cart`, `/shop/checkout` | Cart and checkout |
| `/shop/order/<token>` | The buyer's order page: status, tracking, downloads, invoice |
| `/shop/account` | A signed-in customer's orders |
| `/shop/feed/google.xml`, `/shop/feed/meta.csv` | Product feeds for Google Merchant Center and Meta |
| `/sitemap.xml` | Products and categories are added to the site's sitemap |
| Admin → Shop | Dashboard, Orders, Products, Coupons, Shipping and taxes (zones, rates, taxes, locations, inventory, abandoned carts), Appearance |
| Admin → Menus | The shop's front page, cart and orders page, and every category and tag, under *Add from content* |
| Editor blocks | **Product** (a full product view inside a post), **Buy button**, **Product grid**, and [17 more](#the-shops-blocks) for navigation and for laying out the catalog and the product page |

The blocks are drawn on every visit, so a post always shows today's price and stock. A blog post with a
Product block works as a product page.

## Appearance

Out of the box the shop's pages use the site's header, navigation and footer, with the shop's own bar
(*Shop, My orders, Cart*) on top. **Shop → Appearance** (for `manage_shop`) changes that:

| Setting | Does |
| --- | --- |
| **Page layout** | A page template for the catalog (with categories and tags), one for product pages, and one for the cart, checkout, orders and account |
| **Menus** | A navigation menu and a footer menu shown in place of the site's on every page of the shop |
| **Header, navigation and footer** | Hides the site's header, navigation or footer, or the shop's bar, on pages without a template |

### Laying out a page

1. Under **Pages**, create a page and turn on *Use this page as a template*.
2. Add blocks to it: the shop's, and any of the site's (columns, images, text, HTML).
3. In the page's layout, choose its width and whether the header, the navigation, the footer and the title show.
4. Choose it under **Shop → Appearance**.

Where the shop's own page goes depends on what the template holds:

- **With no catalog or product pieces**, the shop's standard page goes where the template's *Content* block
  is (or after the last block). Use this for a different header and footer around the shop, a banner above
  the catalog, or a sidebar of categories next to it.
- **With catalog pieces** (on the catalog template) or **product pieces** (on the product template), the
  template places the page itself and the standard one is left out. Put the gallery in one column and the
  name, price and *Add to cart* in the other, move the description above the fold, or drop what you don't
  want.

Messages to the buyer ("Added to your cart") always show. A template that is deleted or stops being one
falls back to the standard layout.

### The shop's blocks

| Block | Shows |
| --- | --- |
| **Shop menu** | Links to the catalog, the categories (when turned on), *My orders* and the cart with its count. A template that has one doesn't get the shop's bar. |
| **Product search** | A search box that opens the catalog |
| **Product categories**, **Product tags** | Every category or tag, as chips or as a list, with the current one marked |
| **Shop breadcrumbs** | *Shop › Category › Product* |
| **Catalog introduction** | The catalog's title, or the category's or tag's name and description |
| **Catalog search and sorting** | The search box and the *Sort by* choice |
| **Catalog products** | The products of the page being viewed, in 2, 3 or 4 columns |
| **Catalog pagination** | *Previous* and *Next* |
| **Product pictures**, **Product name**, **Product price**, **Product summary**, **Add to cart**, **Product description**, **Product details** | The pieces of a product page. *Product details* lists the SKU, categories and tags. |
| **Related products** | Other products from the same categories |
| **Product**, **Buy button**, **Product grid** | A chosen product or a set of them, anywhere on the site |

The product pieces show the product of the page being viewed. Choose a product in the block to show that
one instead, which makes them usable on any page or post. In the editor they show an example: the newest
product, or the first page of the catalog.

## Who can do what

| Capability | Lets a user | Site roles that have it |
| --- | --- | --- |
| `view_reports` | Open the dashboard | Administrator |
| `manage_orders` | See and change orders, refund, abandoned carts | Administrator |
| `manage_catalog` | Products, categories, tags, inventory | Administrator, Editor |
| `manage_shop` | Coupons, shipping, taxes, locations, appearance | Administrator |

Give other users one of the shop's roles under **Users → Edit**:

| Role | Capabilities |
| --- | --- |
| Shop manager | All four |
| Order manager | `view_reports`, `manage_orders` |
| Catalog editor | `manage_catalog` |

## Products and stock

- **Simple**, **variable** (options like size, each variant with its own SKU, barcode, price and stock) and
  **digital** (a download link that unlocks when the order is paid).
- A regular price and an optional sale price, with optional start and end dates.
- A main image and a gallery from the media library.
- Stock is counted per location. The first location, *Main warehouse*, is created for you; add more under
  **Locations**, and mark the ones customers can collect from.
- Stock is taken when the order is placed (default) or when it is paid (`stock_deduction`). Canceling or
  refunding with restock puts it back. Every change is written to the inventory history.
- When a product falls to the low-stock threshold, the store's address gets an email and `shop.stock.low` is announced.

**Overselling.** Each request runs in one database transaction. Stock is taken with a guarded update
(`stock = stock - n WHERE stock >= n`), so when two buyers go for the last unit, one order is stored and the
other is rolled back whole and sent back to the cart. This holds when stock is taken as the order is
placed. With `stock_deduction = on_payment`, two unpaid orders can both be waiting for the same unit.

## Importing products

**Shop → Products → Import** takes a CSV file with one row per product or variant, and the column names in
the first row. *Download a template* on that screen gives a file to start from.

```csv
sku,parent_sku,name,price,sale_price,status,stock,categories
MUG-01,,Coffee mug,12.50,,active,40,Kitchen | Gifts
SHIRT-01,,Linen shirt,49.00,39.00,active,,Shirts
SHIRT-01-M,SHIRT-01,M,,,,12,
SHIRT-01-L,SHIRT-01,L,52.00,,,8,
```

- **`sku` decides everything.** A SKU the shop already has is updated, a new one is added. With *Update
  products the shop already has* turned off, existing ones are left alone.
- **Only the columns in the file change.** A file with just `sku` and `price` updates prices, and one with
  `sku` and `stock` is a stock count. In a column that is there, an empty cell clears optional values (a
  sale price, a summary, the categories) and leaves the required ones (name, price, status, stock) as they are.
- **Variants** are rows with `parent_sku`. Their product becomes one with options, and its stock is the sum
  of theirs. Variants that aren't in the file are not removed.
- **Categories and tags** are names separated by `|`. Missing ones are created.
- **Stock** is what is at the main location. Changes are written to the inventory history.
- **New products are drafts** unless `status` says `active`.
- The other columns are `kind`, `tags`, `summary`, `description`, `barcode`, `weight`, `image`, `gallery`,
  `featured`, `tax_class`, `low_stock_threshold`, `download_url`, `options` and `slug`. The import screen
  explains each. Unknown columns are ignored.

The file is checked whole before anything is written. If any row has a mistake, nothing is imported and the
screen lists the lines to fix, so the same file can be imported again once corrected.

Files from Excel and Google Sheets work as they are: commas, semicolons or tabs between values, quoted
values, and prices written `12.50` or `12,50`. Save as *CSV UTF-8*. A file holds up to 500 rows and 1 MB;
split a larger catalog into several files. Finishing an import announces `shop.catalog.imported`.

## Checkout, shipping, taxes and coupons

- The cart is tied to the visitor's browser (a cookie kept for years) and to the account when signed in.
- One page or two steps (`checkout_style`). Guest checkout can be turned off.
- Addresses are checked per country: required region and postal code formats for the common ones.
- **Shipping rates** belong to a zone: flat, free over a minimum, or by weight. Locations marked for pickup
  appear as *Collect in store*. Courier plugins can add live rates.
- **Taxes** are rates by country and region (most specific wins), applied to the delivery address or the
  store's. Prices can include tax.
- **Coupons**: percent, fixed amount, buy X get Y, free shipping; with a minimum spend, a usage limit and an expiry.
- **Payment**: bank transfer and cash on delivery are built in. Gateways are added by other plugins.
- **Abandoned carts**: a cart with an email address left for `abandoned_cart_hours` gets one reminder with a
  link that brings the cart back on any device.

## Orders

`pending → paid → processing → shipped → delivered`, plus `canceled` and `refunded`. The buyer gets an email
at each step, and the shop announces an event. Unpaid orders are canceled after `cancel_unpaid_after_hours`.

From an order's screen: mark it paid, move it on (with carrier and tracking number), refund all or part
(optionally restocking items), add a note, ask a courier plugin for a label, and open the invoice. Orders
export to CSV.

## Card data

The shop never asks for, receives or stores card numbers. Its tables have no column for them. A gateway
plugin answers `shop.payment_start` with a URL on the provider's own pages, the buyer pays there, and the
shop learns the outcome from the return URL (`shop.payment_status`) or the provider's webhook
(`shop.payment_webhook`). It keeps only the provider's payment reference.

## API

Under `/api/x/shop`. Amounts are integers in the currency's minor unit (`1999` is 19.99).

| Request | Answers |
| --- | --- |
| `GET /products?page=&per_page=&category=&q=` | Active products |
| `GET /products/{id}` | One product with its variants |
| `GET /categories` | Categories |
| `GET /orders?status=&updated_since=` 🔑 | Orders, newest first |
| `GET /orders/{number}` 🔑 | One order with its items |
| `POST /orders/{number}` 🔑 | `{"paid": true, "reference": "…"}` and/or `{"status": "shipped", "carrier": "…", "tracking_number": "…"}` |
| `PUT /stock` 🔑 | `{"sku": "TSHIRT-M", "quantity": 12, "location": "main"}` |
| `POST /webhooks/{method}` | A payment provider's callback, handed to the gateway plugin for `method` |

🔑 needs `Authorization: Bearer <api_key>`, the key from the plugin's settings (16 characters or more). With
no key set, these answer `401` to everyone.

## Extending the shop

Other plugins and outside systems build on the shop in three ways.

**Events.** Announced as `shop.<name>`. A plugin listens with `hooks.events = ["shop.order.paid"]`. An outside
system listens with a webhook (**Admin → Webhooks**), signed with HMAC-SHA256.

| Event | Payload |
| --- | --- |
| `order.created`, `order.paid`, `order.shipped`, `order.delivered`, `order.canceled`, `order.refunded` | The order, as the API returns it |
| `order.status_changed` | The order, after every change of status |
| `product.saved` | The product, as the API returns it |
| `catalog.imported` | `products_added`, `products_updated`, `variants_added`, `variants_updated`, `skipped` |
| `stock.low` | `product_id`, `variant_id`, `name`, `sku`, `stock`, `threshold` |
| `cart.abandoned` | `cart_id`, `email`, `items`, `subtotal`, `recover_url` |

**Filters.** A plugin lists them under `hooks.filters` and answers in `on_filter`, returning the value changed.

| Filter | The value it receives | What to change |
| --- | --- | --- |
| `shop.payment_methods` | `methods`, `total`, `currency`, `country` | Push `{ "id", "label", "hint" }` onto `methods` |
| `shop.payment_start` | `method`, `order`, `return_url`, `cancel_url`, `webhook_url` | Set `redirect` (the provider's page), `reference`, or `paid` |
| `shop.payment_status` | `method`, `order` (number), `reference`, `total`, `currency`, `query` | Set `status` to `paid` or `failed`, and `reference` |
| `shop.payment_webhook` | `method`, `body`, `headers`, `query` | After checking the signature: `handled: true`, `order`, `status`, `reference` |
| `shop.payment_refund` | `method`, `order`, `reference`, `amount`, `currency` | Set `refunded: true` and `reference`, or `error` |
| `shop.shipping_rates` | `rates`, `destination`, `origin`, `weight`, `subtotal`, `currency`, `items` | Push `{ "id", "label", "amount", "hint" }` onto `rates` |
| `shop.shipping_label` | `order`, `origin` | Set `carrier`, `tracking_number`, `tracking_url` |
| `shop.checkout_validate` | `errors`, `input`, `total` | Add a message per field to `errors` to stop the checkout |

Every filter also carries the answering plugin's own `settings`. Answer only for your own `method`.

**API.** An ERP reads orders and writes stock through the API above.

`plugins-src/demopay/` is a small plugin that answers all eight filters. Start from it for a real gateway, a
courier, or an electronic invoice issuer.

## Limits

- The storefront and emails are in English.
- The shop's 20 blocks are all a plugin may declare. The templates are the site's: the shop chooses among them, it doesn't store its own.
- No real gateway or courier is bundled. Bank transfer and cash on delivery work alone; cards need a gateway plugin.
- Payment is by redirect to the provider. A provider's embedded card field needs a gateway plugin with the `scripts` permission.
- One currency per store.
- Products import from CSV, up to 500 rows per file. There is no product export yet, and sale dates can't be imported.
- The dashboard's best sellers are counted over the latest 1,000 paid orders in the period.
