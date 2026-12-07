# Foundation: Application Builder, Configuration, Service Container, Context, Errors & Logging

This document explains how a Laravel for Rust application (`laravel-rust` 0.2.0, imported as `laravel::`) is assembled at startup, where its settings come from, how shared services are registered and resolved, what the per-request "context" is, and how errors and logs flow out of a handler. It is written for someone who knows Laravel PHP well and is new to Rust, and it describes only what the framework's bundled docs describe, tied to the starter files in this repository.

Everything here is drawn from the version-matched guides shipped inside the crate (`lifecycle.md`, `configuration.md`, `container.md`, `context.md`, `errors.md`, `logging.md`, `tracing.md`, plus `structure.md`, `packages.md`, `prelude.md`, `testing.md` for cross-references). Section 7 lists the exact anchors.

---

## 1. Coming from Laravel PHP

| Laravel PHP | Laravel for Rust (this project) | Notes |
| --- | --- | --- |
| `bootstrap/app.php` → `Application::configure()->withRouting()->withMiddleware()` | `src/app.rs` → `Application::configure().with_routing(..).with_middleware(..)` returning `ApplicationBuilder` | Same shape. `src/main.rs` calls `app::configure().run()`. |
| `public/index.php` / `artisan` | `src/main.rs` (`fn main() -> ExitCode { app::configure().run() }`) | One binary serves HTTP **and** runs console commands (`laravel migrate`, `cargo run -- migrate`). |
| `config/*.php` returning arrays | `#[config::section] fn name(env: &Env) -> SomeSection` in `src/config/*.rs` | Typed structs; a misspelled key is a compile error. |
| `config('app.name')` | `laravel::config().app.name` | Field access on a typed struct, not string paths. |
| Custom `config/services.php` keys (`config('services.stripe.key')`) | `#[derive(Section)] struct Stripe { #[env("STRIPE_KEY", required)] key: String }` in `src/config/services.rs`; read with `Section<Stripe>` or `laravel::config().section::<Stripe>()` | **New:** sections are discovered by attribute; no registration. |
| `env('FOO', 'default')` inside config files | `env.get("FOO").unwrap_or(default)` / `env.require("FOO")` on the `Env` argument | `env.get` is typed (`u64`, `bool`, `Option<String>`, enums). Invalid values stop startup with a list of every problem. |
| `.env`, `.env.testing` | `.env`, `.env.testing` | Same precedence: real process env wins over `.env`. `${VAR}` interpolation supported. |
| `app()->environment('local')`, `App::isLocal()` | `laravel::config().app.env.is_local()`; `matches!(env, Environment::Local \| Environment::Staging)` | `APP_ENV` unset ⇒ `production`. Tests always run as `testing`. |
| `config('app.debug')` / `APP_DEBUG` | `APP_DEBUG` (same semantics) | Debug page with causes, route, request. |
| `storage_path()`, `public_path()` | `laravel::config().app.storage_path("..")`, `.public_path("..")` | Base path from the start directory or `APP_BASE_PATH` (process env only, **not** `.env`). |
| `app()->singleton(Foo::class, fn () => ...)` | `app.singleton(async \|app\| Ok(Foo::new(..)))` inside `with_services`, or `#[singleton] async fn foo(..) -> laravel::Result<Foo>` next to the type | Lazy; built on first use; shared forever. |
| `app()->bind(Foo::class, ...)` | `app.bind(async \|_app\| Ok(Foo::new(..)))` or `#[bind]` | Fresh instance per resolution, inside the request that asks. |
| `app()->instance(Foo::class, $obj)` | `app.instance(Foo::new(0.07))` | For values you already built. |
| Binding an interface to an implementation | `app.singleton_as(async \|app\| Ok(Arc::new(Mapbox::new(..)) as Arc<dyn Geocoder>))`, `#[singleton(as = dyn Geocoder)]`, `bind_as`, `instance_as` | Requires `async-trait` for `async fn` on `dyn Trait`. The container never binds a struct's traits on its own. |
| Constructor / method injection (`public function __construct(Stripe $stripe)`) | Handler argument `stripe: Inject<Stripe>` (also in middleware, jobs, listeners, commands) | Argument-type driven. `Inject<T>` derefs to `T`. |
| `app(Foo::class)` / `resolve(Foo::class)` | `laravel::resolve::<Foo>().await?` → `Arc<Foo>` | Must `.await`; may build the service. |
| Service providers (`register`, `boot`) | For *your app*: none needed; use `with_services`, `with_config`, `booted`, … hooks on the builder. For *packages*: `impl ServiceProvider { config, register, boot }` registered via `with_providers` | App hooks always run after every provider. |
| `AppServiceProvider::boot()` | `.booted(async \|app\| { ..; Ok(()) })` | Runs once; error aborts startup. |
| `Context::add('tenant', ..)`, `Context::get()`, `Context::addHidden()` | `laravel::context::add("tenant", v)`, `context::get("tenant")`, `has`, `forget`, `add_hidden`, `get_hidden`, `forget_hidden`, `context::all()` | Task-local, per request/command/job; propagated to queued jobs. |
| `once()` memoization helper | `#[laravel::once]` on an async fn; `laravel::once(closure)`, `laravel::once_for(key, closure)` | Per-request memo, keyed by arguments. |
| `dispatch(fn() => ...)` to run work off the request | `laravel::task::spawn(async { .. })` (carries context + span) | **Footgun:** `tokio::spawn` loses the context and panics on helpers. |
| `throw new Exception`, `try/catch` | `return Err(..)` from `laravel::Result<T>`; `?` operator converts any `std::error::Error` into `laravel::Error` | No exceptions. Panics exist but are for bugs; the kernel catches them and renders 500. |
| Custom exception classes | `#[derive(Debug, thiserror::Error)] enum PaymentError { #[error("..")] .. }`; add `#[derive(Status)]` + `#[status(409)]` for an HTTP status | `thiserror` is already in `Cargo.toml`. |
| `abort(404)`, `abort_if`, `abort_unless` | `laravel::abort!(404)` macro (returns immediately), `laravel::abort(404)` fn (builds an `Error`), `laravel::abort_with(503, "msg")`, `laravel::abort_if(cond, 403)?`, `laravel::abort_unless(..)?` | Status may be a number or `StatusCode`. |
| `->firstOrFail()`, `optional()->or404` | `User::find_or_fail(id).await?` (404 via `ModelNotFound`), `User::find(id).await?.or_abort(404)?` | `OrAbort` trait comes from the prelude. |
| `report($e)` | `laravel::report(error)` | Logs + reporters; skips non-5xx "expected outcomes". |
| `Handler::$dontReport`, `->dontReport()` | `errors.dont_report::<client::Error>()` inside `with_errors` | |
| `$this->renderable(fn (PaymentError $e, $request) => ...)` | `errors.render(\|error: &PaymentError, request, status\| -> Option<Response>)` | `None` falls back to default rendering. |
| `$this->reportable(...)` | `errors.report(\|error: &PaymentError\| ..)`, `errors.report_all(\|error\| ..)` | |
| `$dontFlash` | `errors.dont_flash(["ssn", "card.number"])` | `password*` fields never flash. |
| `resources/views/errors/404.blade.php` | `resources/views/errors/404.html`, `4xx.html`, `5xx.html`; or Inertia `error_page()` returning `Some("Error")` | This project uses the Inertia `Error` page (`src/http/middleware/handle_inertia_requests.rs`). |
| Exception context (`->context()` on exceptions) | `.context("msg")` / `.with_context(\|\| format!(..))` on any `Result` (`ErrorContext` trait from prelude) | Developer-facing; never shown to users outside debug. |
| `Log::info('..', ['id' => $id])` | `tracing::info!(post.id = post.id, "Post published")` | `tracing` crate macros; structured fields, not arrays. |
| `config/logging.php` channels (`stack`, `daily`, `stderr`) | `LOG_CHANNEL=stderr,daily`, `LOG_LEVEL`, `LOG_FORMAT=text\|json`, `LOG_DAILY_LEVEL`; or `src/config/logging.rs` with `Logging { channels: vec![LogChannel::stderr(), LogChannel::daily()..], ..Logging::from_env(env) }` | Only `stderr`, `stdout`, `daily` channels exist. |
| `Log::withContext([...])` | `laravel::context::add(..)` — automatically attached to every log line | Same mechanism as the Context. |
| Request ID (`X-Request-Id` via middleware packages) | Built in: every response carries `X-Request-Id`; handler arg `id: RequestId` | |
| Telescope / Pulse / APM | OpenTelemetry tracing via the `opentelemetry` Cargo feature + `OTEL_*` env vars; `#[tracing::instrument]` for your own spans | **New.** Not enabled in this project yet (see §3.9). |
| Sentry Laravel SDK | `sentry` crate + `with_logging(\|logging, _\| logging.layer(sentry::integrations::tracing::layer()...))` + `booted` hook to init | |
| `Facades` (`Cache::`, `Mail::`) | Module helpers (`laravel::mail::to(..)`, `laravel::config()`), which read the Context | No facades; no global mutable state. |
| Global helpers that work anywhere (`config()`, `route()`) | Same (`laravel::config()`, `laravel::url::route`) **but** only inside the Context (request, command, job, `Application::scope`, `laravel::task::spawn`, tests taking `Application`) | Service providers read `app.config()` instead because the Context doesn't exist yet. |
| Container "contextual binding" (`when(..)->needs(..)->give(..)`) | No equivalent documented | Use `bind` + context values, or distinct types. |
| `app()->make()` with runtime parameters | No equivalent documented | Factories receive only the container. |
| Container tagging (`tag()`, `tagged()`) | No equivalent documented | |
| Auto-resolving unregistered concrete classes | No equivalent — every `Inject<T>` must have a registration | |

---

## 2. Startup: `ApplicationBuilder` and the boot order

### 2.1 Entry points in this project

`src/app.rs` describes the application; nothing runs until `run()`:

```rust
// src/app.rs (this project)
use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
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

pub fn create() -> Application {
    configure().create()
}
```

`src/main.rs` runs it (and installs mimalloc as the global allocator):

```rust
fn main() -> ExitCode {
    app::configure().run()
}
```

`src/lib.rs` is the crate root (`[lib] name = "app"` in `Cargo.toml`, so tests write `use app::models::User`). It declares every module that exists. `src/testing.rs` builds the *same* application for tests via `crate::configure().for_testing(env!("CARGO_MANIFEST_DIR")).with_envs([...]).refresh_database()`.

### 2.2 The `with_*` hooks

All hooks live on the builder returned by `Application::configure()`. The second closure argument, where present, is the finished configuration (`config`), so a hook may read `config.app.env` to decide what to register.

| Hook | Closure shape (as the docs show it) | Purpose |
| --- | --- | --- |
| `with_providers(\|providers\| providers.add(Pkg::Provider))` | one arg | Register third-party package providers. Order matters; later wins. |
| `with_config(\|config, env\| { config.session.lifetime = 2.hours().into(); config.set(PostmarkConfig{..}); config.section_mut::<X>().field = v; })` | `(config, env)` | Mutate the typed config in code, override a package's section. |
| `with_services(\|app\| { app.singleton(..); app.bind(..); app.instance(..); app.singleton_as(..); app.mail().extend(..) })` | one arg: the registrar | Register container services and custom drivers. |
| `with_routing(\|routing, _\| routing.web(..).api(..).channels(..).health("/up"))` | `(routing, config)` | Route files. Used in this project. |
| `with_middleware(\|middleware, _\| middleware.web(\|web\| web.append(..)))` | `(middleware, config)` | Global / `web` / `api` groups. Used in this project. |
| `with_auth(\|auth, _\| auth.session::<model::Users<User>>())` | `(auth, config)` | Guards. Packages cannot do this; only the app. Used in this project. |
| `with_migrations(migrations())`, `with_schema(laravel::db::schema!("database/schema"))` | values | Embed migrations/schema at compile time. Used in this project. |
| `with_events(\|events, _config\| events.listen(async \|event: Event<OrderPlaced>\| ..))` | `(events, config)` | Closure listeners (attribute `#[listener]` fns are discovered automatically). |
| `with_commands(\|commands, _config\| commands.add::<PublishPost>())` | `(commands, config)` | Struct commands (attribute `#[command]` fns are discovered automatically). |
| `with_schedule`, `with_ticks(\|ticks, _\| ticks.every(10.seconds(), f))`, `with_views(\|views, config\| views.share(..))`, `with_head(\|head, config\| head.defaults(..))` | `(x, config)` | Scheduler, ticks, view data, default `<head>`. |
| `with_errors(\|errors, config\| { errors.status::<T>(503); errors.report(..); errors.render(..); errors.respond(..); errors.dont_report::<T>(); errors.dont_flash([..]) })` | `(errors, config)` | Error handler customization (§3.7). |
| `with_logging(\|logging, _\| { logging.layer(..); logging.tracer_provider(..) })` | `(logging, config)` | Extra `tracing` layers, custom OTel provider (§3.9). |
| `booted(async \|app\| { app.resolve::<Stripe>().await?; Ok(()) })` | async, container | Runs once after every provider's `boot`. Error ⇒ app does not start. |
| Testing only: `for_testing(dir)`, `with_env(k, v)`, `with_envs([..])`, `refresh_database()`, `create()` | | Used in `src/testing.rs`. |

### 2.3 The order Laravel assembles the application (both `run` and tests)

From `lifecycle.md`:

1. **Configuration.** Environment variables and `.env` are read. Each package provider's `config` method sets defaults, **then** your `#[config::section]` files in `src/config/` run (and your `with_config` closure), so your values override a package's.
2. **Providers register.** Each provider's `register` adds services, routes, middleware, commands.
3. **Your application registers.** Laravel discovers your `#[singleton]`/`#[bind]` services, `#[listener]`s, `#[command]`s, `#[schedule::tasks]`, `#[derive(Section)]` config sections — by attribute, in any *declared* module. Then your `with_services`, `with_routing`, `with_middleware`, … closures run, **after every provider**, regardless of where `with_providers` sits in the chain.
4. **Laravel checks the result.** An invalid env var, two conflicting routes, or a scheduled command that does not exist stops the application and lists every problem.
5. **Boot.** Every provider's `boot` runs, then your `booted` callbacks. Boot happens once, before the first request or command. Boot hooks that return `Err` stop the application.
6. **Serve or run a command.** `run` serves on `127.0.0.1:8000` by default, or runs the named console command (`laravel route:list`) with the same configuration and services.

Booting does **not** construct services. Each service is built the first time something asks for it (`Inject<T>`, `laravel::resolve`), then shared.

### 2.4 Per-request path (summary)

Kernel (strip untrusted forwarded headers, assign request ID, create the Context) → global middleware (trusted hosts, CORS, string trimming; method spoofing happens before routing) → router (no match ⇒ `public/` file ⇒ fallback route ⇒ 404) → route-file group middleware (`web`: cookies, session, CSRF, plus this project's `HandleInertiaRequests` and `example_middleware`; `api`: empty) → route middleware → handler. On the way out: a handler `Err` or panic is rendered to a response *before* middleware see it; the kernel logs status and duration.

---

## 3. Concepts in detail

### 3.1 `.env` and environment parsing

- `.env` is read from the directory the process starts in. Real process environment variables take precedence over `.env`.
- Quoting rules: double quotes for values with spaces; `${NAME}` references another variable; single quotes keep a literal `$`.

```ini
APP_NAME="My Application"
MAIL_FROM_NAME="${APP_NAME} Support"
DATABASE_URL='postgres://app:s3cr$t@127.0.0.1/app'
```

- `APP_ENV`: `local` on your machine, `production` on servers; unset ⇒ `production`. Production makes destructive commands confirm and only answers requests for the `APP_URL` host and subdomains.
- `APP_DEBUG`: detailed debug page and JSON error details when `true`. Must be `false` in production.
- `APP_BASE_PATH`: only honored from the *process* environment (systemd `WorkingDirectory=`, container `WORKDIR`), never from `.env`.
- Tests read `.env.testing` if present, else `.env`, then apply `src/testing.rs` overrides; missing `APP_KEY` gets a fresh one.

This project's `.env.example` sets `APP_ENV=local`, `APP_DEBUG=true`, `APP_URL=http://localhost:8000`, `LOG_CHANNEL=stderr`, `LOG_LEVEL=info`, `DB_CONNECTION=postgres`, `DATABASE_URL=postgres://postgres@127.0.0.1/laravel`, and uses `${REVERB_*}` interpolation for the `VITE_REVERB_*` variables. It also carries two commented `OTEL_EXPORTER_OTLP_TRACES_*` lines for Sentry; see §3.9 for why they are inert today.

### 3.2 Configuration files: `#[config::section]` and `Env`

A configuration file is a function marked `#[config::section]` that receives `&Env` (optionally) and returns one of the framework's section structs. This project ships three:

```rust
// src/config/database.rs (this project)
use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    database
        .add_connection(
            "postgres",
            ConnectionConfig::new("postgres://postgres@127.0.0.1/laravel"),
        )
        .apply_env(env);

    database
}
```

`Database::from_env` reads `DB_CONNECTION`, `DATABASE_URL`, `DB_MAX_CONNECTIONS`. `apply_env(env)` on a connection lets each set `DB_*` variable replace the hard-coded setting it names, keeping the rest.

```rust
// src/config/cors.rs (this project) — a section that needs no env at all
#[config::section]
fn cors() -> Cors {
    Cors {
        paths: vec!["api/*".to_owned()],
        methods: Allowed::Any,
        origins: Allowed::Any,
        origin_patterns: Vec::new(),
        headers: Allowed::Any,
        exposed_headers: Vec::new(),
        max_age: Some(0.seconds().into()),
        credentials: false,
    }
}
```

The `Env` argument exposes:

| Method | Behavior |
| --- | --- |
| `env.get::<T>("NAME") -> Option<T>` | Parses into `u64`, `bool`, `String`, enums such as `Driver`, `Endpoint`, … Returns `None` when unset. Follow with `.unwrap_or(..)` / `.unwrap_or_default()`. |
| `env.require::<T>("NAME") -> T` | Startup fails if missing. |
| `env.is_local()` | Appears in the docs for provider/config code. |

```rust
let lifetime: u64 = env.get("SESSION_LIFETIME").unwrap_or(120);
let domain: Option<String> = env.get("SESSION_DOMAIN");
let stripe_key: String = env.require("STRIPE_KEY");
```

A bad or missing value never half-starts the app:

```text
the environment is invalid:
  - `APP_DEBUG` is set to `maybe`, which is invalid: provided string was not `true` or `false`
  - `STRIPE_KEY` is required, but isn't set
```

**Adding a config file** (e.g. `src/config/logging.rs` or `src/config/cache.rs`): create the file, then add `mod logging;` to `src/config/mod.rs`. The current `src/config/mod.rs` is:

```rust
mod cors;
mod database;
pub mod services;
```

`services` is `pub` because handlers import `crate::config::services::Sentry`; the framework sections only need to be compiled.

### 3.3 Your own sections: `#[derive(Section)]`

For app-specific settings (API keys, timeouts), define a struct deriving `Section`; each field names the variable it reads. No registration: Laravel reads it from the environment at startup because the module is declared.

```rust
// src/config/services.rs (this project today)
use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}
```

The docs' fuller example, which you would add next to `Sentry`:

```rust
use laravel::config::Section;
use laravel::time::ExactDuration;

#[derive(Clone, Section)]
pub struct Stripe {
    #[env("STRIPE_KEY", required)]
    pub key: String,

    #[env("STRIPE_ACCOUNT")]
    pub account: Option<String>,

    #[env("STRIPE_TIMEOUT", seconds, default = 10)]
    pub timeout: ExactDuration,
}
```

`#[env("NAME", ...)]` options:

| Option | Meaning |
| --- | --- |
| `required` | Startup fails without it |
| `default = ..` | Fallback value (`default = "us"`, `default = 10`, `default = true`) |
| `seconds`, `minutes` | Whole-number duration into an `ExactDuration` |
| `separator = ","` | Split into `Vec<String>` |

### 3.4 Reading configuration: `laravel::config()` and `Section<T>`

Anywhere inside the application (handler, middleware, command, job):

```rust
use laravel::prelude::*;

pub async fn show() -> String {
    let config = laravel::config();
    format!("Welcome to {}", config.app.name)
}
```

Framework sections are fields: `config.app`, `config.session`, `config.mail`, … Your own sections are read by type:

- In a handler/command/job argument: `stripe: Section<Stripe>` (derefs to the struct). `Section<App>` works for framework sections too.
- Elsewhere: `laravel::config().section::<Stripe>().key`.

```rust
use laravel::config::Section;
use laravel::http::client;
use laravel::prelude::*;
use crate::config::services::Stripe;

pub async fn store(stripe: Section<Stripe>) -> laravel::Result<Redirect> {
    client::post("https://api.stripe.com/v1/payment_intents")
        .token(&stripe.key)
        .timeout(stripe.timeout)
        .form([("amount", "2000"), ("currency", "usd")])
        .await?;

    Ok(Redirect::back())
}
```

Environment checks:

```rust
use laravel::config::app::Environment;

let environment = &laravel::config().app.env;
if environment.is_local() { /* .. */ }
if matches!(environment, Environment::Local | Environment::Staging) { /* .. */ }
```

Paths: `laravel::config().app.storage_path("app/invoices/1234.pdf")`, `.public_path("images/logo.svg")`.

**Exception:** service providers run before `laravel::config()` exists; they use the `app.config()` they are handed in `register`. The same applies to factories inside `with_services` (`app.config().section::<StripeConfig>()`).

This project already reads config this way in `src/http/middleware/handle_inertia_requests.rs`: `laravel::config().app.name.clone()` is shared with every Inertia page.

**Changing settings in tests:** `src/testing.rs` uses `with_envs([...])` for every test; for one test write a function that chains `.with_env("SESSION_LIFETIME", "5").create()` and name it in `#[laravel::test(app = short_sessions)]`.

### 3.5 Service container: `#[singleton]`, `#[bind]`, `Inject<T>`, `laravel::resolve`

**What belongs in the container:** configuration holders, external clients, shared state, trait contracts you swap in tests. Stateless domain logic should be plain `pub async fn` functions (this project's conventions put those under `src/actions/`), not empty structs registered as singletons.

**Registering in `src/app.rs`:**

```rust
Application::configure().with_services(|app| {
    // Lazy, built once, shared by every request:
    app.singleton(async |app| {
        let key = &app.config().section::<StripeConfig>().key;
        Ok(Stripe::new(key))
    });

    // Already-built value:
    app.instance(Pricing::new(0.07));

    // Fresh per resolution, may read the current request's context:
    app.bind(async |_app| {
        let tenant: Option<String> = laravel::context::get("tenant");
        Ok(TenantReports::new(tenant))
    });

    // Depends on another service — resolve returns Arc<T>:
    app.singleton(async |app| {
        let stripe = app.resolve::<Stripe>().await?;
        Ok(Checkout::new(stripe))
    });

    // Trait contract:
    app.singleton_as(async |app| {
        let token = &app.config().section::<MapboxConfig>().token;
        Ok(Arc::new(Mapbox::new(token)) as Arc<dyn Geocoder>)
    });
})
```

Factories return `laravel::Result`, so `?` works; a failing factory fails the caller and the next request retries. Registering the same type again replaces the earlier registration (so you can replace a package's service). Register `Stripe`, **not** `Arc<Stripe>`; the container already shares one instance.

**Registering next to the code (preferred as `src/app.rs` grows):**

```rust
// src/services/stripe.rs
use laravel::container::singleton;

#[singleton]
async fn stripe(config: Section<StripeConfig>) -> laravel::Result<Stripe> {
    Ok(Stripe::new(&config.key))
}

// src/services/reports.rs
use laravel::container::bind;

#[bind]
async fn tenant_reports() -> laravel::Result<TenantReports> {
    Ok(TenantReports::new(laravel::context::get("tenant")))
}

// src/services/mapbox.rs — also bound under a contract
#[singleton(as = dyn Geocoder)]
async fn mapbox(config: Section<MapboxConfig>) -> laravel::Result<Mapbox> {
    Ok(Mapbox::new(&config.token))
}
```

The function's arguments work like a handler's: `Section<T>` for config, `Inject<T>` for other services. Discovery is automatic **only** for declared modules (`pub mod services;` in `src/lib.rs`, plus `mod stripe;` in `src/services/mod.rs`).

**Trait contracts** need `async-trait = "0.1"` in `Cargo.toml` (not present yet in this project), `#[async_trait]` on the trait and each impl, and `Send + Sync` bounds:

```rust
#[async_trait]
pub trait Geocoder: Send + Sync {
    async fn locate(&self, address: &str) -> laravel::Result<Coordinates>;
}
```

**Using services:**

```rust
// Handlers, middleware, jobs, listeners, commands:
pub async fn store(stripe: Inject<Stripe>) -> laravel::Result<Redirect> {
    stripe.charge(2_000).await?;
    Ok(Redirect::back())
}

pub async fn show(geocoder: Inject<dyn Geocoder>) -> laravel::Result<String> { /* .. */ }

// Anywhere else (scheduled task, once closure, boot hook, test):
let stripe = laravel::resolve::<Stripe>().await?;   // Arc<Stripe>
```

**Eager construction at boot:**

```rust
Application::configure().booted(async |app| {
    app.resolve::<Stripe>().await?;
    Ok(())
})
```

**Shared state.** A singleton lives for the process and `Inject<T>` hands every request a shared reference. Fields hold only what *all* requests share; pass the current user into methods. Counters are `AtomicU64`; other mutable data uses a `Mutex`. Holding a `std::sync::Mutex` guard across `.await` does not compile ("this function can't handle requests"); add `#[laravel::routing::debug_handler]` to see why, release before the await, or use `tokio::sync::Mutex`.

**In this project:** `src/console/inspire.rs` is the one consumer: `#[command("inspire")] async fn inspire(console: &mut Console, inspiring: Inject<Inspiring>)` injects the framework's `laravel::foundation::Inspiring` service. There is no `src/services/` module yet and no `with_services` call.

**In tests:** `let stripe = app.swap(Stripe::fake());` replaces the service and returns an `Arc<Stripe>` for assertions; `swap_as` does the same for a contract.

### 3.6 The Context

Every request, console command, queued job, queued listener, scheduled task, and test taking `Application` runs inside its own Context: a Tokio task-local holding the application plus per-run values. Helpers such as `laravel::config()`, `laravel::url::route`, `laravel::resolve`, `laravel::now()` read from it, which is why they need no `$app` argument.

**Adding values** (good place: middleware). Every log line in that request then carries them, and queued jobs inherit them from the code that dispatched them:

```rust
use laravel::http::{Next, middleware};
use laravel::prelude::*;

#[middleware]
pub async fn identify_tenant(request: Request, next: Next) -> Response {
    let tenant = request.host().split('.').next().unwrap_or_default().to_owned();
    laravel::context::add("tenant", tenant);
    next.run(request).await
}
```

API: `context::add(key, value)` (re-adding replaces), `context::get::<T>(key) -> Option<T>`, `context::has`, `context::forget`; hidden (not logged): `add_hidden`, `get_hidden`, `forget_hidden`; `context::all()` for reporters. Values are dropped when the request ends.

**Memoizing per request:**

```rust
#[laravel::once]
pub async fn user_count() -> laravel::Result<u64> {
    User::query().count().await
}

#[laravel::once]                       // keyed by argument; args must be owned + Hash
pub async fn find_user(id: i64) -> laravel::Result<Option<User>> {
    User::find(id).await
}

// Inline:
laravel::once_for(id, async |id| User::find(id).await).await
```

The result must be `Clone` (wrap large values in `Arc`). Errors are memoized too, until the next request. Concurrent callers share one execution.

**Spawned tasks.** `tokio::spawn` starts without the Context; calling a helper inside panics with a message like:

```text
`laravel::url::to()` can only be used inside the application: while it handles a request or runs a command, in `Application::scope`, or in a task spawned with `laravel::task::spawn`
```

Use `laravel::task::spawn(async { .. })`, which carries the Context and the tracing span.

### 3.7 Errors

**The model.** Handlers and middleware that can fail return `laravel::Result<T>` (= `Result<T, laravel::Error>`). `?` converts any `std::error::Error` (and `anyhow::Error`) into `laravel::Error`. Without a status the response is `500`. The prelude deliberately does **not** export `Result`/`Error`; write `laravel::Result`, `laravel::Error`.

```rust
pub async fn show(Params(id): Params<i64>) -> laravel::Result<Json<User>> {
    let user = User::find_or_fail(id).await?;   // 404 via ModelNotFound, 500 on DB failure
    Ok(Json(user))
}

// One-off error without a type (a 500 failure; message logged, "Server Error" shown):
return Err(laravel::Error::msg("the import file has no header row"));
```

**Two classes of error, decided by status:**

| Class | Status | Reported (logged + reporters)? | Message shown to users? |
| --- | --- | --- | --- |
| Failure | `5xx` | Yes, at `error` level | No: `"Server Error"` unless `APP_DEBUG=true` or raised with `abort_with` |
| Expected outcome | non-`5xx` (`404`, `403`, `422`, …) | No | JSON includes the message; HTML page shows the status (and the message for `403`) |

**Your own error types** with `thiserror` (already a dependency), optionally with HTTP statuses:

```rust
use laravel::errors::Status;

#[derive(Debug, thiserror::Error, Status)]
pub enum PaymentError {
    #[error("The card was declined: {reason}")]
    #[status(402)]
    Declined { reason: String },

    #[error("The amount {0} is below the minimum")]
    #[status(422)]
    BelowMinimum(u64),

    #[error("The receipt couldn't be saved")]
    Receipt(#[from] std::io::Error),      // no #[status] ⇒ 500
}

#[derive(Debug, thiserror::Error, Status)]
#[error("This time slot is already booked")]
#[status(409)]
pub struct BookingConflict;
```

`#[status(..)]` accepts a number or a `StatusCode` constant. For a foreign type you cannot derive on, map it in `with_errors`: `errors.status::<laravel::db::sqlx::Error>(503);`. For one occurrence: `Err(laravel::Error::new(409, BookingConflict))`.

**Aborting:**

```rust
laravel::abort!(404);                                   // returns from the handler now
laravel::abort!(StatusCode::FORBIDDEN);
laravel::abort!(409, "The name `{}` is taken.", user.name);

laravel::abort_if(post.user_id != user.id, 403)?;       // fail when true
laravel::abort_unless(user.is_admin, 403)?;             // fail when false

let user = User::find(id).await?.or_abort(404)?;        // Option -> Error (OrAbort, prelude)

return Err(laravel::abort(429).with_header("retry-after", "60"));   // build, then return
return Err(laravel::abort_with(503, "We're upgrading. Back in a minute."));  // message reaches clients even for 5xx
```

This project's route files already use the function form as a fallback: `route.fallback(async || laravel::abort(404))` in `src/routes/web.rs` and `src/routes/api.rs`.

**Adding developer context** (logged, shown on the debug page, never in normal responses; keeps type, status, and location):

```rust
use laravel::prelude::*;   // ErrorContext trait

let license = tokio::fs::read_to_string("license.txt")
    .await
    .context("the license can't be read")?;

let post = Post::find_or_fail(id)
    .await
    .with_context(|| format!("the post `{id}` can't be loaded"))?;
```

**Invalid input discovered in a handler:** `laravel::validation::invalid!(email => "That email is already invited.")` produces an `InvalidInput` error; browsers redirect back with errors and old input, APIs get `422` JSON.

**Report and carry on:** `laravel::report(error)` logs the failure with request context and passes it to reporters, then your code continues (e.g. render a page without recommendations). It ignores expected outcomes.

**Panics** are caught per request, logged with file:line, rendered as `500`; the server keeps running. Return `Result`s for anticipated failures.

**Rendering.** Requests that want JSON, and every `api` route, get `{"message": "..."}`. Others get an HTML page named after the status in `resources/views/errors/404.html`, `4xx.html`, `5xx.html` (receiving `status`, `message`) — or, with Inertia, the component returned by `error_page()`. This project uses the latter:

```rust
// src/http/middleware/handle_inertia_requests.rs (this project)
impl inertia::Middleware for HandleInertiaRequests {
    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
```

The `Error` page component receives an `error` prop with `status` and `message`.

**Customizing the handler** — `with_errors` in `src/app.rs` (this project has no `with_errors` yet):

```rust
Application::configure().with_errors(|errors, config| {
    errors.status::<laravel::db::sqlx::Error>(503);

    errors.report(|error: &PaymentError| { /* send to tracker */ });
    errors.report_all(|error| { /* every failure, as laravel::Error */ });
    errors.dont_report::<laravel::http::client::Error>();

    errors.render(|error: &PaymentError, request, status| {
        let PaymentError::Declined { reason } = error else { return None };
        if request.wants_json() {
            return Some((status, Json(json!({ "message": error.to_string(), "reason": reason }))).into_response());
        }
        let page = request.inertia()?.render("Billing/CardDeclined", props! { reason => reason });
        Some((status, page).into_response())
    });

    errors.respond(|response, _error, _request| response.with_header("cache-control", "no-store"));

    errors.dont_flash(["ssn", "card.number", "card.cvc"]);
})
```

Renderers must set the status themselves, or the response is `200`. The app's `with_errors` runs after all providers, so its statuses override a package's and its renderers run first.

**Inspecting a `laravel::Error`** (reporters, responders, tests): `status()`, `is::<T>()`, `downcast_ref::<T>()`, `chain()`, `location()`.

**Testing errors:** `assert_error::<PaymentError>()`, `assert_reported::<T>()`, `assert_not_reported::<T>()`, `assert_nothing_reported()` on a `TestResponse`.

### 3.8 Logging

Laravel builds on the `tracing` crate; every crate that uses `tracing` (SQLx, packages) writes to the same channels in the same format.

**Environment configuration**

| Variable | Sets | Default |
| --- | --- | --- |
| `LOG_LEVEL` (or `RUST_LOG`, which wins) | Minimum level: `trace`, `debug`, `info`, `warn`, `error`, `off`; supports per-target filters `info,app=debug,sqlx=warn` | `info` |
| `LOG_FORMAT` | `text` or `json` | `text` |
| `LOG_CHANNEL` | `stderr`, `stdout`, `daily` (rotating file in `storage/logs`), comma-separated | `stderr` |
| `LOG_DAILY_LEVEL`, `LOG_STDERR_LEVEL`, `LOG_STDOUT_LEVEL` | A channel's own level | `LOG_LEVEL` |
| `LOG_DAILY_DAYS` | Files to keep (`0` = all) | `14` |

Per-channel *format* needs code. Channels configured in code replace `LOG_CHANNEL` and ignore `LOG_<CHANNEL>_LEVEL`:

```rust
// src/config/logging.rs  (+ `mod logging;` in src/config/mod.rs)
use laravel::config::logging::{LogChannel, LogFormat, Logging};
use laravel::config::{self, Env};

#[config::section]
fn logging(env: &Env) -> Logging {
    Logging {
        channels: vec![
            LogChannel::stderr(),
            LogChannel::daily().level("warn").format(LogFormat::Json),
        ],
        ..Logging::from_env(env)
    }
}
```

**Writing messages**

```rust
tracing::trace!("Checking the post's tags");
tracing::debug!("Looking up the user");
tracing::info!("Post published");
tracing::warn!("The mail provider is slow");
tracing::error!("The welcome email couldn't be sent");

// Structured fields (numbers, strings, bools directly; % for Display, ? for Debug):
tracing::info!(post.id = post.id, user.id = user.id, "Post published");
tracing::warn!(%user.email, ?user.email_verified_at, "The welcome email bounced");
```

This project's `src/listeners/mod.rs` already does this: `tracing::info!(id = event.id, "Example event received");`.

**What every line carries automatically.** Each request runs inside a `request` span with `id`, `method`, `path`, `route`; commands get a `command` span; scheduled tasks `scheduled_task`; jobs `job`. Context values added with `laravel::context::add` appear after the fields (text) or under `context` (JSON). The `X-Request-Id` header is added to every response (and preserved if a proxy sent one); read it in a handler with an `id: RequestId` argument (`laravel::http::RequestId`).

Text line example:

```text
INFO request{id=4bf92f… method=POST path=/posts/42/publish route=/posts/{post}/publish}: app::http::handlers::posts: Post published post.id=42 user.id=7 tenant="acme"
```

JSON lines have `time`, `level`, `message`, `target`, a `request`/`job`/… object, `fields`, `context`, and `error` (type, location, causes) for failures; with OTel enabled also `trace_id`/`span_id`.

**Errors and panics.** Only `5xx` failures are logged (at `error`); `404`s and validation failures are not. Use `errors.dont_report::<T>()` to silence a specific server error.

**Framework targets** (mostly `debug`, so quiet at `info`): `laravel::request` (`info` only when `APP_ENV=local`, else `debug`), `laravel::console`, `laravel::queue`, `laravel::workflow` (`warn`), `laravel::http::client`, `laravel::cache`, `laravel::redis`, `laravel::mail`, `laravel::view`, `sqlx::query` (slow statements at `warn`). Example: `LOG_LEVEL=info,laravel::cache=debug,sqlx::query=debug`.

**Sending logs elsewhere** — a `tracing` layer registered via `with_logging` (filter it; custom layers get every level by default). Sentry, per the docs:

```rust
// src/app.rs
use laravel::prelude::*;
use tracing_subscriber::Layer;
use tracing_subscriber::filter::LevelFilter;

Application::configure()
    .with_logging(|logging, _| {
        logging.layer(sentry::integrations::tracing::layer().with_filter(LevelFilter::ERROR));
    })
    .with_services(|app| {
        app.singleton(|_| async { Ok(sentry::init(sentry::ClientOptions::new())) });
    })
    .booted(|app| async move { app.resolve::<sentry::ClientInitGuard>().await.map(drop) })
```

Initialize in `booted`, not `main`, because `.env` is loaded into the process right before boot. Keeping the `ClientInitGuard` in the container flushes events on exit. Sentry's layer does not include Context values; for those, register an `errors.report_all(..)` reporter and read `context::all()`.

### 3.9 Tracing / OpenTelemetry

Enable the `opentelemetry` Cargo feature on `laravel-rust` and set standard `OTEL_*` variables; export starts as soon as an endpoint is configured:

```toml
laravel-rust = { version = "0.2", features = ["database-postgres", "redis", "sqs", "opentelemetry"] }
```

```ini
OTEL_SERVICE_NAME=storefront                     # defaults to APP_NAME
OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318 # Laravel appends /v1/traces
# or the full URL:
OTEL_EXPORTER_OTLP_TRACES_ENDPOINT=https://o123456.ingest.us.sentry.io/api/7891011/integration/otlp/v1/traces
OTEL_EXPORTER_OTLP_TRACES_HEADERS="x-sentry-auth=sentry sentry_key=your-public-key"
OTEL_RESOURCE_ATTRIBUTES=deployment.environment.name=production
OTEL_SDK_DISABLED=true                           # keep config, stop exporting (src/testing.rs sets this)
OTEL_TRACES_SAMPLER=parentbased_traceidratio
OTEL_TRACES_SAMPLER_ARG=0.1
```

Spans are emitted automatically for requests (except `/up`), commands, job attempts, scheduled tasks, ticks, background tasks, workflow runs/steps, outgoing HTTP, SQL statements (literals replaced with `?`), transactions, cache, Redis, mail, SMS. Spans never include bound parameters, Redis args, emails, phone numbers; outgoing URL query values are `REDACTED`. Request paths, cache keys and your own log messages **are** exported as written. Spans are batched and exported in the background; a down collector never blocks requests. W3C `traceparent` is honored inbound and sent outbound; jobs continue the dispatcher's trace; `TRACEPARENT`/`TRACESTATE` env vars propagate to `exec`/`shell` children.

Your own spans:

```rust
#[tracing::instrument(skip_all, fields(user.id = user.id))]
pub async fn popular_posts(user: &User) -> laravel::Result<Vec<Post>> { /* .. */ }

use tracing::Instrument;
let posts = load_posts(&user)
    .instrument(tracing::info_span!("popular_posts", user.id = user.id))
    .await?;
```

`skip_all` keeps arguments (e.g. emails) out of attributes. Spans at `debug` and above are exported; `trace_span!` is not. `laravel::task::spawn` inherits the span; `tokio::spawn` does not.

A custom provider replaces the `OTEL_*` exporter:

```rust
.with_logging(|logging, _| {
    let provider = SdkTracerProvider::builder()
        .with_batch_exporter(opentelemetry_stdout::SpanExporter::default())
        .build();
    logging.tracer_provider(provider);
})
```

It is installed before the Tokio runtime starts, so exporters needing a runtime at init (OTLP over gRPC) panic.

**State in this project:** `Cargo.toml` enables `database-postgres`, `redis`, `sqs` but **not** `opentelemetry`. The commented `OTEL_EXPORTER_OTLP_TRACES_*` lines in `.env.example` therefore do nothing until the feature is added. `src/testing.rs` already sets `OTEL_SDK_DISABLED=true` so tests never export.

---

## 4. Where it lives in this project

| Concern | File(s) today | Where new code goes |
| --- | --- | --- |
| Application builder | `src/app.rs` (`configure()`, `create()`), `src/main.rs` | Add `with_services`, `with_errors`, `with_logging`, `with_config`, `with_providers`, `booted` to the chain in `src/app.rs`. |
| Module registry | `src/lib.rs` (`mod app; pub mod config; mod console; pub mod events; pub mod http; pub mod listeners; pub mod models; pub mod routes; pub mod seeders; pub mod testing;`) | Every new top-level directory needs a `pub mod x;` (or `mod x;`) line here. `pub` if tests must see it. |
| Framework config sections | `src/config/database.rs`, `src/config/cors.rs` | New framework sections (`logging.rs`, `cache.rs`, `session.rs`…) as `#[config::section]` fns, plus `mod x;` in `src/config/mod.rs`. |
| Your own sections | `src/config/services.rs` (`Sentry`) | Additional `#[derive(Section)]` structs next to `Sentry` (external credentials), or inside a domain module such as `src/services/stripe.rs` / `src/billing/`. |
| Environment | `.env.example` (committed), `.env` (ignored), optional `.env.testing` | Add every new variable to `.env.example` with a placeholder. |
| Container services | none yet; `Inject<Inspiring>` consumed in `src/console/inspire.rs` | `src/services/` with `#[singleton]`/`#[bind]` functions beside the type (`pub mod services;` in `src/lib.rs`, `mod stripe;` in `src/services/mod.rs`). Only use `with_services` in `src/app.rs` when you must replace a package service or register a driver. |
| Trait contracts | none | Trait + impls under `src/services/`; add `async-trait` to `Cargo.toml`. |
| Context values | none | A `#[middleware]` fn in `src/http/middleware/` (register in `with_middleware`), calling `laravel::context::add`. |
| `#[laravel::once]` memos | none | Beside the data they wrap (e.g. `src/models/mod.rs`). |
| Custom error types | none; `thiserror = "2"` in `Cargo.toml` | Project convention (`.agents/skills/writing-laravel-rust-apps/SKILL.md`): `src/support/` (by domain when it grows). Derive `thiserror::Error` and `laravel::errors::Status`. |
| Error handler customization | none | `.with_errors(\|errors, config\| ..)` in `src/app.rs`. |
| Error pages | Inertia `Error` component via `error_page()` in `src/http/middleware/handle_inertia_requests.rs`; `resources/js/pages/Error.tsx` | Edit the component, or add `resources/views/errors/{status}.html` for non-Inertia responses. |
| Logging config | `.env.example` (`LOG_CHANNEL=stderr`, `LOG_LEVEL=info`) | Env vars first; `src/config/logging.rs` only for per-channel formats. |
| Log statements | `src/listeners/mod.rs` (`tracing::info!`) | Anywhere; `tracing` is a direct dependency. |
| Tracing | `OTEL_SDK_DISABLED=true` in `src/testing.rs`; commented OTEL lines in `.env.example` | Add `"opentelemetry"` to the `laravel-rust` features in `Cargo.toml`, uncomment/set `OTEL_*` in `.env`. |
| Test overrides | `src/testing.rs` (`with_envs`, `refresh_database`) | Global overrides there; per-test factories with `app::testing::configure().with_env(..).create()`. |

---

## 5. Footguns & gotchas for a PHP developer

1. **Undeclared modules silently do nothing.** PHP autoloads any file; Rust compiles only modules reached by a `mod` line. A `#[singleton]`, `#[config::section]`, `#[derive(Section)]`, `#[listener]`, `#[command]`, or migration in a file without `mod x;` in its parent (`src/lib.rs`, `src/config/mod.rs`, `src/services/mod.rs`, …) is never seen — no warning. `structure.md` and `container.md` both call this out.
2. **Services are process-wide singletons shared by concurrent requests.** Nothing per-request may live in a singleton's fields (no "current user", no request). Use `&self` methods with the user passed in; use `AtomicU64`/`Mutex` for mutable state; keep dependencies as `Arc<T>` fields. Never hold a `std::sync::Mutex` guard across `.await`.
3. **No global mutable state, no facades.** Helpers like `laravel::config()` read a task-local Context. Outside it (plain `tokio::spawn`, a bare `fn main`, before boot) they panic with an explicit message. Use `laravel::task::spawn`, or pass values in.
4. **Service providers cannot call `laravel::config()`.** They run before the Context exists; use the `app.config()` they receive. Same for container factories: `app.config()` on the registrar argument.
5. **Config is typed and validated at startup, not at read time.** A bad `.env` value or missing `required` variable stops the process and prints *every* problem. Treat this as a feature, but expect `cargo run` to fail loudly after adding a `required` field without updating `.env`.
6. **`APP_BASE_PATH` in `.env` is ignored.** Only the process environment counts, because `.env` is located relative to the start directory.
7. **`RUST_LOG` beats `LOG_LEVEL`.** A `RUST_LOG` exported in your shell overrides what `.env` says.
8. **Channels in code replace `LOG_CHANNEL`** and ignore `LOG_<CHANNEL>_LEVEL`; set `.level(..)` per channel in `src/config/logging.rs`.
9. **Errors are values, not exceptions.** A forgotten `?` means the error is silently dropped and the compiler warns about an unused `Result`. `laravel::abort!(..)` returns from the function; `laravel::abort(..)` only builds an `Error` — remember `return Err(..)`. `abort_if`/`abort_unless` need a trailing `?`.
10. **5xx vs non-5xx changes everything.** `Error::msg(..)` is a 500: it is logged and reported, and users see "Server Error" unless debug is on. A `#[status(4xx)]` error is never logged. Choose the status deliberately; use `abort_with` when a 5xx message must reach clients.
11. **`.context(..)` is for developers.** It appears in logs and the debug page, never in user responses, so it is safe to include IDs and tenant names there.
12. **Renderers must set the status.** `Some(Json(..).into_response())` without `(status, ..)` yields `200 OK`.
13. **`APP_DEBUG=true` leaks internals.** Stack traces, request data, causes. `.env.example` turns it on for local work; production must set `false`.
14. **The prelude does not export `Result`/`Error`.** Write `laravel::Result<T>` and `laravel::Error`. Methods such as `or_abort`, `.context`, `5.minutes()` are trait methods — they exist only in files with `use laravel::prelude::*;`.
15. **`Inject<T>` has no auto-wiring.** Unlike PHP's reflection-based `make()`, every `Inject<T>` needs a registration (`#[singleton]`, `#[bind]`, `with_services`). A struct's traits are never bound automatically; `Inject<dyn Geocoder>` needs `singleton_as`/`bind_as`/`#[singleton(as = ..)]`.
16. **Boot does not build services.** A failing factory surfaces on the first request that needs it. Resolve critical services in `booted` to fail fast.
17. **Tracing spans export paths, cache keys, and your log messages verbatim.** Don't put secrets in any of them.
18. **`tokio::spawn` loses the Context and the span.** Queries inside it land in separate traces, `once` recomputes, helpers panic. Use `laravel::task::spawn`.
19. **Each test gets its own application and configuration.** Don't share a booted `Application` between tests; `with_env` changes one variable and leaves the rest of `.env` + `src/testing.rs` intact.

---

## 6. Docs references

All paths relative to `/home/felipe/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-0.2.0/docs/`.

| Guide | Anchors used |
| --- | --- |
| `lifecycle.md` | `#creating-the-application`, `#booting`, `#the-kernel`, `#global-middleware-and-routing`, `#the-route`, `#sending-the-response`, `#focus-on-service-providers` |
| `configuration.md` | `#environment-configuration`, `#determining-the-current-environment`, `#config-files`, `#reading-environment-variables`, `#required-variables`, `#accessing-configuration-values`, `#your-own-config-sections`, `#debug-mode`, `#the-base-path`, `#configuration-in-tests` |
| `container.md` | `#introduction`, `#registering-services-in-app`, `#building-a-fresh-service-each-time`, `#depending-on-other-services`, `#trait-contracts`, `#replacing-a-service`, `#service-functions`, `#in-handlers`, `#anywhere-else`, `#when-the-application-boots`, `#services-are-shared` |
| `context.md` | `#introduction`, `#adding-to-the-context`, `#hidden-values`, `#memoizing-with-once`, `#keyed-values`, `#once-closures`, `#spawned-tasks` |
| `errors.md` | `#debug-mode`, `#returning-errors`, `#defining-your-own-errors`, `#errors-with-their-own-status`, `#adding-context`, `#http-errors`, `#aborting-when-a-condition-holds`, `#headers`, `#invalid-input`, `#failures-and-expected-outcomes`, `#reporting-and-carrying-on`, `#panics`, `#error-pages`, `#customizing-the-error-handler`, `#reporting-errors`, `#ignoring-errors-by-type`, `#rendering-errors`, `#adjusting-every-error-response`, `#keeping-input-out-of-old-input`, `#errors-from-packages`, `#inspecting-errors`, `#testing-errors` |
| `logging.md` | `#configuration`, `#log-levels`, `#formats`, `#channels`, `#channel-levels-and-formats`, `#writing-log-messages`, `#structured-fields`, `#request-context`, `#request-ids`, `#command-context`, `#adding-context`, `#errors-and-panics`, `#framework-log-lines`, `#sending-logs-elsewhere`, `#sentry` |
| `tracing.md` | `#exporting-traces`, `#sentry`, `#sampling`, `#whats-traced`, `#your-own-spans`, `#traces-across-services`, `#exporting-another-way` |
| `structure.md` | `#configuring-your-application`, `#config-files`, `#adding-your-own-modules` |
| `packages.md` | `#service-providers`, `#what-a-provider-can-add`, `#registering-the-provider`, `#configuration` (for `with_config`, `config.set`, `section_mut`) |
| `prelude.md` | `#what-the-prelude-includes`, `#importing-everything-else` |
| `testing.md` | `#configuring-your-tests`, `#swapping-services` |
| Other `with_*` hook shapes | `events.md` (`with_events`), `console.md` (`with_commands`), `tasks.md` (`with_ticks`), `views.md` (`with_views`), `head.md` (`with_head`), `time.md`/`mail.md`/`sms.md` (`with_config`) |

Project files cited: `src/app.rs`, `src/main.rs`, `src/lib.rs`, `src/testing.rs`, `src/config/mod.rs`, `src/config/database.rs`, `src/config/cors.rs`, `src/config/services.rs`, `src/console/inspire.rs`, `src/console/mod.rs`, `src/listeners/mod.rs`, `src/http/middleware/handle_inertia_requests.rs`, `src/routes/web.rs`, `src/routes/api.rs`, `.env.example`, `Cargo.toml`, `AGENTS.md`, `.agents/skills/writing-laravel-rust-apps/SKILL.md`.
