# Plugins

Plugins add block types and behaviour to FreyaCMS without rebuilding it. A plugin is a WebAssembly module
(`plugin.wasm`) plus a manifest (`plugin.toml`). FreyaCMS runs it with [Extism](https://extism.org) in a
sandbox: capped memory and time, no file system, no database, and network access only to hosts an
administrator approved.

- [Managing plugins](#managing-plugins)
- [What a plugin can do](#what-a-plugin-can-do)
- [Writing a plugin](#writing-a-plugin)
- [The manifest](#the-manifest)
- [Hooks](#hooks)
- [Host functions](#host-functions)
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
`plugin.wasm` must be committed. FreyaCMS never compiles plugins.

**Validation.** Nothing is written to `plugins/` until the whole package passes:

1. The archive is at most 24 MB, has no absolute paths, `..` segments or links, and (for uploads and
   release assets) contains only `plugin.toml`, `plugin.wasm`, `icon.svg`, `style.css`, `README.md` and `LICENSE`.
2. The manifest parses, targets a supported `api` version, and declares only known field kinds and events.
3. `plugin.wasm` compiles and exports every hook the manifest declares. It is not run.
4. `style.css` only contains plain rules and `@media` blocks, and is rewritten so every selector is scoped
   to `.plugin-<slug>`.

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

A plugin cannot run JavaScript in the admin or on the site. Block HTML is sanitized with the same rules as
the built-in HTML block, plus classes that start with the plugin's slug (`callout-box`) and a short list of
inline styles.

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
api = 1                         # the plugin API version this plugin targets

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

## Packaging and publishing

A package is an archive with the plugin's files at its root or inside one folder:

```
plugin.toml     required
plugin.wasm     required
icon.svg        optional, shown on the Plugins screen
style.css       optional, scoped to the plugin's blocks
README.md       optional
LICENSE         optional
```

To publish on GitHub, create a release and attach the archive that `plugins-src/build.sh` produced.
Site owners then install it with `owner/name`.

## How it is built

| Part | Where |
| --- | --- |
| Manifest, archive checks, CSS scoping, the sandbox | `src/support/plugins/` |
| Rendering, hooks, events, field cleaning | `src/actions/plugins/mod.rs`, `fields.rs` |
| Install, update, roll back, GitHub download, folder discovery | `src/actions/plugins/install.rs` |
| The `plugin:install` command | `src/console/plugin_install.rs` |
| The `plugin` block variant and its sanitizer | `src/actions/blocks.rs` |
| Queued event delivery and re-rendering after updates | `src/jobs/` |
| Admin screens and the preview endpoint | `src/http/handlers/admin/plugins/`, `resources/js/pages/Admin/Plugins/` |
| Editor support | `resources/js/components/editor/blocks.tsx`, `PluginFields.tsx` |
| Tests, with a deliberately misbehaving plugin | `tests/plugins.rs`, `tests/plugin_install.rs`, `tests/fixtures/plugins/` |
