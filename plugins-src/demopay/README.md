# Demo Pay

An example of a plugin that extends the [Shop](../shop/README.md): a pretend card gateway and a pretend
courier. It shows every extension point the shop offers, in about 150 lines.

**It takes no real money and checks nothing with a real provider. Never turn it on in a live store:** its
"provider" approves any order whose return URL says `?demo=approved`.

## What it answers

| Filter | What Demo Pay does |
| --- | --- |
| `shop.payment_methods` | Adds the method `demopay` to the checkout, labelled by the `label` setting |
| `shop.payment_start` | Sends the buyer to the "provider": here, straight back to the order's return URL |
| `shop.payment_status` | Reads `?demo=approved` or `?demo=declined` on the return URL |
| `shop.payment_webhook` | Accepts `{ "order", "status", "reference" }` when the `x-demo-signature` header equals the `webhook_secret` setting |
| `shop.payment_refund` | Approves refunds with the reference `DEMO-REFUND-<order>` |
| `shop.shipping_rates` | Adds a *Demo Express* rate (`express` setting) |
| `shop.shipping_label` | Returns a made-up tracking number |
| `shop.checkout_validate` | Requires a tax ID at checkout when `require_tax_id` is on |

It also listens for `shop.order.paid` and remembers the last paid order in its key/value store, the way an
ERP connector would push the order somewhere.

## Writing a real gateway from it

1. In `shop.payment_start`, create the payment with the provider's API (`permissions.http` lists its host)
   and set `redirect` to the provider's hosted payment page. Pass `return_url` and `webhook_url` along.
2. In `shop.payment_status` and `shop.payment_webhook`, ask the provider or verify its signature before
   answering `paid`. Never trust the query string or the body alone.
3. Keep card fields on the provider's pages. The shop and the site never see card data.

Build it with `plugins-src/build.sh demopay`.
