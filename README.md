# FreyaCMS

A WordPress-style content management system built with [Laravel for Rust](https://laravel.com/rust/docs), with an Inertia + React + TypeScript + Tailwind admin panel and public site.

<p>
  <a href="https://laravel.com/rust/docs"><img src="https://img.shields.io/badge/powered%20by-Laravel%20for%20Rust-FF2D20?logo=laravel&logoColor=white" alt="Powered by Laravel for Rust"></a>
  <img src="https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/React%2019-20232A?logo=react&logoColor=61DAFB" alt="React 19">
  <img src="https://img.shields.io/badge/Tailwind%20v4-0F172A?logo=tailwindcss&logoColor=38BDF8" alt="Tailwind CSS v4">
</p>

## Features

- **Posts and pages** written in a visual block editor: drag blocks onto a live canvas, lay them out in 1 to 3 columns, edit text in place, and preview at desktop, tablet and mobile widths. Saved HTML is sanitized on the server.
- **Page layouts:** each page can hide the site header, navigation, footer or its title, and pick a normal, wide or full-width content area.
- **Templates:** mark a page as a template and let posts and pages inherit from it. Their content appears where the template's Content block sits, with the template's layout. Editing the template updates everything that uses it.
- **Front page:** choose any published page as the site's home page from the settings.
- **Error pages:** choose separately whether 4xx and 5xx error pages show the site header, navigation and footer.
- **Languages:** the admin and the public site are available in English and Spanish. Visitors get their browser's language until they pick one with the language switcher.
- **Plugins:** add block types and hooks with sandboxed WebAssembly modules, installed from the admin. See [Plugins](#plugins).
- **Publishing workflow:** draft, pending review, scheduled, published and trash, with preview.
- **Revisions:** the last 25 versions of each post are kept, and you can restore any of them.
- **Taxonomies:** categories and tags, each with its own archive page.
- **Media library:** uploads, plus crop, rotate, flip and scale in the browser.
- **Comments:** optional, with moderation and rate limiting.
- **Appearance:** four built-in themes, each customizable (colours, fonts, sizes, weights, layout), more themes, fonts and admin icon sets installable as plugins, and primary, mobile and footer menus.
- **SEO:** an RSS feed at `/feed`, a sitemap at `/sitemap.xml`, and per-page head and meta tags.
- **Roles:** administrator, editor, author, contributor and subscriber, enforced by policies.

## Tech stack

| Layer    | Technology                                                   |
| -------- | ------------------------------------------------------------ |
| Backend  | Laravel for Rust 0.2 (routing, ORM, migrations, auth, queues, scheduler) |
| Frontend | Inertia v3, React 19, TypeScript, Tailwind CSS v4, Vite Plus |
| Database | MySQL / MariaDB (SQLite for tests)                           |

## Getting started

Requirements: Rust (stable), Node.js and MySQL or MariaDB.

```bash
cp .env.example .env            # set DB_* / DATABASE_URL for your database
cargo run -- key:generate
npm install
cargo run -- migrate
cargo run -- db:seed            # optional demo content and accounts
npm run dev                     # app server on :8000, queue worker and Vite together
```

Open http://localhost:8000 for the site and http://localhost:8000/admin for the dashboard.

The seeder creates `admin@example.com`, `editor@example.com`, `author@example.com`, `contributor@example.com` and `subscriber@example.com`, all with the password `password`. Change these before you go to production.

If the `laravel` CLI is installed, `laravel <command>` works in place of `cargo run -- <command>`.

## Development

```bash
cargo test                      # feature tests (run on a throwaway SQLite database)
cargo clippy --all-targets      # lint Rust
cargo fmt                       # format Rust
npm run types:check             # typecheck the frontend
npm run check                   # lint and format the frontend
cargo run -- route:list         # list all routes
```

## Project layout

```
src/app.rs              application configuration, middleware and auth
src/routes/             web, api and channel routes
src/http/handlers/      public site handlers, plus admin/ and auth/
src/models/             models, factories and policies
src/actions/            domain actions (posts, blocks, image editing, menus)
database/migrations/    schema migrations
resources/js/pages/     Inertia pages: Site/, Admin/, Auth/
tests/                  feature tests
deploy/                 systemd units, nginx config and the scheduler crontab
docs/                   architecture guide written for Laravel PHP developers
plugins/                installed plugins (site data, not tracked)
plugins-src/            source of the example Callout plugin and its build script
```

## Deployment

```bash
npm run build
cargo build --release           # produces target/release/portfolio
./target/release/portfolio migrate --force
```

The `deploy/` folder contains systemd units for the web server and the queue worker, an nginx reverse-proxy config, and a crontab entry. Scheduled posts are only published if `schedule:run` runs every minute, so install the crontab entry from `deploy/schedule.cron`.

## Visual block editor

Posts and pages are built from blocks in the admin editor. Drag blocks onto the canvas to reorder them, or pick one from the inserter.

- **Block types:** paragraph (with inline formatting, headings, lists and quotes), heading, image, list, quote, columns, button, code, YouTube or Vimeo embed, raw HTML, separator, and any blocks added by plugins.
- **Columns:** lay out blocks side by side in one to three columns. Columns can't be nested.
- **Preview:** check the page at desktop, tablet (768px) and mobile (390px) widths before publishing.
- **Limits and safety:** a post holds up to 500 blocks. Every block is sanitized on the server, so scripts, event handlers and unsafe links are removed whatever the browser sends.

## Plugins

Plugins add block types and hooks without rebuilding the CMS. Each one is a WebAssembly module (`plugin.wasm`) and a manifest (`plugin.toml`), run by [Extism](https://extism.org) in a sandbox with capped memory and time, no file system and no database.

- **Install** from **Plugins** in the admin, by uploading a `.zip` or `.tar.gz`, or by entering a public GitHub repository. A plugin is installed turned off, and you approve its permissions before turning it on. From a shell, `plugin:install <archive or owner/name>` does the same, and `--enable` turns it on.
- **Capabilities:** add block types to the editor, check or change a post before it is saved, react to published posts, comments and uploads, offer a settings form, and, with approval, call external APIs on listed hosts or keep data between calls.
- **Updates and rollback:** an update that asks for new permissions is turned off until you approve it, and the last replaced version can be restored.

To try the example, upload `plugins-src/callout/dist/callout-1.0.0.zip`. See [`docs/plugins.md`](docs/plugins.md) to manage and write plugins.

## Documentation

The [`docs/`](docs/README.md) folder explains how the CMS is built, chapter by chapter, from architecture and routing to testing and deployment. It ends with a PHP-to-Rust cheatsheet. For framework APIs, see the [Laravel for Rust documentation](https://laravel.com/rust/docs).

## License

Open-sourced under the [MIT license](LICENSE.md).
