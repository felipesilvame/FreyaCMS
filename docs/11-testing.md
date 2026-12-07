# Testing

This document explains how tests work in this application: how a test boots an isolated `Application`, how the database is refreshed per test, how HTTP requests and assertions are written, and how each subsystem is faked. It is written for someone who knows Laravel PHP feature testing (PHPUnit/Pest) and is new to Rust and to the `laravel-rust` framework (0.2.0, imported as `laravel::`). Every API below comes from the framework's bundled Markdown guides; where the project does something specific, it is called out under "Where it lives in this project".

## Coming from Laravel PHP

| Laravel PHP | Laravel for Rust | Notes |
| --- | --- | --- |
| `tests/Feature/*Test.php`, `tests/Unit/*Test.php` | `tests/*.rs` | Each file in `tests/` is compiled by Cargo as its **own crate** that depends on the app library (`use app::models::User;`). There is no Feature/Unit split in the framework; a test with no `Application` argument is a lightweight unit test. |
| `class XTest extends TestCase` | `#[laravel::test] async fn name(app: Application)` | No class, no `setUp()`. Each test function gets a fresh `Application`. |
| `use RefreshDatabase;` | `.refresh_database()` in `src/testing.rs` | Enabled project-wide, not per class. Every test runs in a never-committed transaction on its own numbered database copy. |
| `DatabaseTransactions`, `DatabaseMigrations` | no separate traits | `refresh_database` is the only mode: migrations + per-test copy + rollback. |
| `phpunit.xml` `<env>` block | `.env.testing` (optional) + `with_envs([...])` in `src/testing.rs` | `for_testing` reads `.env.testing` if it exists, otherwise `.env`; shell variables win; the `with_envs` list is applied on top. |
| `php artisan test`, `--filter=name` | `cargo test`, `cargo test name` | Cargo runs tests in parallel; `cargo nextest run` also works. |
| `$this->get('/')` | `app.get("/").await` | Also `post`, `put`, `patch`, `delete`. The result is a `TestResponse`. |
| `$this->post($uri, [...])` (form) | `app.post(uri).form([("k", "v")]).await` | Browser-style form submission; validation failures redirect back. |
| `$this->postJson($uri, [...])` | `app.post(uri).json(json!({ ... })).await` | Sets `Accept: application/json`. |
| `$this->withHeaders([...])`, `withToken()` | `.header(name, value)`, `.token("...")` | Per request, chained before `.await`. |
| `$this->actingAs($user)` | `.acting_as(&user)` | **On the request**, not on the test case. Repeat it on every request that needs auth. |
| `$this->withSession([...])`, `withCookie()` | `.with_session(json!({..}))`, `.cookie(name, value)` | Cookie values are given in plain text; encryption is handled for you. |
| `$this->followingRedirects()` | `.follow_redirects()` | Stops at off-site redirects. |
| `$this->from('/page')` | `.from("/page")` | Sets `Referer` for redirect-back assertions. |
| `UploadedFile::fake()->image('a.png')` | `Attachment::fake_image("a.png", 640, 480)` with `.attach("field", ..)` | Also `Attachment::fake(name, kilobytes)`, `from_path`, `from_data`. |
| `->assertOk()`, `assertCreated()`, `assertNotFound()` | `.assert_ok()`, `.assert_created()`, `.assert_not_found()` | Same family, snake_case. |
| `->assertRedirect($uri)` | `.assert_redirect_to(path)` / `.assert_redirect_to(route!(..)?)` | `route!` is in the testing prelude. |
| `->assertSessionHasErrors(['email'])` | `.assert_invalid(&["email"])` or `.assert_redirect_back_with_errors(&["email"])` | `assert_invalid` works for both JSON 422 and session-flashed errors. |
| `->assertJson([...])`, `assertJsonPath`, `assertJsonFragment`, `assertJsonStructure`, `assertExactJson` | `.assert_json(json!({..}))`, `.assert_json_path`, `.assert_json_fragment`, `.assert_json_structure`, `.assert_exact_json` | `assert_json` is a partial match from the root, as in PHP. |
| `AssertableJson` fluent closure | `.assert_json_matches(\|json\| json.equals(..).missing(..).etc())` | Unasserted keys fail unless you call `etc()`. |
| `->assertSee()`, `assertDontSee()`, `assertSeeInOrder()` | `.assert_see()`, `.assert_dont_see()`, `.assert_see_in_order(&[..])` | |
| `->assertViewIs()`, `assertViewHas()` | `.assert_view_is("users.index")`, `.assert_view_has("users.0.name", "Taylor")` | |
| `->assertInertia(fn ($page) => $page->component(..))` | `.assert_inertia().component("Users/Show").has("user")` | `component()` also checks the page file exists in `resources/js/pages`. |
| `$this->assertAuthenticatedAs($user)`, `assertGuest()` | `.assert_authenticated_as(&user)`, `.assert_guest()` | **On the response**, not on the test case. |
| `$this->assertDatabaseHas('t', [...])` | `app.assert_database_has("t", json!({..})).await` | Must be awaited. Also `_missing`, `_count`, `_empty`. |
| `$this->assertModelExists($m)` | `app.assert_model_exists(&m).await` | Also `assert_model_missing`. |
| `$this->seed(PostSeeder::class)` | `app.seed(seeders::posts).await` | Seeders are functions. `seed_once` in `src/testing.rs` seeds each DB copy once. |
| `Queue::fake()`, `Queue::assertPushed(Job::class)` | `let queue = queue::fake();` then `queue.assert_pushed::<Job>()` | **Bind the handle.** `let _ = queue::fake();` drops it immediately and disables the fake. |
| `Bus::fake()` + chain/batch assertions | `queue.assert_chained::<(A, B)>()`, `queue.assert_batched(\|batch\| ..)` | Part of the queue fake. |
| `Mail::fake()` | `let mail = mail::fake();` | `assert_sent::<T>()`, `assert_queued_where::<T>(..)`. |
| `Notification::fake()` | `let notifications = notification::fake();` | `assert_sent_to::<T>(&user)`. |
| `Event::fake()` | `let events = event::fake();` | `assert_dispatched::<T>()`; `.only::<T>()`, `.except::<T>()`. |
| `Http::fake([...])` | `let http = client::fake().with("pattern", ..)` | `client` is `laravel::http::client`. |
| `Storage::fake('public')` | `let disk = storage::fake("public")?;` | Returns a `Result`. |
| `Process::fake()` | `let processes = process::fake();` | |
| Pennant `Feature::activate('x')` | `feature::fake(features::x, true);` | Pins the flag for the rest of the test; no handle to keep. |
| `$this->travel(5)->days()`, `Carbon::setTestNow()` | `app.travel(5.days())`, `app.travel_to(..)`, `app.freeze_time()`, `app.travel_back()` | Clock is per test application. |
| `$this->swap(X::class, $fake)`, `instance()` | `app.swap(Fake::new())` returns `Arc<T>`; `app.swap_as(Arc<dyn Trait>)` | |
| `$this->mock()`, `partialMock()`, Mockery | **no equivalent** | Write a fake struct with a `fake()` constructor or implement the trait yourself. |
| `app()->make(X::class)` in a test | `app.resolve::<X>().await` | |
| `$this->artisan('cmd')->expectsQuestion(..)->assertExitCode(0)` | `app.command("cmd").expects_question(..).await.assert_successful()` | stderr vs stdout matters, see below. |
| Running a job's `handle()` by hand | `app.job(MyJob { .. }).await.assert_succeeded()` | **New.** Runs one attempt through job middleware. |
| Invoking a listener by hand | `app.listener(listener_fn, Event { .. }).await?` | **New.** |
| `$this->withoutExceptionHandling()` | **no equivalent** | Instead the response keeps the original error: `.assert_error::<MyError>()`, `.assert_reported::<E>()`. |
| Laravel Dusk | **no equivalent** in the guides | |
| Pest `it('does x')`, `expect($x)->toBe(1)` | plain `fn does_x(..)`, `assert_eq!(x, 1)` | Use `assert!`, `assert_eq!`, `assert_ne!`. |
| `setUp()` shared per class | `#[laravel::test(app = my_factory)]` | A factory function starting from `app::testing::configure()`. |

## How `#[laravel::test]` works

Tests live in `tests/` and import the testing prelude:

```rust
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_application_returns_a_successful_response(app: Application) {
    app.get("/").await.assert_ok();
}
```

What the attribute does, per the testing guide:

- A test takes **no arguments** or **one `Application` argument**. With no argument it runs as a lightweight unit test without booting an application:

  ```rust
  #[laravel::test]
  fn titles_become_slugs() {
      assert_eq!("Laravel Is Here!".slug(), "laravel-is-here");
  }
  ```

- With an `Application` argument, the test gets a fresh application built by `app::testing::create` (from `src/testing.rs`), and the whole test body runs *inside* that application, so free functions like `crypt::encrypt_string` or `laravel::config()` work. Name the argument `_app` when you only need that context:

  ```rust
  use laravel::crypt;
  use laravel::testing::prelude::*;

  #[laravel::test]
  fn secrets_can_be_decrypted(_app: Application) -> laravel::Result<()> {
      let payload = crypt::encrypt_string("secret")?;

      assert_eq!(crypt::decrypt_string(&payload)?, "secret");

      Ok(())
  }
  ```

- The function may be `async` and may return a `Result` so you can use `?`. You never create a runtime yourself and you do not add `#[tokio::test]`; the macro expands to an ordinary `#[test]` that drives the async body to completion.
- Each test runs with isolated services, clock, and memoized values, so concurrent tests never interfere.
- `#[laravel::test(app = path::to::factory)]` swaps the factory used to build the application. The factory is a plain function returning `Application`. A test that names a factory still runs inside its application even when it takes no argument.

`laravel::testing::prelude` includes everything in `laravel::prelude` plus: `get`/`post`/... on `Application`, `command`, `assert_database_has` and the other database assertions, and the `json!` macro. Fakes are **not** in the prelude; import them explicitly (`use laravel::{mail, queue};`).

One implementation detail worth knowing: the generated code refers to the factory as `::app::testing::create`. That is why `Cargo.toml` pins `[lib] name = "app"` and why `src/lib.rs` must declare `pub mod testing;`.

## `src/testing.rs`: configuring tests

Application tests call `app::testing::create`. It builds the real application (`crate::configure()`, the same builder `main` uses) with `for_testing`, which:

1. Loads `.env.testing` if it exists, otherwise `.env`. Variables already set in the shell take precedence.
2. Sets `APP_ENV` to `testing`.
3. Applies the overrides listed in `with_envs`.
4. If a variable is missing or empty (for example `APP_KEY` in CI without a `.env` file), fills in a fresh `APP_KEY` and the same fast in-memory fallbacks so tests still run.

Anything in `.env` that is not overridden (`DATABASE_URL`, your own API keys) takes effect as usual.

```rust
use laravel::Application;
use laravel::foundation::ApplicationBuilder;

pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}
```

Rules from the guide:

- To change a variable for **every** test, edit the `with_envs` list.
- To let a `.env` value through (e.g. test against the Redis cache configured in `.env`), **remove** that line from `with_envs`.
- In the `testing` environment every job goes to the default queue connection, even one that names its own connection, so queued work runs during the test.
- To override a variable for **some** tests, write a factory that starts from `app::testing::configure()` and name it in the attribute:

```rust
use laravel::testing::prelude::*;

fn app_in_euros() -> Application {
    app::testing::configure().with_env("BILLING_CURRENCY", "eur").create()
}

#[laravel::test(app = app_in_euros)]
async fn prices_are_shown_in_euros(app: Application) {
    app.get("/pricing").await.assert_see("€");
}
```

## Refreshing the database

`refresh_database()` in `src/testing.rs` gives each test a clean database built from the migrations. The guide describes the mechanism as follows:

- It reads `DATABASE_URL` from `.env` / `.env.testing`. You may also point tests at a separate database:

  ```rust
  use laravel::foundation::ApplicationBuilder;

  pub fn configure() -> ApplicationBuilder {
      crate::configure()
          .for_testing(env!("CARGO_MANIFEST_DIR"))
          .with_env("DATABASE_URL", "postgres://postgres@127.0.0.1/laravel_test")
          .refresh_database()
  }
  ```

- Each test **borrows a numbered copy** of that database (`laravel_test_1`, for example) that no other running test uses, so tests run in parallel. The framework creates the copies itself on PostgreSQL and MySQL, so **the database user needs permission to create databases**. A database server must be running and reachable at `DATABASE_URL`; there is no in-memory or SQLite fallback described in the guide.
- The copies **persist between runs** so migrations are not re-run every time. When application code changes (including a migration or schema file) the copies are rebuilt; changing only tests does not trigger a rebuild. To force a rebuild (e.g. after editing a file a migration reads):

  ```shell
  touch src/app.rs && cargo test
  ```

- Each test runs in a **transaction that is never committed**. Consequences:
  - Auto-increment IDs keep counting across tests because a rollback does not reset sequences. Assert the IDs your application returns, never fixed values like `1`.
  - Create tables in migrations, not in tests (on MySQL `CREATE TABLE` commits the transaction).
  - Rows a test writes are not visible to other processes, such as a queue worker you started yourself.
- With hundreds of migrations, squash them into a schema file; the framework loads the file into each copy and runs only the migrations added since. This project already registers `with_schema(laravel::db::schema!("database/schema"))` in `src/app.rs`.

Give a test its rows with `create!` or model factories:

```rust
let user = User::factory().create().await?;

let posts = Post::factory()
    .for_(Post::user, &user)
    .count(3)
    .create()
    .await?;
```

### Seeding in tests

`app.seed(seeder)` runs a seeder inside the test's transaction; its rows disappear afterwards:

```rust
use app::seeders;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_archive_lists_every_post(app: Application) -> laravel::Result<()> {
    app.seed(seeders::posts).await;

    app.get("/archive").await.assert_ok().assert_see("Archive");

    Ok(())
}
```

When most tests need the same rows (roles, countries...), seed each database copy **once** right after the migrations with `seed_once` in `src/testing.rs`. Every test then starts with those rows and rolls back only its own changes. The seeder reruns when application code changes. A test may still call `seed` on top; seeders already run for the copy are skipped, so `users` calling `roles` does not duplicate roles.

```rust
pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .refresh_database()
        .seed_once(crate::seeders::roles)
}
```

To seed before every test of one test application without keeping rows between tests, call `seed` on the builder inside a factory (`app::testing::configure().seed(app::seeders::posts).create()`) and name that factory in `#[laravel::test(app = ..)]`.

Both `seed` and `seed_once` **require** `refresh_database`, so a test seeder can never write into a shared or local development database.

## Making requests

`get`, `post`, `put`, `patch`, `delete` on `app` return a request builder; `.await` it to get a `TestResponse`. Requests target the host in `APP_URL` from `127.0.0.1` and are marked same-origin so CSRF protection lets them through. No network port is bound; the request goes through the full middleware, routing, and error-handling pipeline.

| Builder method | Purpose |
| --- | --- |
| `.header(name, value)` | Add a header |
| `.token("...")` | Set `Authorization` bearer header |
| `.with_ip([203, 0, 113, 7])` | Simulate client IP (trusted proxies, rate limits) |
| `.form([("k", "v"), ..])` | Browser-style form body; validation failures redirect back |
| `.json(json!({..}))` | JSON body plus `Accept: application/json` |
| `.body("raw")` + `.header("content-type", ..)` | Raw body (webhooks) |
| `.attach("field", Attachment)` | Multipart upload; combine with `.form` |
| `.cookie(name, plain_value)` | Send a cookie |
| `.with_cookies_from(&previous_response)` | Carry cookies (incl. session) from an earlier response |
| `.with_session(json!({..}))` | Seed session data before the request |
| `.acting_as(&user)` | Authenticate the request as a user |
| `.follow_redirects()` | Follow redirects with `GET`, carrying cookies; stops at off-site redirects |
| `.from("/page")` | Set `Referer` for redirect-back tests |

```rust
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_can_sign_up(app: Application) {
    app.post("/sign-up")
        .form([
            ("name", "Taylor"),
            ("email", "taylor@laravel.com"),
            ("password", "secret123"),
            ("password_confirmation", "secret123"),
        ])
        .await
        .assert_redirect_to("/dashboard");

    app.post("/api/users")
        .json(json!({ "name": "Abigail", "email": "abigail@laravel.com" }))
        .await
        .assert_created();
}
```

Uploads use `laravel::http::client::Attachment`:

```rust
use laravel::http::client::Attachment;

app.post("/avatar")
    .attach("avatar", Attachment::fake_image("taylor.png", 640, 480))
    .await
    .assert_ok();

app.post("/documents")
    .attach("document", Attachment::fake("report.pdf", 6_000))
    .await
    .assert_invalid(&["document"]);
```

`Attachment::fake` fills the file with zero bytes, so content-inspecting rules (`image`, `mimes`) reject it. `Attachment::from_path("tests/fixtures/taylor.png")` reads a fixture relative to the base path; `Attachment::from_data(bytes, "name.png")` builds one inline.

Cookies and sessions:

```rust
let first = app.post("/settings/theme").form([("theme", "dark")]).await;

app.get("/settings")
    .with_cookies_from(&first)
    .await
    .assert_see("Dark theme");

app.post("/checkout")
    .with_session(json!({ "coupon": "WELCOME10" }))
    .await
    .assert_redirect_to("/orders")
    .assert_session_has("status", "Order placed!")
    .assert_session_missing("coupon");
```

Session helpers apply only to routes running the session middleware (the `web` group). Keys support dot notation; `assert_session_present` checks existence; `assert_session_where("cart", |cart: Vec<u64>| cart.contains(&7))` inspects a deserialized value.

Authentication:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_see_their_dashboard(app: Application) -> laravel::Result<()> {
    let user = create!(User {
        name: "Taylor",
        email: "taylor@laravel.com",
        password: "password",
    })
    .await?;

    app.get("/dashboard").acting_as(&user).await.assert_ok();

    Ok(())
}
```

After a login/register/logout request, assert auth state **on the response**: `assert_authenticated()`, `assert_authenticated_as(&user)`, `assert_guest()`.

Redirect-back with validation errors:

```rust
use laravel::testing::prelude::*;

#[laravel::test]
async fn sign_ups_need_a_valid_email(app: Application) {
    app.post("/sign-up")
        .from("/sign-up")
        .form([("name", "Taylor"), ("email", "taylor"), ("password", "secret123")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_session_has_input("email", "taylor")
        .assert_session_missing_input("password");
}
```

Password fields are never flashed. `assert_redirect_back()` checks only the redirect; `assert_redirect_back_without_errors()` also checks the session has no validation errors.

## Response assertions

Every assertion borrows and returns the response, so they chain. Bind the response to a variable if you also need its cookies or want to print its body.

### Status

| Method | Asserts |
| --- | --- |
| `assert_status(code)` | Exact status, as a number or `StatusCode` |
| `assert_ok()`, `assert_created()`, `assert_accepted()`, `assert_no_content()` | `200`, `201`, `202`, `204` (with empty body) |
| `assert_successful()`, `assert_client_error()`, `assert_server_error()` | Any `2xx`, `4xx`, `5xx` |
| `assert_bad_request()`, `assert_unauthorized()`, `assert_forbidden()`, `assert_not_found()` | `400`, `401`, `403`, `404` |
| `assert_unprocessable()`, `assert_too_many_requests()`, `assert_internal_server_error()` | `422`, `429`, `500` |

### Redirects

| Method | Asserts |
| --- | --- |
| `assert_redirect()`, `assert_found()`, `assert_moved_permanently()` | Any redirect, `302`, `301` |
| `assert_redirect_to(path)`, `assert_redirect_contains(text)` | Target path/URL, or URL containing text |
| `assert_redirect_to_route(handler, params)` | Redirect to a handler's route |
| `assert_redirect_to_signed_route(handler, params)` | Redirect to a valid signed URL for the route |
| `assert_redirect_back()`, `assert_redirect_back_with_errors(&[..])`, `assert_redirect_back_without_errors()` | Redirect back to the `from` page |

Use `route!` to avoid hardcoded paths: `.assert_redirect_to(route!(posts::index)?)` or `.assert_redirect_to(route!(orders::show, &order)?)`.

### Headers and downloads

`assert_header(name, value)`, `assert_header_contains(name, text)`, `assert_header_present(name)`, `assert_header_missing(name)`, `assert_download("invoice-1.pdf")`.

### Content

`assert_see(text)` / `assert_dont_see(text)` match both plain and HTML-escaped text; `assert_see_in_order(&[..])`; `assert_see_html(markup)` / `assert_dont_see_html(markup)` match raw HTML verbatim.

### Validation

Work for both JSON `422` responses and session-flashed errors:

```rust
app.post("/sign-up")
    .form([("name", "Taylor"), ("email", "not-an-email")])
    .await
    .assert_invalid(&["email", "password"])
    .assert_valid(&["name"])
    .assert_invalid_messages(&[("email", "valid email")]);

app.post("/settings/password")
    .form([("password", "short")])
    .await
    .assert_invalid_in("password", &["password"]);
```

### Inspecting directly

For custom checks use `status()`, `header(name)`, `cookie(name)`, `text()`, and `json()` on the response. Bind it first (`let response = app.get("/posts").await;`) when you also want to reuse its cookies or `println!("{}", response.text())` while debugging. Cargo hides output from passing tests unless you run `cargo test -- --nocapture`.

### JSON APIs

`assert_json` is a partial match from the root: extra object keys and trailing array items are ignored; array elements compare in order from index `0`. On failure the message names the first mismatched path (e.g. `data.1.name`).

```rust
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_are_listed(app: Application) {
    app.get("/api/users")
        .await
        .assert_ok()
        .assert_json(json!({
            "data": [
                { "name": "Taylor" },
                { "name": "Abigail" },
            ],
        }));
}
```

| Method | Asserts |
| --- | --- |
| `assert_json_path("data.0.name", "Taylor")` | One value by dot path |
| `assert_json_count(n)`, `assert_json_count_at("data", n)` | Array length |
| `assert_json_path_where("meta.total", \|total: u64\| total >= 2)` | Typed closure on a path |
| `assert_json_missing_path("data.0.password")` | Path absent |
| `assert_exact_json(..)`, `assert_similar_json(..)` | Whole payload; `similar` ignores array order |
| `assert_json_fragment(json!({..}))`, `assert_json_missing(json!({..}))` | Object appears anywhere / nowhere |
| `assert_json_structure(json!({ "data": { "*": ["id", "name"] } }))`, `assert_exact_json_structure` | Keys and nesting; `"*"` validates every array item |

Fluent builder; fails on unchecked keys unless `etc()`:

```rust
app.get("/api/users").await.assert_json_matches(|json| {
    json.has_count("data", 2)
        .first("data", |user| user.equals("name", "Taylor").etc())
        .each("data", |user| user.satisfies("id", |id: u64| id > 0).missing("password").etc())
        .etc()
});
```

Builder methods: `has`, `has_any(&[..])`, `missing`, `equals`, `satisfies`, `contains`, `has_count`, `has_count_in(range)`, `scope`, `first`, `each`, `etc`.

### Inertia pages

```rust
app.get("/users/1")
    .await
    .assert_inertia()
    .component("Users/Show")
    .has("user")
    .equals("user.name", "Taylor")
    .missing("user.password");
```

Available: `component`, `url`, `version`, `has`, `missing`, `has_any`, `equals`, `satisfies`, `contains`, `has_count`, `has_count_in`, `deferred(group, &[..])`, `flash`, `has_flash`, `missing_flash`, `scope`, `first`, `each`, `etc`. A scoped closure fails on unasserted props unless it ends with `etc()`. Partial reloads: keep the page (`let page = app.get("/posts/1").await.assert_inertia();`) and call `page.reload_only(&["reviews"]).await`, `page.reload_except(..)`, `page.reload()`, `page.load_deferred_props().await`, `page.load_deferred_groups(&["sidebar"]).await`.

### Views, head, errors

- Views: `.assert_view_is("users.index").assert_view_has("users.0.name", "Taylor")`.
- Head metadata (HTML or Inertia): `.assert_head().title("Hello World · Laravel").meta("og:title", "..").missing("robots")`.
- Errors: a response rendered for an error keeps the original error, so `.assert_error::<PaymentFailed>()` checks its type and `.assert_error_where(|error: &PaymentFailed| error.reason == "insufficient funds")` inspects its fields.

`assert_reported::<E>()` checks an error of type `E` was reported (failed the request or passed to `laravel::report`); `assert_not_reported::<E>()` and `assert_nothing_reported()` check the opposite.

## Database and model assertions

Each one reads the table when awaited:

```rust
use laravel::testing::prelude::*;

#[laravel::test]
async fn cancelling_an_import_fails_it(app: Application) {
    app.post("/imports/7/cancel").await.assert_redirect();

    app.assert_database_has("imports", json!({ "id": 7, "status": "failed" })).await;
    app.assert_database_missing("imports", json!({ "id": 7, "failed_at": null })).await;
    app.assert_database_empty("import_chunks").await;
}
```

| Assertion | Asserts |
| --- | --- |
| `assert_database_has(table, columns)` | A row has all the given column values |
| `assert_database_missing(table, columns)` | No row has all the given column values |
| `assert_database_count(table, count)` | Exactly `count` rows |
| `assert_database_empty(table)` | No rows |
| `assert_model_exists(&model)` | Row with the model's key exists |
| `assert_model_missing(&model)` | No row with the model's key |

`null` matches SQL NULL. Write dates in the database's text format (PostgreSQL `timestamptz`: `2026-10-23 12:00:00+00`). Failures show the closest rows. Use `.connection("reporting")` before `.await` for another connection.

Often cleaner: reload the model and use standard assertions.

```rust
let import = Import::find_or_fail(import.id).await?;

assert_eq!(import.status, "failed");
assert!(import.failed_at.is_some());
```

## Fakes

Each `fake()` returns a **guard handle** that stays active until dropped. Bind it (`let mail = mail::fake();`), never `let _ = mail::fake();`. Fakes are isolated per test application.

### Queue (`laravel::queue`)

In tests all jobs go to the `sync` connection, even if they name another, so unless you fake the queue dispatched jobs run immediately.

```rust
use laravel::queue;
use laravel::testing::prelude::*;

#[laravel::test]
async fn uploading_a_podcast_queues_it_for_processing(app: Application) {
    let queue = queue::fake();

    app.post("/podcasts").json(json!({ "title": "Episode 1" })).await.assert_redirect();

    queue.assert_pushed::<ProcessPodcast>();
    queue.assert_pushed_times::<ProcessPodcast>(1);

    queue.assert_pushed_where::<ProcessPodcast>(|job| {
        job.podcast.title == "Episode 1" && job.queue() == "default"
    });
}
```

- Predicate receives the deserialized job plus `id()`, `connection()`, `queue()`, `delay()` (`job.delay() == 10.minutes()`).
- Also: `assert_not_pushed::<T>()`, `assert_not_pushed_where`, `assert_nothing_pushed()`.
- The fake respects database transactions (records only after commit) and round-trips each job through serialization, so serialization bugs fail immediately.
- `queue::fake().only::<ProcessPodcast>()`, `.except::<SendInvoice>()`.
- Chains: `queue.assert_chained::<(ShipOrder, RecordShipment, UpdateInventory)>()`; inspect later jobs with `job.chain().get::<RecordShipment>(0)`.
- Batches: `queue.assert_batched(|batch| batch.name() == Some("Import CSV") && batch.jobs().len() == 3)`, `assert_nothing_batched()`; batch callbacks via `app.callback(ImportFinished { .. }).total_jobs(3).then().await?`.

### Mail (`laravel::mail`)

```rust
let mail = mail::fake();

app.post(format!("/orders/{}/ship", order.id)).await.assert_redirect();

mail.assert_queued_where::<OrderShipped>(|queued| {
    queued.mailable().order.id == order.id
        && queued.has_to("taylor@laravel.com")
});
```

`send`/`send_background` count as sent, `queue` as queued. Methods: `assert_sent::<T>()`, `assert_queued::<T>()`, `assert_sent_where`, `assert_queued_where`, `assert_sent_times`, `assert_queued_times`, `assert_not_sent::<T>()`, `assert_nothing_sent()`, `sent::<T>()`, `queued::<T>()`. The recorded email exposes `subject()`, `html()`, `text()`, `has_to`, `has_cc`, `has_bcc`, `mailable()`; queued ones also `connection()`, `queue()`, `delay()`. The fake renders templates and reads attachments, so a template error fails the test. `mail::render(OrderShipped::new(order)?)?` tests a mailable without a route.

### Notifications (`laravel::notification`)

```rust
let notifications = notification::fake();

app.post(format!("/invoices/{}/pay", invoice.id)).await.assert_redirect();

notifications.assert_sent_to_where::<InvoicePaid>(&user, |sent| {
    sent.notification().invoice.id == invoice.id && sent.sms().is_none()
});
```

Methods: `assert_sent::<T>()`, `assert_sent_to::<T>(&notifiable)`, `assert_sent_to_where`, `assert_not_sent_to`, `assert_sent_where`, `assert_sent_times`, `assert_not_sent`, `assert_nothing_sent`, `sent::<T>()`. `SentNotification` exposes `notification()`, `queued()`, `mail()`, `mailable::<M>()`, `sms()`, `message::<Channel>()`. While the notification fake is active, notifications do not reach the mail or SMS fakes.

### Events (`laravel::event`)

```rust
let events = event::fake();

app.post("/orders").acting_as(&user).json(json!({ "total": 2500 })).await.assert_created();

events.assert_dispatched::<OrderPlaced>();
events.assert_dispatched_where::<OrderPlaced>(|event| event.total == 2500);
events.assert_dispatched_times::<OrderPlaced>(1);
```

Also `assert_not_dispatched::<T>()`, `assert_not_dispatched_where`, `assert_nothing_dispatched()`, `dispatched::<T>()`; `.only::<T>()`, `.except::<T>()`. Listeners do **not** run while faked. Test a listener alone with `app.listener(send_receipt, OrderPlaced { .. }).await?`. For queued listeners use `queue::fake()` on its own and assert `Queued::<send_receipt>`; run one attempt with `app.job(Queued::<send_receipt>::new(event))`.

### HTTP client (`laravel::http::client`)

```rust
use laravel::http::client;

let http = client::fake()
    .with("api.github.com/users/*", json!({ "login": "taylorotwell" }))
    .with("api.stripe.com/*", client::response().status(402).json(json!({ "error": "card_declined" })))
    .with("example.com/health", 503)
    .with("*", "Hello World");
```

Default: every request gets an empty `200`. Patterns match anywhere in the URL with `*` wildcards, in registration order. Responses may be status codes, strings, JSON, `client::response()` builders, `client::failed_connection()`, `client::sequence().push(..).when_empty(..)`, or a closure `|request: &Request| ..`. Assertions: `http.assert_sent(|request| request.method() == Method::POST && request.url() == ".." && request.data()["name"] == "Taylor")`, `assert_not_sent`, `assert_sent_count(n)`, `assert_nothing_sent()`, `sent()`, `recorded()`. `prevent_stray_requests()` fails unmatched requests; `allow_stray_requests(["http://127.0.0.1:5000/*"])` whitelists hosts. Only requests through `laravel::http::client` are intercepted.

### File storage (`laravel::storage`)

```rust
let disk = storage::fake("public")?;

app.post("/avatar")
    .acting_as(&user)
    .attach("avatar", Attachment::from_path("tests/fixtures/avatar.png"))
    .await
    .assert_redirect();

disk.assert_exists(&format!("avatars/{}.png", user.id)).await;
```

Replaces any disk (including `s3`) with an isolated empty temp directory. Also `assert_missing`, `assert_contents`.

### Broadcasting (`laravel::broadcast`)

`let broadcasts = broadcast::fake();` records broadcasts in memory. Assert with `broadcasts.assert_broadcasted_where::<OrderShipped>(|event| event.channels == ["private-orders.42"] && event.payload["tracking_number"] == "TRACK-123")`. Listeners still run. Also `assert_broadcasted`, `assert_broadcasted_times`, `assert_not_broadcasted`, `assert_nothing_broadcasted`, `broadcast_named("export.progress")`. An event fake records without broadcasting, so use `broadcast::fake()` alone here.

### Feature flags (`laravel::feature`)

Tests use the `memory` store (empty per test, no `features` table). `feature::fake(features::new_api, true);` pins a flag across all scopes for the rest of the test; `feature::fake_using(features::new_api, |user| user.id == 1)` varies by scope. Prefer `feature::fake` over `Lottery::fix` in HTTP tests.

### Processes (`laravel::process`)

`let processes = process::fake();` records external commands without running them; by default every faked process succeeds with empty output. Fake results with `.with("git rev-parse *", "a1b2c3\n")` or `.with("bash import.sh", process::result().output("Importing...\n").exit_code(1))`, then `processes.assert_ran("bash import.sh")`. `process::sequence([...])`, `process::result().timed_out()`, `.failed_to_start(io::ErrorKind::NotFound)`, `prevent_stray_processes()`. Assertions: `assert_ran`, `assert_ran_times`, `assert_not_ran`, `assert_ran_in_order([..])`, `assert_ran_where(|process| process.program() == "convert" && process.arguments() == [..])`, `assert_nothing_ran()`.

### SMS (`laravel::sms`)

`let sms = sms::fake();` then `sms.assert_sent_where(|message| message.to() == "+15555550123" && message.text().contains("has shipped"))`. Also `assert_queued_where`, `assert_sent_times`, `assert_queued_times`, `assert_nothing_sent`, `sent()`, `queued()`.

## Testing jobs directly

`app.job(..)` runs **one attempt** of a job's `handle` through its middleware, as a worker would, and returns an outcome to assert on:

```rust
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn uploading_podcasts_are_released(app: Application) -> laravel::Result<()> {
    let podcast = create!(Podcast { title: "Episode 1", uploaded: false }).await?;

    app.job(ProcessPodcast { podcast })
        .await
        .assert_released_after(30.seconds());

    Ok(())
}
```

Outcome assertions: `assert_succeeded`, `assert_released`, `assert_released_after`, `assert_deleted`, `assert_failed`, `assert_failed_with::<E>()`, `assert_chained::<T>()`. `.attempt(n)` simulates a retry count; `.in_batch()` exposes `added_to_batch()` and `assert_batch_cancelled()`. Attempts run once without retrying or calling `failed`.

Scheduled work: do not invoke the scheduler in tests. Run the underlying command or job directly, travelling in time first if the task is date-dependent:

```rust
app.command("emails:send Taylor --force").await.assert_successful();

app.job(SendWeeklyDigest).await.assert_succeeded();
```

## Testing console commands

```rust
use laravel::testing::prelude::*;

#[laravel::test]
async fn newsletters_can_be_sent(app: Application) {
    app.command("newsletter:send --queue=high")
        .await
        .assert_successful()
        .assert_error_output_contains("Sent.");
}
```

- The string is split with shell-like quoting, without a shell. `app.command_args(["posts:publish", "42", "--force"])` passes exact args.
- stdout (`line`, tables) is checked with `assert_output_contains`; status messages like `console.success`, notes, and progress go to **stderr**, checked with `assert_error_output_contains`. Also `assert_output_missing`, `assert_error_output_missing`, `assert_no_output`, `assert_exit_code`, `assert_failed`.
- Prompts: chain `expects_question(prompt, answer)`, `expects_password`, `expects_confirmation(prompt, bool)`, `expects_choice`, `expects_multiselect` before awaiting. Once you script one answer you must script every prompt. Without scripted answers each prompt uses its default.
- `.sends_signal(Signal::Interrupt)` tests signal traps.
- Commands execute their **real** side effects in tests (`key:generate` without `--show` edits `.env`). `serve` cannot run in a test.

## Time travel

```rust
use laravel::testing::prelude::*;

#[laravel::test]
async fn invitations_expire_after_a_day(app: Application) {
    let invitation = app.post("/invitations").await;

    let link = invitation.json()["link"].as_str().unwrap().to_owned();

    app.travel(25.hours());

    app.get(&link).await.assert_forbidden();
}
```

- `travel(span)` takes any unit (`25.hours()`, `1.month()`). After travelling, time **stands still** until `travel_back()`.
- `travel_to(time)` (a `ZonedDateTime` or `Timestamp`), `freeze_time()`, `freeze_second()` (start of the current second, so DB-stored seconds compare exactly), `travel_back()`.
- Each test application has its own clock. Application code must read time via `laravel::now()`, not `ZonedDateTime::now()` or `SystemTime::now()`, or tests cannot control it.

## Swapping services (`app.swap`, `app.swap_as`)

`app.swap(value)` replaces a container service and returns an `Arc<T>` for assertions. Swap **before** sending requests that resolve the service.

```rust
use app::services::Stripe;
use laravel::testing::prelude::*;

#[laravel::test]
async fn checkout_charges_the_customer(app: Application) {
    let stripe = app.swap(Stripe::fake());

    app.post("/checkout").await.assert_redirect();

    stripe.assert_charged(2_000);
}
```

For trait contracts (`Inject<dyn Geocoder>`), implement the trait on a small fake struct, keep your own `Arc`, and swap it with `swap_as`:

```rust
let geocoder = Arc::new(FakeGeocoder::default());

app.swap_as(Arc::clone(&geocoder) as Arc<dyn Geocoder>);

app.get("/stores?address=Chicago").await.assert_ok();

assert_eq!(*geocoder.addresses.lock().unwrap(), ["Chicago"]);
```

To call code without a request, resolve services with `app.resolve::<T>().await`, which returns the same instance handlers receive.

## Running tests

```shell
cargo test                       # everything
cargo test invitations           # tests whose name contains "invitations"
cargo test -- --nocapture        # show println! output from passing tests
cargo nextest run                # also supported
```

Cargo runs tests in parallel. Each test has its own application and (with `refresh_database`) its own database copy, so tests never wait on each other. Test output of passing tests is suppressed by default.

## Where it lives in this project

### `tests/welcome.rs`

```rust
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_welcome_page_renders(app: Application) {
    app.get("/").await.assert_ok();
}
```

A web-group request through the full stack (Inertia middleware, `example_middleware`, session, CSRF). It is the Rust counterpart of the default `ExampleTest.php`.

### `tests/api.rs`

```rust
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}
```

Exercises an `api` route and shows the partial-match `assert_json` against the framework's `laravel::VERSION` constant.

Both files are separate crates. Neither imports anything from `app::` yet; when they need models or seeders they will write `use app::models::User;`, which works because `Cargo.toml` names the library `app`.

### `src/testing.rs`

```rust
pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([ /* ... */ ])
        .refresh_database()
}
```

Line by line:

| Line | Effect |
| --- | --- |
| `crate::configure()` | The production builder from `src/app.rs`: migrations (`database/migrations`), schema file (`database/schema`), session auth over `User`, web/api/channels routes, `/up` health route, Inertia middleware. Tests run the same wiring as `main`. |
| `.for_testing(env!("CARGO_MANIFEST_DIR"))` | Base path is the project root at compile time. Loads `.env.testing` or `.env`, sets `APP_ENV=testing`, fills missing `APP_KEY` and fallbacks. |
| `("APP_ENV", "testing")` | Testing environment; every job goes to the default queue connection. |
| `("APP_DEBUG", "true")` | Debug mode on, so failures show detail. |
| `("BCRYPT_ROUNDS", "4")` | Cheap password hashing so creating users is fast. |
| `("BROADCAST_CONNECTION", "discard")` | Broadcasts are dropped; use `broadcast::fake()` to assert on them. |
| `("CACHE_STORE", "memory")` | In-process cache; no Redis needed. |
| `("FEATURE_STORE", "memory")` | In-memory feature flags; no `features` table required. |
| `("INERTIA_SSR", "false")` | No SSR server has to be running. |
| `("MAIL_MAILER", "log")` | Mail is logged, not sent; `mail::fake()` records it. |
| `("OTEL_SDK_DISABLED", "true")` | No OpenTelemetry exporter. |
| `("QUEUE_CONNECTION", "sync")` | Jobs run inline during the request unless `queue::fake()` is active. |
| `("SEARCH_ENGINE", "database")` | **Project-specific addition** (not in the guide's sample): search uses the database engine, so no external search service is required. |
| `("SESSION_DRIVER", "memory")` | In-process sessions. |
| `("SMS_SENDER", "log")` | SMS is logged. |
| `("WORKFLOW_STORE", "memory")` | In-memory workflow state. |
| `.refresh_database()` | Per-test numbered database copies, migrations, rollback transaction. Required for `seed`/`seed_once`. |

Not overridden, so it comes from `.env` (or the shell): `DATABASE_URL`. `.env.example` sets it to `postgres://postgres@127.0.0.1/laravel`; the test copies are created on that server, named after that database with a numeric suffix. There is currently no `.env.testing` file in the project; adding one would be read instead of `.env`, with the overrides above still applied.

### `src/lib.rs`

```rust
mod app;
pub mod config;
mod console;
pub mod events;
pub mod http;
pub mod listeners;
pub mod models;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod testing;

pub use app::{configure, create};
```

Integration tests can only see `pub` items: `app::models`, `app::seeders`, `app::testing`, `app::events`, `app::listeners`, `app::http`, `app::routes`, `app::config`, and the re-exported `app::configure`/`app::create`. `console` is private, so a test cannot call a console function directly; test commands via `app.command("...")`, or make the module `pub` if you want to call a scheduled function as the scheduling guide shows.

### `database/seeders/mod.rs`

`#[seeder(default, without_events)] pub async fn database()` creates one user via `create!(User::factory() { .. })`. Call it from a test with `app.seed(seeders::database).await`, or hoist shared reference data into `seed_once(crate::seeders::...)` in `src/testing.rs`.

### `.github/workflows/ci.yml`

The `rust` job:

- Starts a `postgres:18-alpine` service with `POSTGRES_PASSWORD=password`, `POSTGRES_DB=laravel`, port `5432`, and a `pg_isready` health check.
- Exports `DATABASE_URL=postgres://postgres:password@127.0.0.1:5432/laravel`. There is no `.env` in CI, so `for_testing` fills in `APP_KEY` and the in-memory fallbacks, and the shell `DATABASE_URL` is used. The `postgres` superuser can create the per-test database copies.
- Runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (so warnings in `tests/*.rs` fail CI), then `cargo test`.
- Sets `CARGO_INCREMENTAL=0` and `CARGO_BUILD_BUILD_DIR` for the cache action.

The `frontend` job (Node 24) type-checks, lints, and builds assets; it is independent of the Rust tests.

## Footguns and gotchas for a PHP developer

1. **Tests need a running PostgreSQL.** `refresh_database` creates and migrates real database copies on the server at `DATABASE_URL`. There is no SQLite-in-memory shortcut in the guide. The DB user must be allowed to `CREATE DATABASE`. Locally that means a Postgres reachable at the `.env` URL; in CI it is the service container.
2. **`let _ = fake()` disables the fake.** Every `fake()` returns a guard; `_` drops it on the same line. Write `let queue = queue::fake();` even if you never call a method on it. (`feature::fake` is the exception; it pins the flag and returns no handle.)
3. **Never hardcode IDs.** Sequences keep counting across rolled-back tests, so `"id": 1` will pass on the first run and fail later. Use `user.id` from the model you created.
4. **`acting_as`, `with_session`, `header` are per request.** There is no persistent `$this->actingAs()` for the whole test. Chain them on each request, and use `with_cookies_from(&response)` to carry a session forward.
5. **Only `pub` modules in `src/lib.rs` are visible to tests.** A `tests/*.rs` file is an external crate; `mod console;` without `pub` is invisible. The library must be named `app` because `#[laravel::test]` expands to `::app::testing::create`.
6. **Every `tests/*.rs` file is its own crate.** Cargo compiles each top-level file separately; a file in a subdirectory (`tests/jobs/process_post.rs`) is **not** picked up unless it is `tests/jobs/main.rs` or declared with `mod` from a top-level file. Share helpers through the app library (e.g. a `pub` module) or a `tests/common/mod.rs` declared with `mod common;` in each test file.
7. **Fakes don't live in the prelude.** `use laravel::{mail, queue, event, notification, storage, process, broadcast, sms, feature};` and `use laravel::http::client;` as needed. `create!` comes from `laravel::model::create`.
8. **`event::fake()` stops listeners; `notification::fake()` hides mail/SMS.** Faking events means queued listeners never reach the queue; use `queue::fake()` alone for that. While notifications are faked, their emails do not reach `mail::fake()`.
9. **Console status messages are on stderr.** `console.success(..)` is checked with `assert_error_output_contains`, not `assert_output_contains`.
10. **Commands run for real.** `app.command("key:generate")` would rewrite `.env`.
11. **Awaiting is mandatory.** `app.get("/")` without `.await` does nothing; `app.assert_database_has(..)` without `.await` does nothing. The compiler warns about unused futures, and clippy with `-D warnings` turns that into a CI failure.
12. **Time must flow through `laravel::now()`.** `app.travel` cannot affect code that calls `SystemTime::now()` or `ZonedDateTime::now()`.
13. **Database copies are cached.** If a migration reads an external file you edited, the copy will not rebuild on its own: `touch src/app.rs && cargo test`.
14. **No `withoutExceptionHandling`.** Errors are rendered as responses; assert on them with `assert_error::<E>()`, `assert_error_where`, or `assert_reported::<E>()`.
15. **Don't test the framework.** Routing, validation rules, middleware plumbing, the queue worker, and `schedule:run` are the framework's job. Test your handlers, jobs (`app.job`), listeners (`app.listener`), and commands (`app.command`) directly.

## Doc references

All paths are relative to the `laravel-rust-0.2.0/docs/` directory of the installed crate.

- `testing.md`: `#introduction`, `#unit-and-application-tests`, `#running-tests`, `#configuring-your-tests`, `#making-requests`, `#customizing-request-headers`, `#sending-input`, `#uploading-files`, `#cookies-and-sessions`, `#acting-as-a-user`, `#following-redirects`, `#redirecting-back`, `#available-assertions` (status, redirect, header/download, content, validation, inspecting), `#testing-json-apis`, `#fluent-json-assertions`, `#testing-inertia-pages`, `#testing-views`, `#testing-head-metadata`, `#testing-errors`, `#testing-the-database`, `#refreshing-the-database`, `#seeding-the-database`, `#database-assertions`, `#fakes`, `#swapping-services`, `#time-travel`, `#testing-without-requests`, `#testing-console-commands`.
- `prelude.md#the-testing-prelude`.
- `queues.md#testing`, `#faking-the-queue`, `#testing-a-job`, `#testing-chains`, `#testing-batches`.
- `mail.md#testing`.
- `notifications.md#testing`.
- `events.md#testing-events`, `#faking-selected-events`, `#testing-a-listener`, `#testing-queued-listeners`.
- `http-client.md#testing`, `#faking-responses`, `#response-sequences`, `#fake-callbacks`, `#inspecting-requests`, `#stray-requests`.
- `filesystem.md#testing`.
- `broadcasting.md#testing`.
- `feature-flags.md#testing`.
- `processes.md#testing`, `#faking-results`, `#faking-failures`, `#preventing-stray-processes`, `#available-assertions`.
- `time.md#testing`.
- `sms.md#testing`.
- `console.md#testing-commands`.
- `inertia.md#testing-pages`, `#scoping-assertions`, `#testing-partial-reloads`.
- `scheduling.md` (testing scheduled tasks via `app.command` / `app.job`).
