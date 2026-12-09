# Plugins

Plugins add block types, pages, admin screens and behaviour to FreyaCMS without rebuilding it. A plugin is a
WebAssembly module (`plugin.wasm`) plus a manifest (`plugin.toml`). FreyaCMS runs it with
[Extism](https://extism.org) in a sandbox: capped memory and time, no file system, no access to the site's
own tables, and network access only to hosts an administrator approved.

A small plugin adds a block (`plugins-src/callout/`). A large one adds a whole feature: `plugins-src/shop/`
is a store with its own tables, pages, admin screens, roles and API, and `plugins-src/demopay/` extends it.

A plugin can also change how things look without running anything: `plugins-src/aurora/` adds two themes
and the fonts they use, and `plugins-src/fontawesome/` redraws the admin's icons. Those have no
`plugin.wasm` at all. See [Themes, fonts and icons](#themes-fonts-and-icons-api-3).

- [Managing plugins](#managing-plugins)
- [What a plugin can do](#what-a-plugin-can-do)
- [Writing a plugin](#writing-a-plugin)
- [The manifest](#the-manifest)
- [Hooks](#hooks)
- [Host functions](#host-functions)
- [Larger plugins (API 2)](#larger-plugins-api-2)
- [Themes, fonts and icons (API 3)](#themes-fonts-and-icons-api-3)
- [Webhooks and the REST API](#webhooks-and-the-rest-api)
- [Packaging and publishing](#packaging-and-publishing)
- [How it is built](#how-it-is-built)

## Managing plugins

Administrators manage plugins under **Plugins** in the admin sidebar.

| Action | What happens |
| --- | --- |
| Install | Upload a `.zip` or `.tar.gz`, or enter a GitHub repository. The package is validated, then installed turned off. |
| Turn on | Approves the permissions shown on the plugin's card and enables it. |
| Turn off | Stops the plugin from running. Blocks it rendered stay on the site as they were last saved. |
| Update | Upload a higher version, or check GitHub again. New permissions turn the plugin off until approved. |
| Go back | Restores the version the last update replaced. One step is kept. |
| Delete | Removes the plugin's files and stored data. Its blocks keep their last HTML and show as unavailable in the editor. |

A plugin can also be dropped into the `plugins/` folder on the server as `plugins/<slug>/`. It appears in
the list turned off the next time the Plugins screen is opened.

Packages of themes, fonts and icons can be installed from **Themes** as well, with the same upload or
GitHub form. Installed there, a package that runs no code and asks for no permission is turned on at once.
It is still a plugin: it is listed, updated, rolled back and deleted under Plugins.

**From the command line.** `plugin:install` installs or updates a plugin without opening the admin, which
suits deploy scripts and servers you reach over SSH. It runs the same validation as the Plugins screen.

```bash
./target/release/portfolio plugin:install plugins-src/callout/dist/callout-1.0.0.zip   # an archive on the server
./target/release/portfolio plugin:install owner/name                                   # latest GitHub release
./target/release/portfolio plugin:install owner/name --tag v1.2.0 --enable             # a tag, turned on
```

| Argument | Meaning |
| --- | --- |
| `source` | A `.zip` or `.tar.gz` file on the server, or a GitHub repository as `owner/name` or its URL. |
| `--tag` | The GitHub release or tag to install instead of the latest release. |
| `--enable` | Turn the plugin on, approving every permission its manifest asks for. The command lists what it approved. |

Without `--enable` a new plugin is left turned off, as in the admin. Running the command for a plugin that is
already installed updates it when the version is higher and fails otherwise. It exits with `1` and the
reason when the package is refused, and nothing is installed.

**Installing from GitHub** downloads the latest release (or the tag you name) of a public repository. If the
release has a `.zip` or `.tar.gz` asset, that is the package. Otherwise FreyaCMS reads `plugin.toml`,
`plugin.wasm` and the optional files from the root of the repository at that tag, so the built
`plugin.wasm` must be committed. FreyaCMS never compiles plugins. Font files are read from the
repository's `fonts/` folder, which must hold exactly the fonts the manifest lists.

**Validation.** Nothing is written to `plugins/` until the whole package passes:

1. The archive is at most 24 MB, has no absolute paths, `..` segments or links, and (for uploads and
   release assets) contains only `plugin.toml`, `plugin.wasm`, `icon.svg`, `icons.svg`, `style.css`,
   `script.js`, `README.md`, `LICENSE` and a `fonts/` folder of font files.
2. The manifest parses, targets a supported `api` version, and declares only known field kinds and events.
   Theme colors, sizes and weights are within their ranges.
3. `plugin.wasm` compiles and exports every hook the manifest declares. It is not run. A plugin whose
   manifest declares nothing that runs needs no `plugin.wasm`.
4. `style.css` only contains plain rules and `@media` blocks, and is rewritten so every selector is scoped
   to `.plugin-<slug>`.
5. `fonts/` holds exactly the files the manifest lists, and each one starts like the kind of font its
   extension says.
6. `icons.svg` is rebuilt from scratch, keeping only the symbols the manifest maps and only shapes and
   the attributes that draw them. A sprite containing anything else (scripts, links, images, styles,
   references to other files) is refused.

Files are staged in `plugins/_staging/<random>/` and that folder is removed whether the install succeeds or
fails. A scheduled task clears any staging folder older than an hour, in case the server stopped mid-install.

The folder is `plugins/` by default. Set `PLUGINS_ROOT` to move it, and make sure the web server can write to it.

## What a plugin can do

| Capability | How | Needs approval |
| --- | --- | --- |
| Add block types to the editor | `[[blocks]]` in the manifest and a `render_block` export | No |
| Check or change a post before it is saved | `post_saving` hook | Shown on the plugin's card |
| React to published posts, new comments and uploads | `on_event` hook, run from the queue | Shown on the plugin's card |
| Offer a settings form | `[[settings]]` in the manifest | No |
| Call an external API | `permissions.http` lists the allowed hosts | Yes |
| Remember data between calls | `permissions.storage` and the `kv_get` / `kv_set` host functions | Yes |
| Keep its own database tables | `[[tables]]` and `permissions.database` | Yes |
| Serve pages, admin screens and an API | `[[routes]]` and a `handle_request` export | Shown on the plugin's card |
| Add roles and capabilities | `[[capabilities]]` and `[[roles]]` | No |
| Send email | `permissions.mail` | Yes |
| Announce events, and let other plugins change its values | `emits` and `filter.apply` | No |
| Run on a schedule | `hooks.schedule` | Shown on the plugin's card |
| Seed and migrate its own data | `hooks.upgrade` and an `on_upgrade` export | Shown on the plugin's card |
| Lay its pages out with page templates, and choose their menus | `template`, `blocks` and `menus` in a page answer | No |
| Offer its pages to the menu builder | `hooks.menu_links` and a `menu_links` export | Shown on the plugin's card |
| Run its own JavaScript for visitors | `script.js` and `permissions.scripts` | Yes |
| Add themes to the site | `[[themes]]` | No |
| Add fonts any theme can use | `[[fonts]]` and the `fonts/` folder | No |
| Redraw the admin's icons | `[icons]` and `icons.svg` | No |
| Give its admin menu entries an icon | `icon` on `[[admin_menu]]` | No |

The ten before these need `api = 2`, and are described under [Larger plugins](#larger-plugins-api-2).
The last four need `api = 3`: see [Themes, fonts and icons](#themes-fonts-and-icons-api-3).

A plugin never runs JavaScript in the admin, and runs it on the site only with the `scripts` permission.
Block HTML is sanitized with the same rules as the built-in HTML block, plus classes that start with the
plugin's slug (`callout-box`) and a short list of inline styles.

## Writing a plugin

Plugins can be written in any language with an [Extism PDK](https://extism.org/docs/concepts/pdk): Rust, Go,
JavaScript, C#, Zig and others. The example in `plugins-src/callout/` is Rust:

```rust
use extism_pdk::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct RenderInput {
    data: Callout,
}

#[derive(Deserialize)]
struct Callout {
    title: String,
    body: String,
}

#[derive(Serialize)]
struct Rendered {
    html: String,
}

#[plugin_fn]
pub fn render_block(Json(input): Json<RenderInput>) -> FnResult<Json<Rendered>> {
    let html = format!(
        r#"<div class="callout-box"><strong>{}</strong>{}</div>"#,
        input.data.title, input.data.body
    );

    Ok(Json(Rendered { html }))
}
```

Build and package it:

```bash
rustup target add wasm32-unknown-unknown   # once
plugins-src/build.sh callout               # writes plugins-src/callout/dist/callout-1.0.0.zip
plugins-src/build.sh callout --install     # also copies it into plugins/ for local development
```

A packaged copy of the example is committed at `plugins-src/callout/dist/`, so it can be uploaded without
building anything.

## The manifest

```toml
slug = "pricing-table"          # 2-64 lowercase letters, digits or dashes; also the folder name
name = "Pricing table"
version = "1.2.0"               # semantic version; updates must be higher
author = "Jane Doe"
description = "Plans side by side."
api = 1                         # the plugin API version this plugin targets: 1, 2 for larger plugins, 3 for looks

[permissions]
http = ["api.example.com"]      # bare host names the plugin may call
storage = true                  # a key/value store only this plugin sees

[hooks]
post_saving = true
settings_saved = true
events = ["post.published", "comment.created", "media.uploaded"]

[[blocks]]
type = "pricing_table"          # snake_case, unique within the plugin
label = "Pricing table"
hint = "Plans side by side"
fields = [
  { name = "heading", kind = "text", label = "Heading" },
  { name = "plans", kind = "list", label = "Plans", fields = [
      { name = "name", kind = "text" },
      { name = "price", kind = "text" },
      { name = "cta_url", kind = "url" } ] },
  { name = "highlight", kind = "select", options = ["none", "first", "last"] },
]

[[settings]]
name = "currency"
kind = "select"
options = ["USD", "EUR", "CLP"]
```

Field kinds, and the JSON value the plugin receives for each:

| Kind | Editor control | Value |
| --- | --- | --- |
| `text`, `textarea` | Text input | String |
| `rich_text` | The paragraph toolbar | Sanitized HTML string |
| `url` | URL input | `http(s)`, `mailto:` or site-relative URL, otherwise `""` |
| `image` | Media library picker | `{ "media_id": 3, "url": "/storage/...", "alt": "" }` |
| `select` | Dropdown of `options` | One of the options |
| `toggle` | Checkbox | Boolean |
| `number` | Number input | Number |
| `color` | Color picker | `#rrggbb` or `""` |
| `list` | Repeatable group of `fields` | Array of objects, at most 50. Lists can't nest. |

Every field also accepts `label`, `help` and `default`. Data is cleaned against these declarations before the
plugin sees it, so unknown keys never arrive.

## Hooks

Each hook is an export that takes JSON and returns JSON.

### `render_block`

Runs when a post or page with the block is saved, and for the editor's live preview. Limit: 250 ms.

```json
{ "block": "pricing_table", "data": { "heading": "Plans" }, "settings": { "currency": "USD" },
  "plugin": { "slug": "pricing-table", "version": "1.2.0" } }
```

Return `{ "html": "<div class=\"pricing-table-grid\">…</div>" }`. The HTML is stored in the block, so
visitors are served without running the plugin. If the call fails or times out, the block keeps the HTML
it had.

A [dynamic block](#larger-plugins-api-2) is drawn on every visit instead, and its input carries
`"live": true` when a visitor is looking at it and `"live": false` in the editor and in previews. A block
that depends on the page around it (the product being viewed, say) can draw an example when it isn't live.

### `post_saving`

Runs before a post or page is stored. Limit: 1 s.

```json
{ "post": { "kind": "post", "title": "Hello", "status": "published" }, "blocks": [ … ], "settings": { … } }
```

Return `{}` to accept, `{ "error": "Posts need a featured quote." }` to stop the save with that message, or
`{ "blocks": [ … ] }` to replace the content. Replaced blocks are sanitized again.

### `on_event`

Runs from the queue, retried twice. Limit: 5 s. Returns nothing.

| Event | Payload |
| --- | --- |
| `post.published` | `id`, `kind`, `title`, `slug`, `excerpt`, `url` |
| `comment.created` | `id`, `post_id`, `post_title`, `author_name`, `body`, `status` (never the email or IP address) |
| `media.uploaded` | `id`, `kind`, `mime_type`, `file_name`, `url` |

```json
{ "event": "post.published", "payload": { "id": 12, "title": "Hello", "url": "https://…" }, "settings": { … } }
```

### `settings_saved`

Runs when an administrator saves the plugin's settings: `{ "settings": { … } }`. Return `{}` to accept or
`{ "error": "…" }` to refuse.

## Host functions

Imported from the `extism:host/user` namespace. Both fail unless `permissions.storage` was approved.

| Function | Use |
| --- | --- |
| `kv_get(key) -> value` | Read a stored string, `""` when missing |
| `kv_set(key, value)` | Store a string (up to 64 KB, 1,000 keys). An empty value deletes the key. |

```rust
#[host_fn]
extern "ExtismHost" {
    fn kv_get(key: String) -> String;
    fn kv_set(key: String, value: String);
}
```

HTTP requests use the PDK's own `http::request`, and only reach hosts listed in `permissions.http`.

## Larger plugins (API 2)

With `api = 2` a plugin can own data, answer requests and work with other plugins. Everything is still
declared in the manifest, checked at install time, and approved by an administrator.

```toml
api = 2
mount = "shop"                    # the plugin's public pages live under /shop
emits = ["order.paid"]            # events it announces, seen by others as shop.order.paid

[permissions]
database = true
mail = true

[hooks]
schedule = ["hourly", "daily"]    # runs the on_schedule export
sitemap = true                    # runs the sitemap export
menu_links = true                 # runs the menu_links export for the menu builder
upgrade = true                    # runs the on_upgrade export when turned on and after each update
events = ["post.published"]       # the site's events, or another plugin's: "shop.order.paid"
filters = ["shop.payment_methods"]  # another plugin's filters this one answers, in on_filter

[[tables]]
name = "products"                 # created as px_shop__products, with id, created_at and updated_at
columns = [
    { name = "name", type = "string" },
    { name = "price", type = "integer" },
    { name = "details", type = "json", nullable = true },
]
unique = [["name"]]
indexes = [["price"]]

[[capabilities]]
name = "manage_catalog"
label = "Manage products"
roles = ["editor"]                # site roles that have it; administrators always do

[[roles]]
name = "catalog_editor"           # given to users under Users → Edit, stored as shop:catalog_editor
label = "Catalog editor"
capabilities = ["manage_catalog"]

[[admin_menu]]
label = "Products"
path = "/products"
capability = "manage_catalog"

[[routes]]
name = "product"
area = "site"                     # /shop/product/{slug}
path = "/product/{slug}"

[[routes]]
name = "products.update"
area = "admin"                    # /admin/x/shop/products/{id}
method = "POST"
path = "/products/{id}"
capability = "manage_catalog"

[[routes]]
name = "api.products"
area = "api"                      # /api/x/shop/products
path = "/products"

[[blocks]]
type = "product"
label = "Product"
dynamic = true                    # rendered for every visitor instead of once on save (limit: 500 ms)
fields = [{ name = "product", kind = "reference", table = "products", display = "name" }]
```

### Tables

Column types are `string` (up to 255 characters, the only text that can be indexed), `text`, `integer`,
`boolean` and `json`. Money is an integer in the minor unit. Timestamps are integers (Unix seconds).

Turning the plugin on creates the tables. An update adds new tables, columns and indexes, and never drops or
retypes anything. Deleting the plugin drops them.

### Seeding and migrating data

There are no migration files. The manifest says what the tables look like, and the `on_upgrade` export
(`hooks.upgrade = true`) moves the data: it seeds a new install and converts what an older version stored.
It runs after the tables are in place, with:

```json
{ "from": "1.0.0", "to": "1.1.0", "settings": { }, "plugin": { "slug": "shop", "version": "1.1.0" } }
```

| When | `from` |
| --- | --- |
| The plugin is turned on for the first time | `null` |
| An enabled plugin is updated to a higher version | The version its data was last prepared for |
| A plugin updated while turned off is turned on | The same, so versions skipped in between are covered by one call |
| Going back to the earlier version | Not called. The data stays as the newer version left it. |

```rust
#[plugin_fn]
pub fn on_upgrade(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    match input["from"].as_str() {
        None => seed_defaults()?,              // a first install
        Some("1.0.0") => split_full_names()?,  // what 1.0.0 stored, in the shape 1.1.0 reads
        Some(_) => {}
    }

    Ok(Json(json!({})))
}
```

The step runs once per version, in one transaction, with a limit of 60 s and 5,000 host operations. If it
fails, times out or returns `{ "error": "…" }`, nothing it wrote is kept and the plugin is turned off with
that message. Turning it on runs the step again, so write every step to be safe to repeat. Prefer one
`db.update` over many rows to a loop over each row.

### Requests

One export, `handle_request`, answers every route. Limit: 10 s. It receives:

```json
{ "route": "product", "area": "site", "method": "GET", "path": "/product/blue-shirt",
  "params": { "slug": "blue-shirt" }, "query": { "size": "m" }, "input": { },
  "user": { "id": 3, "name": "Ada", "email": "…", "role": "editor", "capabilities": ["manage_catalog"] },
  "visitor": "k3j…", "session": { }, "settings": { }, "locale": "en",
  "plugin": { "slug": "shop", "version": "1.0.0", "site": "/shop", "admin": "/admin/x/shop", "api": "/api/x/shop" } }
```

| Area | URL | Who reaches it | Extra input |
| --- | --- | --- | --- |
| `site` | `/<mount>/…`, GET or POST | Everyone, or signed-in users with `auth = true`. POST is protected against request forgery. | `visitor` (a stable id for this browser), `session` |
| `admin` | `/admin/x/<slug>/…` | Signed-in users holding the route's `capability` | `session` |
| `api` | `/api/x/<slug>/…` | Anyone: the plugin checks its own keys | `body`, `bearer`, `headers`, `ip`. No session. |

A site route at `/` is served at `/<mount>`. A path that matches no route is a 404, and the wrong method a 405.

What the plugin returns decides the response:

| Return | Response |
| --- | --- |
| `{ "page": { "title", "html", "description", "image", "schema", "canonical", "noindex", "width" } }` | A page in the site's theme (site routes). It can also choose its [template, menus and frame](#page-templates-menus-and-the-sites-frame). |
| `{ "admin": { "title", "view": [ … ] } }` | An admin screen (admin routes) |
| `{ "redirect": "/shop/cart" }` | A redirect, to a path on this site or an `https://` address |
| `{ "json": { … } }` | JSON |
| `{ "body": "…", "content_type": "text/csv", "download": "orders.csv" }` | A text file |
| `{ "errors": { "email": "Enter an email." } }` | Validation errors, shown on the form that was submitted |

Any of them can add `"status"`, `"flash"` (a message shown once), `"session"` (replaces the plugin's
session bag, up to 8 KB) and `"rollback": true`.

**Site pages** are HTML, sanitized like a block but allowing forms: `form`, `input`, `select`, `textarea`
and `button`, with actions inside the plugin's own mount. `data-autosubmit` on a field submits its form when
it changes, and `data-confirm="Sure?"` asks first. Forms are submitted without a full page load.

#### Page templates, menus and the site's frame

A site page can sit inside one of the site's page templates (a page marked *Use this page as a template*), show other menus than
the site's, and hide the header, the navigation or the footer. All of it goes in the `page` answer, and
all of it is optional:

| Key | Does |
| --- | --- |
| `template` | The id of a page template. Its blocks are drawn around the page, and `html` takes the place of its Content block (or follows the last block when there is none). An empty `html` adds nothing. |
| `blocks` | `{ "<block id>": "<html>" }`: the plugin's own blocks in that template, as it drew them for this request. The ones it leaves out are drawn through `render_block`, like any dynamic block. |
| `menus` | `{ "primary": 4, "mobile": 4, "footer": 7 }`: menu ids to show in place of the site's on this page. Unknown ids are ignored. |
| `show_header`, `show_navigation`, `show_footer`, `show_title` | `false` hides that part |
| `width` | `narrow`, `wide` or `full` |

What the answer says wins, then what the template is set to, then the site's usual frame (everything
shown, `wide`).

Drawing its own blocks in the same call is what lets a block know the page it is on: the shop's *Product
price* block shows the price of the product being viewed. Three host operations give the plugin what it
needs: `templates.list` and `menus.list` to let an administrator choose, and `templates.blocks` to read
the plugin's blocks in the chosen template.

```rust
let mut page = json!({ "title": product["name"], "html": "", "template": template_id });

for block in host::template_blocks(template_id).unwrap_or_default() {
    let html = render(&scene, block["block"].as_str().unwrap_or(""), &block["data"])?;
    page["blocks"][block["id"].as_str().unwrap_or("")] = json!(html);
}
```

`plugins-src/shop/src/storefront.rs` (`Store::frame`) and `appearance.rs` do this in full.

**Admin screens** are data, not markup. The admin draws them with its own components, so plugin screens look
and behave like the rest of the admin. A screen is `{ title, subtitle, back, tabs, actions, view }`, where
`view` is a list of components:

| Component | Shows |
| --- | --- |
| `notice` | A message: `tone`, `title`, `text` |
| `stats` | Figures: `items` of `{ label, value, hint, tone, href }` |
| `chart` | Bars or a line: `points` of `{ label, value, display }` |
| `table` | `columns`, `rows` of `{ id, cells, actions }`, with `filters`, `pagination` and `empty` |
| `form` | `action`, `fields`, `values`, `submit`. Field kinds: `text`, `textarea`, `number`, `money`, `email`, `url`, `date`, `datetime`, `select`, `checkboxes`, `toggle`, `image`, `images`, `file`, `hidden`, `heading`, `rows` |
| `details` | Label and value pairs |
| `actions` | Buttons: links, or posts with `action`, `method`, `data` and `confirm` |
| `columns`, `card` | Layout around other components |
| `html` | Sanitized markup, for what the others can't show |

A `file` field (`accept`, `max_kb`) reads a text file in the browser and sends its contents as the field's
value, which is how the shop takes a CSV. `plugins-src/shop/src/admin/ui.rs` has a small builder for each
component.

### Host operations

API 2 adds one host function, `host_call(request) -> answer`, that carries every operation as JSON and
answers `{ "ok": … }` or `{ "error": "…" }`.

| `op` | Request | Needs |
| --- | --- | --- |
| `db.select` | `table`, `where`, `order`, `limit` (up to 1,000 rows), `offset` | `database` |
| `db.aggregate` | `table`, `where`, `select` of `{ fn: count \| count_distinct \| sum \| min \| max, column, as }`, `group` | `database` |
| `db.insert` | `table`, `values`, and `on_conflict: "ignore"` to skip duplicates | `database` |
| `db.update` | `table`, `where`, `set` and/or `increment` | `database` |
| `db.delete` | `table`, `where` | `database` |
| `mail.send` | `to`, `subject`, `html` (up to 10 per call) | `mail` |
| `event.emit` | `event` (one the manifest `emits`), `payload` | |
| `filter.apply` | `name`, `value`: passes the value through the plugins that answer `<slug>.<name>` | |
| `posts.list` | The site's published posts and pages | |
| `templates.list` | The site's page templates: `{ "templates": [{ "id", "title", … }] }` | |
| `templates.blocks` | `id`: this plugin's blocks in that template, those inside columns included: `{ "blocks": [{ "id", "block", "data" }] }` | |
| `menus.list` | The site's menus: `{ "menus": [{ "id", "name", "location" }] }` | |
| `random.token` | A 40-character secret for links | |
| `log` | `message` | |

Conditions are `["price", ">=", 1000]`, `["sku", "in", ["A", "B"]]`, `["sale_price", "null"]`, and
`{ "or": [ … ] }`. There is no SQL: table and column names are checked against the manifest and every value is
bound. An update or delete without conditions needs `"all": true`.

**Transactions.** Every call of a plugin with the `database` permission runs in one transaction. If the
plugin fails, or returns `"rollback": true`, nothing it wrote is kept (its key/value store included), and
emails and events it queued are not sent. `increment` changes a number inside the statement, so a guarded update can't be undercut:

```json
{ "op": "db.update", "table": "products", "where": [["id", "=", 7], ["stock", ">=", 2]], "increment": { "stock": -2 } }
```

answers `{ "affected": 0 }` when someone else took the last units first.

### Working with other plugins

**Events.** `event.emit` announces `order.paid` as `shop.order.paid`. Plugins that list it under
`hooks.events` get it in `on_event`, from the queue, and so do matching [webhooks](#webhooks-and-the-rest-api).

**Filters** let other plugins change a value while it is being worked out: the payment methods on offer,
the shipping rates for an address.

```rust
// In the shop: ask whoever is listening.
let offered = filter("payment_methods", json!({ "methods": [], "total": 5500 }));

// In another plugin, with hooks.filters = ["shop.payment_methods"]:
#[plugin_fn]
pub fn on_filter(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    let mut value = input["value"].clone();
    value["methods"].as_array_mut().unwrap().push(json!({ "id": "acme", "label": "Card" }));

    Ok(Json(json!({ "value": value })))
}
```

Plugins answer in the order they were installed. One that fails or runs past 5 s is skipped. A plugin
answering a filter can't apply filters of its own.

### Other hooks

| Export | Runs | Receives | Returns |
| --- | --- | --- | --- |
| `on_schedule` | Hourly or daily, from the queue. Limit: 20 s. | `{ "task": "hourly", "settings" }` | Nothing |
| `sitemap` | When `/sitemap.xml` is built | `{ "settings" }` | `{ "urls": [{ "path": "/shop/product/x", "updated_at": 1765000000 }] }`, paths inside the mount |
| `menu_links` | When the menu builder opens (**Admin → Menus**) | `{ "settings" }` | `{ "groups": [{ "label": "Shop categories", "links": [{ "label": "Shirts", "path": "/shop/category/shirts" }] }] }`: up to 10 groups of 200 links, paths inside the mount. They are listed under *Add from content*. |
| `on_filter` | When another plugin applies a filter this one answers | `{ "filter", "value", "settings" }` | `{ "value": … }` |
| `on_upgrade` | When turned on for the first time, and once for each higher version. Limit: 60 s. | `{ "from", "to", "settings" }` | `{}`, or `{ "error": "…" }` to stop |

## Themes, fonts and icons (API 3)

With `api = 3` a plugin can add themes, fonts and an icon set. All three are declared in the manifest
and none of them runs code, so a plugin made only of these has no `plugin.wasm`, asks for no permission
and works as soon as it is turned on. A plugin can also mix them with blocks, routes and everything
else; then it needs its module and an administrator's approval like any other.

Site owners manage all of it under **Themes** in the admin sidebar:

| Action | What happens |
| --- | --- |
| Activate | The site wears that theme. Content is not touched. |
| Customize | Change any of the theme's options, with a live preview. Changes are kept per theme, so switching themes and back loses nothing. Each option can be reset to the theme's own value. |
| Install | Upload a package or enter a GitHub repository, as under Plugins. |
| Icons | Choose which installed icon set draws the admin. |

When a theme's plugin is turned off or deleted, the site shows the Classic theme until it is back. A
font that is no longer installed falls back the same way. The owner's choices are kept.

### Themes

```toml
api = 3

[[themes]]
name = "night"                    # snake_case; the theme's id is <slug>:<name>, here aurora:night
label = "Aurora Night"
description = "Deep blue with a violet accent."

[themes.colors]                   # each one #rrggbb
background = "#0b1020"
text = "#e6e9f5"
muted = "#98a2c3"                 # dates, captions, secondary text
surface = "#141b33"               # cards, code, quotes
border = "#273056"
accent = "#8b7bff"                # links and buttons

[themes.typography]
body_font = "grotesk"             # sans, serif, mono, or the name of a font in this plugin
heading_font = "fraunces"         # left out, headings use the body font
base_size = 17                    # pixels, 12 to 24
line_height = 1.7                 # 1 to 2.5
body_weight = 400                 # 100 to 900, in hundreds
heading_scale = 1.1               # 0.75 to 1.75, multiplies every heading size
heading_weight = 700
heading_style = "normal"          # normal or italic
heading_transform = "none"        # none or uppercase

[themes.layout]
blog = "grid"                     # sidebar, centered or grid
reading_width = "wide"            # normal or wide
```

Every table and every option is optional. One left out keeps the value of the Classic theme, so a theme
can be as small as a name, a label and an accent color. A plugin can add up to 12 themes.

These are the same options the owner sees under Customize. What the owner changes is layered on top of
what the theme declares, option by option, so updating a theme changes everything the owner left alone.

Themes are values, not templates or CSS: a theme can't add markup or rules of its own. To style the
blocks and pages a plugin renders, use its `style.css` as before.

### Fonts

```toml
[[fonts]]
name = "grotesk"                  # snake_case; the font's id is <slug>:<name>
family = "Space Grotesk"          # the name shown in the font menus
fallback = "sans-serif"           # sans-serif (the default), serif or monospace, used while it loads
files = [
    { file = "space-grotesk-400.woff2", weight = 400 },
    { file = "space-grotesk-700.woff2", weight = 700 },
    { file = "space-grotesk-italic.woff2", weight = 400, italic = true },
    { file = "space-grotesk-variable.woff2", weight = [300, 700] },   # a variable font's range
]
```

The files go in the package's `fonts/` folder: `.woff2`, `.woff`, `.ttf` or `.otf`, at most 2 MB each,
up to 12 fonts in 30 files. FreyaCMS serves them from the site itself and writes the `@font-face` rules,
so visitors' browsers never contact a font service. The stylesheet is only loaded on a site whose look
uses one of the plugin's fonts.

An installed font can be chosen for the body or the headings of any theme under Customize, not only for
the themes of the plugin that brought it. A plugin can ship fonts and no themes.

### Icon sets

The admin draws its icons by name: `dashboard`, `posts`, `settings` and so on. Out of the box each name
is a [Heroicon](https://heroicons.com). A plugin can say which symbol of its own to draw instead:

```toml
[icons]
label = "Font Awesome"            # shown where the owner chooses an icon set

[icons.map]                       # admin icon name = id of a <symbol> in icons.svg
dashboard = "gauge-high"
posts = "newspaper"
settings = "gear"
log-out = "right-from-bracket"
```

`icons.svg`, at the root of the package, is an SVG sprite: one `<symbol>` per icon, each with an `id` and
a `viewBox`.

```xml
<svg xmlns="http://www.w3.org/2000/svg">
  <symbol id="gear" viewBox="0 0 512 512"><path d="M195 9.6 ..."/></symbol>
  <symbol id="plus" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
    <path d="M12 4.5v15m7.5-7.5h-15"/>
  </symbol>
</svg>
```

Icons are filled with the text color around them. A set drawn with lines instead puts
`fill="none" stroke="currentColor"` on its symbols, as the second one above does. Most icon libraries
publish a sprite in this shape (Font Awesome's `sprites/solid.svg`, Bootstrap Icons' `bootstrap-icons.svg`,
Tabler's `tabler-sprite.svg`), so making a set is mostly writing the map. `plugins-src/fontawesome/` is
a complete example.

A name the map leaves out keeps its Heroicon, so a set can be partial. Only mapped symbols are kept at
install time, so shipping a library's whole sprite (up to 1 MB) costs nothing afterwards. The symbols may
contain `path`, `circle`, `ellipse`, `rect`, `line`, `polyline`, `polygon` and `g` only.

The names an icon set can redraw, up to 300 per set:

| Group | Names |
| --- | --- |
| Navigation | `dashboard` `posts` `pages` `media` `categories` `tags` `comments` `menus` `themes` `settings` `users` `plugins` `webhooks` `profile` `website` `log-out` `menu` |
| Actions | `add` `edit` `delete` `search` `view` `close` `back` `check` `upload` `download` `import` `external-link` `customize` |
| Status | `info` `warning` `published` `draft` `pending` `scheduled` |
| For plugins | `store` `cart` `bag` `box` `orders` `credit-card` `money` `truck` `gift` `ticket` `chart` `table` `list` `document` `inbox` `mail` `bell` `calendar` `map` `star` `heart` `key` `lock` `link` `code` |

### Icons for a plugin's admin menu

From `api = 3` an `[[admin_menu]]` entry can name one of those icons. It is drawn with whichever icon
set the owner chose. Without one, the entry gets the `plugins` icon.

```toml
[[admin_menu]]
label = "Orders"
path = "/orders"
capability = "manage_orders"
icon = "orders"
```

## Webhooks and the REST API

**Webhooks** (Admin → Webhooks, for administrators) tell another system about events: the site's own
(`post.published`, `comment.created`, `media.uploaded`, `user.registered`) and those plugins announce
(`shop.order.paid`). A webhook lists event names, where a trailing `*` matches the rest: `shop.order.*`, or
`*` for everything.

Each delivery is a `POST` of `{ "event", "sent_at", "payload" }` with two headers:

| Header | Value |
| --- | --- |
| `X-Freya-Event` | The event's name |
| `X-Freya-Signature` | `sha256=` and the HMAC-SHA256 of the exact body, keyed with the webhook's secret |

The receiver should compute the same signature and compare before trusting the body. A delivery that fails is
retried three times over half an hour, and a webhook that fails 20 times in a row is turned off.

**The REST API** is read-only JSON for headless front ends and integrations, limited to 120 requests a minute:

| Request | Answers |
| --- | --- |
| `GET /api/v1/site` | Title, tagline, URL and theme |
| `GET /api/v1/posts?q=&category=&tag=&per_page=&page=` | Published posts, paginated |
| `GET /api/v1/posts/{slug}` | One post with its blocks and plain text |
| `GET /api/v1/pages`, `GET /api/v1/pages/{slug}` | Published pages |
| `GET /api/v1/categories`, `GET /api/v1/tags`, `GET /api/v1/menus` | Taxonomies and menus |

Plugins add their own endpoints under `/api/x/<slug>/`.

## Packaging and publishing

A package is an archive with the plugin's files at its root or inside one folder:

```
plugin.toml     required
plugin.wasm     required when the manifest declares anything that runs: blocks, hooks, routes
icon.svg        optional, shown on the Plugins screen
icons.svg       required with [icons]: the sprite its map points into
fonts/          required with [[fonts]]: the font files the manifest lists, and nothing else
style.css       optional, scoped to the plugin's blocks and pages
script.js       optional, served to visitors only with the scripts permission
README.md       optional
LICENSE         optional
```

`plugins-src/build.sh <plugin>` builds that archive. It compiles the module when the plugin has a
`Cargo.toml`, and only packages the files when it doesn't.

To publish on GitHub, create a release and attach the archive that `plugins-src/build.sh` produced.
Site owners then install it with `owner/name`.

## How it is built

| Part | Where |
| --- | --- |
| Manifest, archive checks, CSS scoping, the sandbox | `src/support/plugins/` |
| Rendering, hooks, events, field cleaning | `src/actions/plugins/mod.rs`, `fields.rs` |
| Plugin tables and the structured queries on them | `src/actions/plugins/database.rs` |
| Host operations: mail, events, filters, templates and menus | `src/actions/plugins/host.rs` |
| Plugin routes: pages, admin screens, API | `src/actions/plugins/requests.rs`, `src/http/handlers/plugins/`, `src/http/handlers/admin/plugins/screens.rs` |
| Plugin pages inside a page template, with their own menus | `site_page` and `frame` in `src/actions/plugins/requests.rs`, `src/actions/templates.rs`, `resources/js/layouts/SiteLayout.tsx` |
| Plugin links in the menu builder | `menu_links` in `src/actions/plugins/mod.rs`, `resources/js/pages/Admin/Menus/Index.tsx` |
| Webhooks and the REST API | `src/actions/webhooks.rs`, `src/jobs/webhook_delivery.rs`, `src/http/handlers/api/` |
| Install, update, roll back, GitHub download, folder discovery | `src/actions/plugins/install.rs` |
| The `plugin:install` command | `src/console/plugin_install.rs` |
| Theme options, their ranges and how they layer | `src/support/design.rs` |
| The catalog of themes, fonts and icon sets, and resolving the look a site wears | `src/actions/themes.rs` |
| Rebuilding icon sprites and checking font files | `clean_sprite` and `check_font` in `src/support/plugins/assets.rs` |
| Serving a plugin's fonts and sprite | `src/http/handlers/plugins/fonts.rs`, `icons.rs` |
| The Themes screens | `src/http/handlers/admin/themes.rs`, `themes/activation.rs`, `appearance.rs`, `resources/js/pages/Admin/Themes/` |
| Applying a look on the site, and the admin's icons | `resources/js/lib/theme.ts`, `resources/css/app.css`, `resources/js/components/Icon.tsx` |
| The `plugin` block variant and its sanitizer | `src/actions/blocks.rs` |
| Queued event delivery and re-rendering after updates | `src/jobs/` |
| Admin screens and the preview endpoint | `src/http/handlers/admin/plugins/`, `resources/js/pages/Admin/Plugins/` |
| Drawing plugin pages and admin screens | `resources/js/pages/Site/PluginPage.tsx`, `resources/js/pages/Admin/Plugins/Screen.tsx`, `resources/js/components/PluginHtml.tsx` |
| Editor support | `resources/js/components/editor/blocks.tsx`, `PluginFields.tsx` |
| Tests, with a deliberately misbehaving plugin | `tests/plugins.rs`, `tests/plugin_install.rs`, `tests/fixtures/plugins/` |
| The shop, end to end | `tests/shop.rs`, `tests/webhooks.rs`, `tests/api.rs` |
| Themes, fonts and icon sets, including the two sample packages | `tests/themes.rs` |
