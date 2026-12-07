# Architecture Overview: Laravel for Rust (`laravel-rust` 0.2.0)

This document explains how a Laravel for Rust application is put together: the stack underneath it, how the binary boots, how a request flows, how the framework discovers your code, and how the pieces map onto the Laravel PHP concepts you already know. Everything here was verified against the framework's bundled docs for the exact installed version and against this project's source.

> **Status of the framework.** Laravel for Rust is in **beta** (0.x). The docs state that releases before 1.0 may include breaking changes. Always consult the version-matched docs bundled in the crate (see [14-developer-workflow-cli-deployment.md](14-developer-workflow-cli-deployment.md#reading-the-version-matched-docs)) rather than the web, which may describe a newer release.

---

## 1. The stack in one picture

```
┌───────────────────────────────────────────────────────────────────────┐
│  Your application (crate `portfolio`, library name `app`)             │
│  src/app.rs  src/routes  src/http  src/models  src/config  src/console│
│  database/migrations (compiled in)  resources/ (Vite → public/build)  │
├───────────────────────────────────────────────────────────────────────┤
│  laravel-rust 0.2.0  (imported as `laravel::`)                        │
│  ├─ laravel-rust-core      config, container, context, errors, time   │
│  ├─ laravel-rust-http      kernel, router, middleware, session, cookies│
│  ├─ laravel-rust-database  sqlx connections, schema, query builder    │
│  ├─ laravel-rust-model-*   #[model], relationships, factories (macros)│
│  ├─ laravel-rust-queue     jobs, batches, drivers (db/redis/sqs/sync) │
│  ├─ laravel-rust-events    events, listeners                          │
│  ├─ laravel-rust-schedule  cron-style scheduler                       │
│  ├─ laravel-rust-workflow  durable, replayable workflows              │
│  ├─ laravel-rust-cache / redis / feature / notifications / search     │
│  ├─ laravel-rust-console   clap-based CLI                             │
│  ├─ inertia-laravel-rust   Inertia v3 server adapter (+ SSR)          │
│  └─ laravel-vite-rust      Vite manifest / dev-server integration     │
├───────────────────────────────────────────────────────────────────────┤
│  Axum 0.8 (HTTP routing & extractors)  ·  Tower (middleware layers)   │
│  Tokio (async runtime, multi-threaded)  ·  Hyper (HTTP/1.1, HTTP/2)   │
│  sqlx 0.9 (Postgres/MySQL/SQLite)  ·  MiniJinja (templates)           │
│  tracing (+ optional OpenTelemetry)  ·  clap (CLI)  ·  jiff (time)    │
└───────────────────────────────────────────────────────────────────────┘
```

Key facts that differ from PHP Laravel:

| Topic | Laravel PHP | Laravel for Rust |
| --- | --- | --- |
| Runtime model | A PHP process handles one request and dies (or Octane keeps workers warm). | **One long-running binary** on Tokio. A handful of threads serve thousands of concurrent requests. Services are built once and **shared across all requests** for the process lifetime. |
| Deployment unit | Source tree + vendor/ + PHP-FPM/nginx. | A **single compiled binary** (`target/release/portfolio`) with migrations compiled in, plus `public/`, `resources/views/`, `storage/`. No PHP, no web server required (Hyper is the server). |
| Registration | Service providers, `config/*.php`, `routes/*.php`, `bootstrap/app.php`. | `src/app.rs` builder + **attribute discovery**: `#[command]`, `#[listener]`, `#[job]`, `#[singleton]`, `#[config::section]`, `#[schedule::tasks]`, `#[policy]`, `#[factory]` are found automatically in any **declared** module. |
| Type safety | Runtime: misspelled config key → `null`, wrong column → SQL error. | Compile time: config fields are struct fields, columns are typed (`Post::votes.gt(100)`), route handlers are referenced as functions (`route!(posts::show, &post)`), missing validation authorization is a compile error. |
| ORM | Eloquent (Active Record, lazy loading, magic). | `#[model]` structs. **No lazy loading**: relationships are eager-loaded with `.with(...)` or queried explicitly. No magic `__get`; everything is a field or method. |
| Migrations | `up()`/`down()`, rollback. | **Forward-only**: a single `pub async fn migrate(tx)` per file, no `down`, no rollback command. |
| Templates | Blade. | Inertia (React/Vue/Svelte) first; `.html` **MiniJinja** (Jinja syntax) templates for the root view, mail, and non-Inertia pages. |
| Frontend tooling | Vite + laravel-vite-plugin. | **Vite Plus** (`vp`) with the same laravel plugin; `npm run check` runs lint + format via Vite Plus. |
| Tests | PHPUnit/Pest in-process. | `cargo test`: each `tests/*.rs` file is its **own crate** linking against `app`. `#[laravel::test]` boots an isolated application and database per test. Needs a running MySQL server. |
| CLI | `php artisan ...` | The app binary itself: `laravel <cmd>` (CLI wrapper) or `cargo run -- <cmd>`. `laravel list` shows all commands. |

---

## 2. Boot sequence (what `main` does)

[src/main.rs](../src/main.rs) is three lines of substance:

```rust
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    app::configure().run()
}
```

`app::configure()` lives in [src/app.rs](../src/app.rs) and returns an `ApplicationBuilder`. Nothing runs until `.run()` (serve or run a command) or `.create()` (tests). The lifecycle guide specifies this order:

1. **Configuration.** Environment variables and `.env` are read. Package providers set defaults, then your `#[config::section]` functions in `src/config/` run and override them. Every `Section`-deriving struct (e.g. `Sentry` in `src/config/services.rs`) is read from the environment. Invalid or missing `required` variables **stop the process with a list of every problem**.
2. **Providers register.** Each package's `ServiceProvider::register` adds its services, routes, middleware, commands.
3. **Your application registers.** Laravel discovers your `#[singleton]`/`#[bind]` services, `#[listener]`s, `#[command]`s, etc. Then the `with_*` callbacks in `src/app.rs` run, **after every provider**, so you can override anything a package registered.
4. **Validation of the result.** Conflicting routes, a schedule entry for an unknown command, an invalid env value: any of these abort startup.
5. **Boot.** Every provider's `boot` runs, then your `booted(async |app| ...)` callbacks. Boots once per process. Services are **lazy**: built on first `Inject<T>`/`resolve`, then shared.
6. **Run.** With no CLI arguments the HTTP server listens on `127.0.0.1:8000` (`SERVER_HOST`/`SERVER_PORT`). With a command name (`migrate`, `queue:work`, `route:list`...) that command runs with the same configuration and container.

### The `ApplicationBuilder` surface

These are the hooks available on `Application::configure()` (verified in the framework source, `foundation/mod.rs`). This project uses the ones marked ✔.

| Builder method | Purpose | PHP analogue | Used here |
| --- | --- | --- | --- |
| `with_migrations(migrations())` | Register compiled-in migrations | `database/migrations` autoload | ✔ |
| `with_schema(laravel::db::schema!("database/schema"))` | Register schema dumps (`schema:dump`) | `schema:dump` | ✔ |
| `with_auth(\|auth, config\| ...)` | Auth guards (`auth.session::<model::Users<User>>()`) | `config/auth.php` guards | ✔ |
| `with_routing(\|routing, config\| ...)` | `.web()`, `.api()`, `.channels()`, `.health("/up")` | `bootstrap/app.php` `withRouting` | ✔ |
| `with_middleware(\|middleware, config\| ...)` | Edit `web`/`api` groups, global middleware, `trust_proxies` | `withMiddleware` | ✔ |
| `with_services(\|app\| ...)` | `app.singleton(...)`, `bind`, `instance`, `*_as` | `AppServiceProvider::register` | – |
| `booted(async \|app\| ...)` | Code after boot (eager-resolve, checks) | `AppServiceProvider::boot` | – |
| `with_providers(\|providers\| ...)` | Register package service providers | `bootstrap/providers.php` | – |
| `with_events`, `with_commands`, `with_schedule`, `with_seeders`, `with_ticks` | Manual registration (attributes usually suffice) | `EventServiceProvider`, Kernel | – |
| `with_config(\|config, env\| ...)` | Programmatic config override | n/a | – |
| `with_logging`, `with_views`, `with_errors`, `with_head` | Tune logging layers, template loader, error rendering, default `<head>` | `config/logging.php`, Handler | – |
| `for_testing(path)`, `with_env`, `with_envs`, `refresh_database()`, `seed_once(...)` | Test-only knobs | `phpunit.xml`, `RefreshDatabase` | ✔ in `src/testing.rs` |
| `run()` / `create()` | Serve or run a command / build an `Application` | `$app->handleRequest` / `createApplication` | ✔ |

---

## 3. Request lifecycle

```
TCP ──► Hyper ──► HTTP kernel
                    │  strips forwarded headers unless trusted proxy
                    │  assigns request ID, creates the Context (task-local)
                    ▼
              Global middleware (every request): trusted proxies → SecurityHeaders → TrustHosts →
                HandleCors → SpoofMethods → TrimStrings → ConvertEmptyStringsToNull
                    ▼
                 Router  ──no match──► static file in public/ ──none──► fallback route / 404
                    │ match
                    ▼
        Route-file middleware group
          web:  EncryptCookies → StartSession → PreventRequestForgery (CSRF) → HandleInertiaRequests → example_middleware
          api:  (empty by default): stateless, no session/cookies/CSRF/Inertia, URIs prefixed with /api
          (a third `routing.routes(..)` registers files in neither group, e.g. webhooks)
                    ▼
        Route's own middleware (e.g. Authenticate)
                    ▼
                 Handler  (async fn with extractor arguments → IntoResponse)
                    ▼
        Errors/panics rendered to a Response (debug page when APP_DEBUG=true)
                    ▼
        Middleware see the response in reverse order
                    ▼
        Kernel logs status + duration ──► Hyper ──► client
```

What this project wires ([src/app.rs](../src/app.rs)):

- `routing.web(routes::web::routes)` → [src/routes/web.rs](../src/routes/web.rs): `GET /` → `welcome::show`, plus a fallback 404 that opts out of CSRF with `.without_middleware::<PreventRequestForgery>()`.
- `routing.api(routes::api::routes)` → [src/routes/api.rs](../src/routes/api.rs): `GET /api/version` (JSON) and an `/api/{fallback}` 404.
- `routing.channels(routes::channels::routes)` → [src/routes/channels.rs](../src/routes/channels.rs): broadcast channel authorization; registers `POST /broadcasting/auth`.
- `routing.health("/up")` → the health check endpoint for load balancers.
- `middleware.web(|web| web.append(inertia::middleware(HandleInertiaRequests)).append(example_middleware))` appends two middleware to the `web` group.

Actual `route:list` output from this project (`route:list -v` also prints each route's middleware):

```
Method         URI                 Handler
GET|HEAD       /                   welcome::show
GET|HEAD       /api/version        Closure
POST           /broadcasting/auth  laravel::channels::Channels
GET|POST|HEAD  /_workflow/resume   laravel::url::accept        ← framework route for durable workflows
ANY            /{fallback}         Closure
ANY            /api/{fallback}     Closure
```

### Handlers are Axum handlers

A handler is an `async fn` whose arguments are **extractors** and whose return type implements `IntoResponse`. Laravel adds its own extractors on top of Axum's:

| Argument type | Gives you | PHP analogue |
| --- | --- | --- |
| `Request` | the whole request (`request.parse::<T>()`, `.query()`, `.session()`, `.ip()`, `.host()`) | `Request $request` |
| `Params` / typed path params | route parameters | `$id` controller args |
| `post: Post` | route model binding (404 if missing) | `Post $post` |
| `Valid(input): Valid<StorePost>` | validated body, **must be last argument** | `StorePostRequest $request` |
| `Query(filters): Query<PostFilters>` | lenient typed query string | `$request->query()` |
| `Authenticated(user): Authenticated<User>` | logged-in user or redirect/401 | `$request->user()` / `auth` middleware |
| `Auth<User>` | optional user (`auth.user().await?`) | `Auth::user()` nullable |
| `Inject(stripe): Inject<Stripe>` | a container service | constructor injection |
| `Section<Stripe>` | a config section | `config('services.stripe')` |
| `Session` | session store | `session()` |

Return types: `Page` (Inertia), `Json<T>`, `Redirect`, `View`, `String`, `StatusCode`, tuples, or `laravel::Result<T>` of any of those (errors are rendered by the framework). The `prelude.md` guide lists what `use laravel::prelude::*;` brings in.

---

## 4. How the framework finds your code (discovery)

This is the biggest mental shift from PHP, where everything is registered in providers or auto-discovered by scanning directories at runtime. In Rust **there is no runtime directory scan**. Discovery uses the `inventory` crate: an attribute macro emits a static registration that is collected at startup. Consequences:

1. **Rust compiles only declared modules.** A file under `src/` that is not reached by a `mod` line from `src/lib.rs` (directly or via a `mod.rs`) is not compiled, and nothing in it exists. No warning is emitted. The docs and `AGENTS.md` repeat this because it is the #1 "why doesn't my command/listener/job run" bug.
2. Things that are auto-discovered once their module is declared: `#[command]`, `#[schedule::tasks]`, `#[listener]`, `#[job]`, `#[workflow]`, `#[singleton]`, `#[bind]`, `#[flag]` (feature flags), `#[config::section]`, `Section`-derived config structs, `#[seeder]`, `#[policy]`, `#[laravel::auth::page(...)]`, `#[once]`.
3. Things that are **explicitly** wired in `src/app.rs`: route files, auth guards, middleware groups, migrations, schema dumps, providers, services registered via closures.
4. Routes are **not** discovered: they are plain function calls inside `routes(route: &mut Router)` in `src/routes/*.rs`.

[src/lib.rs](../src/lib.rs) is therefore the manifest of your application:

```rust
mod app;               // private: only configure()/create() are re-exported
pub mod config;
mod console;           // private: tests run commands by name, never import them
pub mod events;
pub mod http;
pub mod listeners;
pub mod models;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;       // seeders live outside src/ but are a normal module
pub mod testing;

pub use app::{configure, create};
```

`pub` matters: integration tests in `tests/` are separate crates that can only see `pub` items of `app`.

---

## 5. Module map (where each concern lives)

| Concern | Path | Discovered or wired | Notes |
| --- | --- | --- | --- |
| App assembly | `src/app.rs` | wired | `configure()` builder, `create()` for tests |
| Entry point | `src/main.rs` | – | mimalloc allocator + `configure().run()` |
| Module manifest | `src/lib.rs` | – | declare every module here |
| Routes | `src/routes/{web,api,channels}.rs` | wired in `with_routing` | functions taking `&mut Router` / `&mut Channels` |
| Handlers | `src/http/handlers/<resource>.rs` | referenced from routes | one module per resource, CRUD verb functions |
| Middleware | `src/http/middleware/` | wired in `with_middleware` or per route | `#[middleware] async fn(req, next)` or `impl inertia::Middleware` |
| Models (+ policy + factory) | `src/models/<model>.rs` | `#[model]`, `#[policy]`, `#[factory]` | re-exported from `src/models/mod.rs` |
| Config sections | `src/config/*.rs` | `#[config::section]`, `derive(Section)` | `database.rs`, `cors.rs`, `services.rs` |
| Console commands + schedule | `src/console/` | `#[command]`, `#[schedule::tasks]` | private module |
| Events / listeners | `src/events/`, `src/listeners/` | `derive(Event)`, `#[listener]` | |
| Migrations | `database/migrations/*.rs` | `laravel::db::migrations!` + `build.rs` | compiled into binary |
| Schema dumps | `database/schema/` | `laravel::db::schema!` | produced by `schema:dump` |
| Seeders | `database/seeders/mod.rs` | `#[seeder(default, ...)]` | mounted via `#[path]` in lib.rs |
| Test bootstrap | `src/testing.rs` | – | `for_testing`, env overrides, `refresh_database()` |
| Tests | `tests/*.rs` | – | each file = one crate, `use laravel::testing::prelude::*` |
| Frontend | `resources/js`, `resources/css`, `resources/views`, `resources/images` | Vite | built to `public/build/` |
| Future modules (docs' conventions) | `src/jobs/`, `src/workflows/`, `src/mail/`, `src/notifications.rs`, `src/policies/` (or beside models), `src/services/`, `src/actions/`, `src/features.rs`, `src/rules/`, `src/support/` | attributes | add `pub mod` to lib.rs |

See [02-directory-structure.md](02-directory-structure.md) for a file-by-file walkthrough.

---

## 6. Cross-cutting concepts you will meet everywhere

### `laravel::Result<T>` and `laravel::Error`
Handlers return `laravel::Result<T>`; `?` propagates database, validation, HTTP client errors, and the framework renders them (422 for validation, 404 for missing model binding, 500 with debug page locally). `laravel::abort(404)`, `abort_if`, `abort_unless`, `abort_with`, and `option.or_abort(422)?` replace PHP's `abort()`. `.context("...")` adds error context. `laravel::report(err)` reports without aborting. The prelude deliberately does **not** import `Result`/`Error` so they don't shadow Rust's.

### The Context (task-local request scope)
Every request, command, job and test runs inside a Tokio task-local **Context** holding the application and per-request values. This is why free functions like `laravel::config()`, `laravel::resolve::<T>()`, `laravel::url::route(...)`, `laravel::now()` work without passing `$app` around. `laravel::context::add("tenant", ...)` attaches values that appear on every log line; `#[laravel::once]` memoizes per request. **Spawning with `tokio::spawn` loses the context**; use `laravel::task::spawn`.

### Time
Always `laravel::now()` (returns a `ZonedDateTime` in UTC from the `jiff` crate, re-exported as `laravel::time`; store instants in columns as `Timestamp`), never `SystemTime::now()`, so tests can `app.travel(25.hours())`. Durations read as `5.minutes()`, `30.seconds()` via the `ToSpan` trait.

### Services are shared
A singleton lives for the whole process. Fields must hold only process-wide state; per-request data is passed as method arguments. Mutation through `&self` needs `AtomicU64`, `Mutex`, etc. Holding a `std::sync::Mutex` across an `.await` makes a handler fail to compile ("this function can't handle requests"); `#[laravel::routing::debug_handler]` explains why.

### Serialization
Models, props, JSON responses use `serde`. `#[model]` already derives `Serialize`; `#[serde(skip)]` hides fields (this is why `password` and `remember_token` on `User` are skipped: `PasswordHash` and `RememberToken` intentionally do not implement `Serialize`, so forgetting the attribute is a compile error, not a leak).

---

## 7. The current state of this project

| Item | State |
| --- | --- |
| Framework | `laravel-rust = "0.2"` resolved to **0.2.0** with features `database-mysql`, `redis`, `sqs` |
| Rust toolchain | `cargo 1.100.1`, `rustc 1.100.1` (framework requires ≥ 1.99). Cargo is in `~/.cargo/bin`, which this shell did not have on `PATH`. |
| Node | v22.22.1 (package.json requires `^22.18.0 \|\| ^24.11.0 \|\| >=26`) |
| `laravel` CLI | **not installed**; use `cargo run -- <command>` |
| Build | A debug binary already exists at `target/debug/portfolio`; `cargo run -- list` and `route:list` work |
| `.env` | Present, identical to `.env.example` except `APP_KEY` is set |
| Database | `.env` points at `mysql://root@127.0.0.1/laravel`, which has no password. MySQL is listening on 127.0.0.1:3306 but refuses `root` (`Access denied`), so `migrate`, `cargo test`, and the welcome page's session will fail until `DATABASE_URL` carries valid MySQL credentials |
| Git | The `portfolio` directory is **not** a git repository |
| Frontend | `node_modules/` installed; `public/build/` not yet built (`npm run build` or `npm run dev` needed) |
| Tests | `tests/welcome.rs` and `tests/api.rs` (not yet run here because of the database) |
| Agent docs | `AGENTS.md` (imported by `CLAUDE.md`) + 8 skills in `.agents/skills/` |

---

## 8. Reading order for this documentation set

1. [02-directory-structure.md](02-directory-structure.md) – every file in the skeleton, explained.
2. [03-foundation-config-container-errors.md](03-foundation-config-container-errors.md) – builder, config, container, context, errors, logging.
3. [04-routing-handlers-middleware.md](04-routing-handlers-middleware.md) – the HTTP layer.
4. [05-validation-and-input.md](05-validation-and-input.md) – typed input.
5. [06-database-migrations-queries.md](06-database-migrations-queries.md) and [07-models-relationships-factories.md](07-models-relationships-factories.md) – the data layer.
6. [08-auth-and-security.md](08-auth-and-security.md).
7. [09-queues-events-scheduling-workflows-console.md](09-queues-events-scheduling-workflows-console.md) – background work and CLI.
8. [10-frontend-inertia-views-templates.md](10-frontend-inertia-views-templates.md).
9. [11-testing.md](11-testing.md).
10. [12-cache-storage-http-client-features-utilities.md](12-cache-storage-http-client-features-utilities.md) and [13-mail-notifications-broadcasting-websockets-packages.md](13-mail-notifications-broadcasting-websockets-packages.md).
11. [14-developer-workflow-cli-deployment.md](14-developer-workflow-cli-deployment.md) – daily commands, CI, deployment.
12. [15-php-to-rust-cheatsheet.md](15-php-to-rust-cheatsheet.md) – one-page translation table and Rust-language notes for a PHP developer.

---

## 9. Observations and discrepancies found during the investigation

These came out of cross-checking the bundled 0.2.0 guides against this project's code, `AGENTS.md`, and the skills. None is a bug in the skeleton; they are things to know before building on it.

**Project vs. docs**
- `.agents/skills/writing-laravel-rust-apps/SKILL.md` says to register "scheduled tasks" in `src/app.rs`. The docs and the skeleton put the schedule in `src/console/mod.rs` via `#[schedule::tasks]`, discovered by attribute. Services, commands, listeners, and config sections are likewise discovered, not registered in `app.rs`.
- `src/lib.rs` keeps `console` private. The scheduling and testing guides' pattern of calling scheduled functions from tests (`app::console::...`) needs `pub mod console;` first.
- The testing skill's example path `tests/jobs/process_post.rs` would not compile as a test: Cargo only builds `tests/*.rs` and `tests/<dir>/main.rs`. Use flat files like `tests/process_post_job.rs`.
- `User.id` is `u64` in the skeleton while every guide sample uses `i64`. Both are supported; keep foreign keys (`user_id: u64`) consistent with the model.
- The `laravel:restarted` browser event handled in `resources/js/app.tsx` is not described in the docs; only the behaviour ("the browser refreshes once the server is back") is.
- The `.env.example` has commented `OTEL_EXPORTER_OTLP_*` lines and `src/config/services.rs` defines a `Sentry` section, but the `opentelemetry` Cargo feature is not enabled and nothing consumes the section. Both are placeholders.
- `.env.example` lists `AWS_*` variables (shared with the enabled `sqs` queue driver), but the `s3` storage feature is **not** enabled; `FILESYSTEM_DISK=s3` would need a `Cargo.toml` change.
- No `features` table migration exists and no `FEATURE_STORE` is set; the default store is `database`, so the first `#[flag]` check in a non-test environment would fail until `laravel::feature::table!()` is added as a migration. Tests are unaffected (`FEATURE_STORE=memory`).
- `laravel::workflow::tables!()` is not among the starter migrations; add it before using durable workflows (the `/_workflow/resume` route is registered regardless).
- `inertia.md` says live props need `@inertiajs/react` 3.11+; `package.json` pins `^3.8.0`.
- `src/routes/channels.rs` authorizes `example-channel` for everyone (`async || true`), including guests. Replace before broadcasting anything private.
- There is no `.env.testing`; tests read `.env` plus the overrides in `src/testing.rs`. `src/testing.rs` also sets `SEARCH_ENGINE=database`, which is not in the docs' sample (harmless: the `search` feature is off).
- `storage/app/private` and `storage/app/public` are not pre-created; the disks create them on first write.
- The starter `create_users_table` migration hand-writes the `sessions` table; the skills recommend the framework macro `laravel::session::table!()` for framework-owned tables. Either works, but a new app would normally use the macro.
- `database/schema/` holds only `.gitkeep` until the first `schema:dump`; `src/config/` has no `redis.rs`, so Redis uses `Redis::from_env` defaults (`default` and `cache` connections).

**Framework facts that differ from what a PHP developer expects**
- Mail transports are `log`, `resend`, `ses` (feature), `failover`, or custom. **There is no SMTP transport.** SMS is Telnyx only. Broadcasting drivers are `reverb`, `log`, `discard` (no Pusher/Ably).
- Notifications have `mail`, `sms`, `slack` channels; no `database` or `broadcast` notification channel is documented.
- Cache stores: `memory`, `database`, `redis`, `failover`, `discard`. No file store, no tags, no Memcached. Every write needs a TTL span.
- No model-layer soft deletes, accessors/mutators, global scopes, `save()` or factory `make()`; `schema` only offers a `soft_deletes()` column helper. Bulk `insert`/`upsert` skip model hooks and events.
- Password reset tokens live in the **cache**, not a `password_reset_tokens` table. Verification and reset mail is queued, so a worker must run.
- No Sanctum-style token issuance; stateless auth is an `impl RequestGuard` on a `#[singleton]` plus `Authenticate::via::<Guard>()`.
- `auth.attempt(...)` failing yields a validation error (422 on `email`), not `false`.
- Tests need a real MySQL server reachable at `DATABASE_URL`; `refresh_database()` creates numbered copies of the database per test, so the DB role needs `CREATE DATABASE`. Copies persist and are rebuilt when application code changes (`touch src/app.rs && cargo test` forces it).
- HTTP client responses with non-2xx status are `Ok` until you call `ensure_successful()`.
- Database connections are **sticky** by default since 0.2.0 (`DB_STICKY=false` to disable).
