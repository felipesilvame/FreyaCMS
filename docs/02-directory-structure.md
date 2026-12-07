# Directory Structure (file by file)

This is the annotated tree of the `portfolio` skeleton as it exists today, cross-checked against the framework's `structure.md` guide. For each file: what it is, the PHP equivalent, and what you will typically do with it.

```
portfolio/
├── Cargo.toml                 ← composer.json (name, deps, Cargo features = optional drivers)
├── Cargo.lock                 ← composer.lock
├── build.rs                   ← build script: rebuild when database/migrations or database/schema change
├── rustfmt.toml               ← code style (max_width = 120)
├── .cargo/config.toml         ← shared Cargo build cache location (~/.cargo/build/laravel-rust)
├── .env / .env.example        ← same role as PHP
├── package.json, package-lock.json, tsconfig.json, vite.config.ts
├── AGENTS.md, CLAUDE.md       ← instructions for AI coding agents (CLAUDE.md just imports AGENTS.md)
├── .agents/skills/            ← 8 agent skills + docs-path.sh helper
├── .github/workflows/ci.yml   ← CI: fmt, clippy -D warnings, cargo test (Postgres 18), npm checks
├── LICENSE.md, README.md, .gitignore, .gitattributes
│
├── src/                       ← app/ + bootstrap/ + config/ + routes/ in PHP
│   ├── main.rs                ← public/index.php + artisan (single entry point)
│   ├── lib.rs                 ← module manifest (composer autoload "psr-4" ≈ this)
│   ├── app.rs                 ← bootstrap/app.php
│   ├── testing.rs             ← tests/TestCase.php + phpunit.xml env
│   ├── config/
│   │   ├── mod.rs
│   │   ├── database.rs        ← config/database.php
│   │   ├── cors.rs            ← config/cors.php
│   │   └── services.rs        ← config/services.php (own Section structs)
│   ├── routes/
│   │   ├── mod.rs
│   │   ├── web.rs             ← routes/web.php
│   │   ├── api.rs             ← routes/api.php
│   │   └── channels.rs        ← routes/channels.php
│   ├── http/
│   │   ├── mod.rs
│   │   ├── handlers/          ← app/Http/Controllers
│   │   │   ├── mod.rs
│   │   │   └── welcome.rs
│   │   └── middleware/        ← app/Http/Middleware
│   │       ├── mod.rs         (+ example #[middleware] fn)
│   │       └── handle_inertia_requests.rs
│   ├── models/                ← app/Models (+ Policies + Factories in the same file)
│   │   ├── mod.rs
│   │   └── user.rs
│   ├── console/               ← app/Console/Commands + routes/console.php (schedule)
│   │   ├── mod.rs             (schedule lives here)
│   │   └── inspire.rs
│   ├── events/mod.rs          ← app/Events
│   └── listeners/mod.rs       ← app/Listeners
│
├── database/
│   ├── migrations/            ← database/migrations (Rust files, compiled in, forward-only)
│   │   ├── 0001_01_01_000000_create_users_table.rs
│   │   ├── 0001_01_01_000001_create_cache_table.rs
│   │   └── 0001_01_01_000002_create_jobs_table.rs
│   ├── schema/.gitkeep        ← schema dumps from `schema:dump`
│   └── seeders/mod.rs         ← database/seeders/DatabaseSeeder.php
│
├── resources/
│   ├── views/app.html         ← resources/views/app.blade.php (MiniJinja, not Blade)
│   ├── js/app.tsx             ← resources/js/app.tsx (Inertia entry)
│   ├── js/pages/{Welcome,Error}.tsx
│   ├── js/welcome/{terrain.ts,terrain.wgsl}   (WebGPU demo for the welcome page)
│   ├── css/app.css            ← Tailwind v4 entry (@import "tailwindcss"; @theme {...})
│   └── images/
│
├── public/favicon.ico         ← public/ (Vite writes public/build/, dev writes public/hot)
├── storage/app, storage/logs  ← storage/ (git-ignored contents)
├── tests/{welcome,api}.rs     ← tests/Feature/*
└── target/                    ← build output (git-ignored); shared deps live in ~/.cargo/build
```

Git-ignored paths: `/target`, `/node_modules`, `/.vite`, `/public/build`, `/public/hot`, `/bootstrap/ssr`, `.env`, `/.cargo/config.local.toml`.

---

## Root files

### `Cargo.toml`
```toml
[package]
name = "portfolio"          # rename freely
edition = "2024"
rust-version = "1.99"

[lib]
name = "app"                # DO NOT rename: tests and framework import `app::...`

[dependencies]
laravel-rust = { version = "0.2", features = ["database-postgres", "redis", "sqs"] }
mimalloc = "0.1"            # faster allocator for many small allocations
serde / serde_json          # (de)serialization used by models, props, JSON
thiserror = "2"             # ergonomic custom error enums
tokio                       # async runtime
tracing = "0.1"             # logging macros (tracing::info!)

[profile.dev]
debug = "line-tables-only"  # fast builds, still readable panics
[profile.dev.package."*"]
debug = false
```
Cargo **features** are the Rust equivalent of "which drivers are compiled in". Available on `laravel-rust`: `database-postgres` | `database-sqlite` | `database-mysql` (exactly one driver required when using the database), `redis`, `sqs` (also enables the Laravel Cloud queue), `s3`, `ses`, `opentelemetry`, `reverb`, `search`; `inertia` and `minijinja` are on by default. Not enabled here: `s3`, `ses`, `opentelemetry`, `reverb`, `search`.

### `build.rs`
Tells Cargo to recompile when files under `database/migrations` or `database/schema` change, because migrations are embedded in the binary by the `laravel::db::migrations!` macro.

### `.cargo/config.toml`
Points Cargo's intermediate build dir at `~/.cargo/build/laravel-rust` so several Laravel Rust apps share compiled dependencies. `cargo clean` with no flags wipes that **shared** cache; use `cargo clean --workspace` for just this project. An optional `config.local.toml` (git-ignored) can override settings, e.g. a `[patch.crates-io]` to a local framework checkout.

### `.env.example`
Same variables you know plus Rust-specific ones. Notable groups:

| Group | Variables | Default |
| --- | --- | --- |
| App | `APP_NAME`, `APP_ENV`, `APP_KEY`, `APP_DEBUG`, `APP_URL` | local, debug on |
| Server (not in file, available) | `SERVER_HOST`, `SERVER_PORT`, `SERVER_SHUTDOWN_TIMEOUT`, `SERVER_MAX_CONNECTIONS`, `APP_BASE_PATH` | 127.0.0.1:8000, 20 s, 8192 |
| Logging | `LOG_CHANNEL=stderr`, `LOG_LEVEL=info`, optional `OTEL_EXPORTER_OTLP_*` | stderr |
| Database | `DB_CONNECTION=postgres`, `DATABASE_URL=postgres://postgres@127.0.0.1/laravel` (+ `DB_MAX_CONNECTIONS`, `DB_STICKY`) | Postgres |
| Session | `SESSION_DRIVER=database`, `SESSION_LIFETIME=120`, `SESSION_ENCRYPT`, `SESSION_TABLE` | database |
| Cache | `CACHE_STORE=database`, `DB_CACHE_*`, `REDIS_CACHE_DB` | database |
| Queue | `QUEUE_CONNECTION=database`, `DB_QUEUE_*`, `REDIS_QUEUE*`, `SQS_*` | database |
| Redis | `REDIS_URL`, `REDIS_DB` | localhost |
| Broadcasting | `BROADCAST_CONNECTION=log`, `REVERB_*`, `VITE_REVERB_*` | log |
| Mail / SMS / Slack | `MAIL_MAILER=log`, `RESEND_API_KEY`, `SMS_SENDER=log`, `TELNYX_*`, `SLACK_*` | log |
| Files | `FILESYSTEM_DISK=local`, `AWS_*` | local |
| Inertia | `INERTIA_SSR=false` | off |
| Hashing | `BCRYPT_ROUNDS=12` | |

### `package.json`
Scripts (Vite Plus binary is `vp`):

| Script | Does |
| --- | --- |
| `npm run dev` | `concurrently` runs **server** (`nodemon` → `cargo run`, restarts on `src/`, migrations, `Cargo.*`, `.env` changes), **queue** (`cargo run -- queue:work`), and **vite** (`vp dev`) |
| `dev:server` / `dev:queue` / `dev:vite` | each of the above alone |
| `build` / `build:ssr` | production assets / + SSR bundle into `bootstrap/ssr/` |
| `ssr` | `node bootstrap/ssr/app.js` |
| `types:check` | `tsc --noEmit` |
| `check` / `check:fix` | Vite Plus lint + format (rules in `vite.config.ts` `lint`/`fmt`) |

Dependencies of note: `@inertiajs/react` 3.x, `@inertiajs/vite`, `react` 19, `tailwindcss` 4 + `@tailwindcss/vite`, `laravel-vite-plugin` 3, `vite-plus`, `vgpu`/`@vgpu/wgsl` (WebGPU demo only; removable with the welcome page).

### `vite.config.ts`
Plugins: `laravel({ input: 'resources/js/app.tsx', refresh: ['resources/views/**'], detectTls: false })`, `inertia()`, `react()`, `tailwindcss()`, `wgslVitePlugin()`. Also holds lint/format config (`printWidth: 120`, `tabWidth: 4`, `singleQuote`) and ignores `storage/` and `target/` in the watcher.

### `tsconfig.json`
`strict`, `jsx: react-jsx`, path alias `@/* → resources/js/*`.

### `.github/workflows/ci.yml`
Two jobs. **Rust**: Postgres 18 service, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` with `DATABASE_URL` set and `CARGO_BUILD_BUILD_DIR` overridden back to `target/` so `rust-cache` works. **Frontend**: Node 24, `npm ci`, `types:check`, `check`, `build`.

---

## `src/` files

### `src/main.rs`
```rust
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode { app::configure().run() }
```
Serves when run without arguments; runs a console command otherwise. It is both `public/index.php` and `artisan`.

### `src/lib.rs`
The module manifest (see overview §4). `#[path = "../database/seeders/mod.rs"] pub mod seeders;` is how a module outside `src/` is included.

### `src/app.rs`
```rust
laravel::db::migrations!(fn migrations = "database/migrations");   // module-level since 0.2.0

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| { auth.session::<model::Users<User>>(); })
        .with_routing(|routing, _| {
            routing.web(routes::web::routes)
                   .api(routes::api::routes)
                   .channels(routes::channels::routes)
                   .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                   .append(example_middleware);
            });
        })
}

pub fn create() -> Application { configure().create() }
```
This is where you add: services (`with_services`), boot hooks (`booted`), providers, trusted proxies, global rate limiters, extra middleware groups.

### `src/testing.rs`
Builds the same app for tests: `.for_testing(env!("CARGO_MANIFEST_DIR"))` reads `.env.testing` or `.env`; `with_envs([...])` forces `APP_ENV=testing`, `QUEUE_CONNECTION=sync`, `CACHE_STORE=memory`, `SESSION_DRIVER=memory`, `MAIL_MAILER=log`, `BCRYPT_ROUNDS=4`, etc.; `.refresh_database()` gives each test an isolated DB. `#[laravel::test]` calls `app::testing::create` by default.

### `src/config/`
- `database.rs`: `#[config::section] fn database(env: &Env) -> Database` starting from `Database::from_env(env)` and adding a named `postgres` connection; `.apply_env(env)` lets env override it.
- `cors.rs`: `#[config::section] fn cors() -> Cors` for `api/*` paths, any origin/method/header, no credentials.
- `services.rs`: `#[derive(Section)] pub struct Sentry { #[env("SENTRY_DSN")] pub dsn: Option<String> }` – template for your own sections (Stripe keys etc.). Read as `Section<Sentry>` in handlers or `laravel::config().section::<Sentry>()`.
New file → add `mod name;` to `src/config/mod.rs`.

### `src/routes/`
- `web.rs`: `route.get("/", welcome::show);` and a fallback that aborts 404 and skips CSRF.
- `api.rs`: closure route returning `Json(json!({...}))`; URIs auto-prefixed with `/api`; stateless.
- `channels.rs`: `channel.private("example-channel", async || true);` broadcast authorization.

### `src/http/handlers/welcome.rs`
```rust
pub async fn show() -> Page {
    inertia::render("Welcome", props! { laravelVersion => laravel::VERSION })
}
```
Pattern for every Inertia page handler. Add one module per resource (`posts.rs` with `index/create/store/show/edit/update/destroy`) and `pub mod posts;` in `handlers/mod.rs`.

### `src/http/middleware/`
- `mod.rs`: `#[middleware] pub async fn example_middleware(request: Request, next: Next) -> Response { next.run(request).await }` – the function-style middleware template; replace or delete it (and its `.append` in `app.rs`).
- `handle_inertia_requests.rs`: `impl inertia::Middleware for HandleInertiaRequests` with `share()` (app name + flashed `status` from the session) and `error_page()` → `"Error"`.

### `src/models/user.rs`
`#[model] #[derive(Authenticatable)] pub struct User { ... }` with `#[serde(skip)]` on `password: PasswordHash` and `remember_token: Option<RememberToken>`; then `#[factory(User)] pub struct UserFactory` with `definition(fake: &mut Faker)` and an `unverified()` state. Convention from the skills: **model, then policy, then factory, all in one file**, re-exported from `models/mod.rs`.

### `src/console/`
- `inspire.rs`: `#[command("inspire")] async fn inspire(console: &mut Console, inspiring: Inject<Inspiring>)`. Doc comment becomes the command description.
- `mod.rs`: `mod inspire;` plus `#[schedule::tasks] fn schedule(schedule: &mut Schedule) { schedule.command("inspire").hourly(); }`. Deleting the example means removing both the `mod` line and the schedule entry (the app refuses to start if the schedule names an unknown command).

### `src/events/mod.rs` and `src/listeners/mod.rs`
`#[derive(Event)] pub struct ExampleEvent { pub id: u64 }` and `#[listener] pub async fn handle_example(event: Event<ExampleEvent>)`. Listeners are discovered by attribute; no `EventServiceProvider` map.

---

## `database/`

### Migrations
Each file is a Rust module with `pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()>`. Filenames follow `YYYY_MM_DD_HHMMSS_description.rs` and are generated with `make:migration`. The three starters:

1. `create_users_table.rs`: creates `users` (id, name, email unique, email_verified_at, password, remember_token, timestamps) and `sessions`.
2. `create_cache_table.rs`: one line, `laravel::cache::tables!();` – generates `cache` and `cache_locks`.
3. `create_jobs_table.rs`: `laravel::queue::tables!();` – generates `jobs`, `job_batches`, `failed_jobs`.

No `down()`; there is no rollback. Local iteration uses `migrate:fresh`. Other framework table macros: `laravel::session::table!()`, `laravel::feature::table!()`, `laravel::workflow::tables!()` (workflow tables are **not** included by default).

### Seeders
`#[seeder(default, without_events)] pub async fn database() -> laravel::Result<()>` creates a "Test User" via `create!(User::factory() { ... })`. Run with `db:seed`; tests call `app.seed(seeders::name)`.

---

## `resources/`

- `views/app.html`: the root MiniJinja template. `{{ vite_react_refresh() }}`, `{{ vite("resources/js/app.tsx", "resources/js/pages/" ~ page.component ~ ".tsx") }}`, `{{ inertia_head }}`, `{{ inertia }}` replace `@viteReactRefresh`, `@vite`, `@inertiaHead`, `@inertia`.
- `js/app.tsx`: `createInertiaApp({ serverHead: true, progress: {...} })` and a dev-only listener for the `laravel:restarted` event (the dev server tells the browser to reload after a Rust rebuild).
- `js/pages/Welcome.tsx`, `Error.tsx`: page components. Component names map to file paths (`"Posts/Index"` → `pages/Posts/Index.tsx`). The directory is lowercase `pages`.
- `css/app.css`: Tailwind v4 (`@import 'tailwindcss'; @source ...; @theme {...}`), no `tailwind.config.js`.
- Convention: put components in `js/components/`, layouts in `js/layouts/`, shared types in `js/types/`.

## `public/`, `storage/`, `bootstrap/ssr/`
`public/` is served for any path no route matches (static files). `storage/app/public` is the `public` disk, exposed at `/storage/...`; `storage/app/private` is the `local` disk. `storage/logs` only fills when `LOG_CHANNEL=daily`. `bootstrap/ssr/` appears after `npm run build:ssr`.

## `tests/`
Two files, each a separate crate:

```rust
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_welcome_page_renders(app: Application) {
    app.get("/").await.assert_ok();
}
```
Only `pub` modules of `app` are reachable here. They need PostgreSQL (see testing doc).

## `.agents/skills/`
Eight skill files with project conventions, plus `writing-laravel-rust-apps/scripts/docs-path.sh`, which prints the path of the bundled docs for the installed framework version (requires `cargo`, `rustc`, `python3` on `PATH`). These skills are worth reading once; they are condensed, opinionated versions of the official guides and this documentation set follows them.
