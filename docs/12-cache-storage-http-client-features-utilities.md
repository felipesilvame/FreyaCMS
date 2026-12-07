# Infrastructure Services: Cache, File Storage, HTTP Client, Feature Flags, Processes & Utilities (Time, Strings, Lottery)

This document describes the infrastructure layer of a Laravel for Rust application (crate `laravel-rust` 0.2.0, imported as `laravel::`): the cache, file storage disks, the outgoing HTTP client, feature flags, external processes, and the utility modules for time, strings, and random draws. It maps each one to the Laravel PHP concept you already know, shows the exact Rust API from the framework guides, lists the environment variables involved, and explains how each service is faked in tests. The final sections cover what this project (`portfolio`) has enabled today and the mistakes a PHP developer is most likely to make.

---

## 1. Coming from Laravel PHP

| Laravel PHP | Laravel for Rust | Notes |
| --- | --- | --- |
| `Cache::get('k')` | `cache::get::<T>("k").await?` returns `Option<T>` | You name the type you want back. |
| `Cache::remember('k', 600, fn)` | `cache::remember("k", 10.minutes(), async \|\| { ... }).await?` | Closure returns `laravel::Result<T>`; errors are not cached. |
| `Cache::flexible('k', [5, 10], fn)` | `cache::flexible("k", 5.minutes(), 10.minutes(), async \|\| { ... }).await?` | Stale-while-revalidate. |
| `Cache::put('k', $v, 600)` | `cache::put("k", value, 10.minutes()).await?` | TTL is required; no `forever`. |
| `add`, `forget`, `flush`, `pull`, `many`, `putMany`, `increment`, `decrement` | `cache::add`, `forget`, `flush`, `pull`, `many`, `put_many`, `increment`, `decrement` | Plus new `cache::increment_or_add` and `cache::touch`. |
| `Cache::store('redis')` | `cache::store("redis")?` | Same methods on the returned repository. |
| `Cache::memo()` | `cache::memo()?` | Per-request memoized reads. |
| `Cache::lock('n', 10)->get(fn)` | `cache::lock("n", 10.seconds())?.get(async \|\| { ... }).await?` | Returns `Option<T>`; `None` if held elsewhere. |
| `->block(5)` | `.block(5.seconds())` | `LockTimeout` error; `423 Locked` from a handler. |
| `Cache::restoreLock('n', $owner)` | `cache::restore_lock("n", &owner)?` | Owner token via `lock.owner()`. |
| Stores `file`, `array`, `database`, `redis`, `memcached` | `memory`, `database`, `redis`, `failover`, `discard` | **No `file` store, no bundled Memcached.** `failover` and `discard` are new. |
| `php artisan cache:table` | `laravel::cache::tables!();` in a migration | Creates `cache` and `cache_locks`. |
| `cache:clear`, `cache:prune-stale-tags` | `laravel cache:clear [store]`, `laravel cache:prune [store]` | Expired database rows also auto-prune hourly. |
| Cache tags | — | **No equivalent.** |
| `Storage::put('p', $c)` | `storage::put("p", contents).await?` | Default disk from `FILESYSTEM_DISK`. |
| `Storage::disk('s3')->put(...)` | `storage::disk("s3")?.put(...).await?` | Needs the `s3` Cargo feature. |
| `get`, `exists`, `missing`, `delete`, `copy`, `move`, `size`, `lastModified`, `mimeType`, `url`, `temporaryUrl`, `download`, `response`, `files`, `allFiles`, `directories`, `makeDirectory`, `deleteDirectory` | `storage::get`, `exists`, `missing`, `delete`, `copy`, `move_to`, `size`, `last_modified`, `mime_type`, `url`, `temporary_url`, `download`, `response`, `files`, `all_files`, `directories`, `make_directory`, `delete_directory` | New: `json`, `get_with_limit`, `read_stream`, `write_stream`, `metadata`, `copy_to_disk`, `move_to_disk(_as)`, `temporary_upload_url`. |
| `Storage::build([...])` | `storage::build(LocalDisk::new("/var/imports"))?` | On-demand disk. |
| `$request->file('avatar')->store('avatars', 'public')` | `form.avatar.store("avatars").disk("public").await?` | `UploadedFile` on a `#[laravel::input]` struct. |
| `storeAs` | `.store_as("avatars", filename)` | Never pass the client name. |
| `php artisan storage:link` | — | **Not needed.** `public` disk is served at `/storage`. |
| `config/filesystems.php` | `src/config/filesystems.rs` with `#[config::section]` | Only when adding disks. |
| `Storage::fake('public')` | `storage::fake("public")?` | `assert_exists`, `assert_missing`, `assert_contents`. |
| `Http::get($url)` | `client::get(url).await?` with `use laravel::http::client;` | Module is `laravel::http::client`, not `laravel::client`. |
| `withToken`, `withBasicAuth`, `withHeaders`, `acceptJson`, `asForm`, `attach`, `timeout`, `retry`, `throw` | `.token`, `.basic_auth`, `.headers`, `.accept_json`, `.form`, `.attach`, `.timeout`, `.retry`, `.ensure_successful` | `ensure_successful` is `throw()`. |
| `Http::baseUrl(...)` | `client::base_url("...")` returning a `PendingRequest` | |
| `Http::pool(fn)` | `task::try_join!(req.send(), ...)` or `stream::iter(..).buffered(n)` | No dedicated pool API. |
| `Http::withUrlParameters` | `.url_parameters([...])` with `{name}` placeholders | |
| `Http::fake`, `Http::sequence`, `preventStrayRequests` | `client::fake().with(pattern, response)`, `client::sequence()`, `.prevent_stray_requests()` | Fake handle must stay alive. |
| Pennant `Feature::define('new-api', fn)` | `#[flag] pub fn new_api(user: &User) -> bool` in `src/features.rs` | Attribute is `#[flag]` (`laravel::feature::flag`), auto-discovered. |
| `Feature::active('new-api')` / `value` | `user.features().active(features::new_api).await?` / `.value(..)` | Compile-time checked names. |
| `Feature::for($team)` | `impl HasFeatures for Team`, then `team.features()` | |
| `activate`, `deactivate`, `forget`, `activateForEveryone`, `purge` | `.activate`, `.deactivate`, `.forget`, `feature::everyone().activate(..)`, `laravel feature:purge` | |
| `EnsureFeaturesAreActive` | `RequireFeature::new(features::new_api)` | `400` when inactive; `.otherwise(..)`. |
| Pennant `features` migration | `laravel::feature::table!();` | **Not created by default; absent in this project.** |
| `Feature::fake()` | `feature::fake(flag, value)`, `feature::fake_using(flag, closure)` | |
| `Process::run('ls -la')` | `process::run(["ls", "-la"]).await?` | Argument array; shell only via `Process::shell`. |
| `Process::path`, `timeout`, `env`, `input`, `start`, `pool` | `Process::new([..]).path(..).timeout(..).env(..).input(..)`, `.start()?`, `task::try_join!` | |
| `Process::fake()` | `process::fake().with(pattern, result)` | `assert_ran`, `assert_not_ran`, ... |
| `Lottery::odds(1, 20)->choose()` | `Lottery::odds(1, 20).draw()` | `always_win`, `always_lose`, `fix` in tests. |
| `Str::slug('x')` / `Str::of('x')->slug()` | `"x".slug()` via the `Str` trait | Methods on `&str`/`String`; no `Stringable`. |
| `Str::random`, `uuid`, `orderedUuid`, `ulid` | `str::random(40)`, `str::uuid()`, `str::uuid7()`, `str::ulid()` | From `laravel::str`. |
| Carbon `now()` | `laravel::now()` returns a jiff `ZonedDateTime` in UTC | `.timestamp()` for a `Timestamp`; `laravel::time::today()` for a `civil::Date`. |
| `addDays(3)`, `isPast()`, `diffInDays()`, `diffForHumans()` | `.plus(3.days())`, `.is_past()`, `.diff_in_days(&other)`, `.for_humans()` | Via the `Dates` trait. |
| `config('app.timezone')` | — | **No app-wide timezone.** UTC everywhere; `.in_tz("America/Chicago")?`. |
| `600` / `now()->addMinutes(10)` as TTL | `10.minutes()` via `ToSpan` | Integers are never durations. |
| `$this->travel(5)->days()`, `Carbon::setTestNow` | `app.travel(5.days())`, `travel_to`, `freeze_time`, `travel_back` | Only affects code calling `laravel::now()`. |

---

## 2. Cache (`laravel::cache`)

### How it works

One API covers every store. Top-level functions in `laravel::cache` act on the default store selected by `CACHE_STORE`. Values are serialized as JSON (`Serialize` in, `Deserialize` out), and every write requires an expiration span.

| Store | Where values live |
| --- | --- |
| `memory` | The current process only; used when `CACHE_STORE` is unset. `cache:clear` cannot reach it. |
| `database` | `cache` table (values) and `cache_locks` table (locks); shared by all processes and servers. |
| `redis` | `cache` Redis connection for values, `default` for locks. Requires the `redis` Cargo feature. |
| `failover` | Tries `database`, then `memory`. Locks never fail over. |
| `discard` | Nothing stored; every read misses. |

### Configuration

| Variable | Purpose |
| --- | --- |
| `CACHE_STORE` | `memory`, `database`, `redis`, `failover`, `discard`, or a custom store name. |
| `CACHE_PREFIX` | Prefix on every key; defaults to a name derived from the app name (`my_app_cache_`). |
| `DB_CACHE_CONNECTION`, `DB_CACHE_TABLE` | Connection/table for values (defaults: default connection, `cache`). |
| `DB_CACHE_LOCK_CONNECTION`, `DB_CACHE_LOCK_TABLE` | Same for locks (default table `cache_locks`). |
| `REDIS_CACHE_CONNECTION`, `REDIS_CACHE_LOCK_CONNECTION` | Route values/locks to specific Redis connections. |
| `LOG_LEVEL=info,laravel::cache=debug` | Per-key `Cache hit` / `Cache missed` / `Cache key written` / `Cache key forgotten` / `Cache flushed` lines. |

The database store's tables come from a migration holding only a macro:

```rust
// database/migrations/0001_01_01_000001_create_cache_table.rs
laravel::cache::tables!();
```

Expired rows are pruned automatically roughly hourly; `laravel cache:prune [store]` prunes now. Inside a database transaction on the store's connection, cache writes join the transaction and roll back with it; set `DB_CACHE_CONNECTION` to a separate connection to avoid that.

Additional stores go in a `src/config/cache.rs` file (absent in this project) that starts from `Cache::from_env(env)` inside a `#[config::section] fn cache(env: &Env) -> Cache` and calls `cache.add_store("reports", DatabaseStore::new().connection("reporting").table("report_cache"))`; register it with `mod cache;` in `src/config/mod.rs` and read it with `cache::store("reports")?`. A failover between other stores is `StoreConfig::failover(["redis", "database"])`.

### Reading and writing

`let name: Option<String> = cache::get("user:42:name").await?;` returns `None` on a miss; `cache::has(key)` checks existence, `cache::pull` reads and removes, and `cache::many([..])` returns `Vec<Option<T>>` in key order. `remember` is the workhorse; its closure returns `laravel::Result`, so `?` works inside, and an error propagates without caching:

```rust
use laravel::cache;
use laravel::prelude::*;

use crate::models::Post;

let titles: Vec<String> = cache::remember("posts:titles", 1.hour(), async || {
    Post::query()
        .filter(!Post::published_at.is_null())
        .pluck(Post::title)
        .await
})
.await?;
```

`flexible` serves a stale value while recomputing in managed background work. Fresh for 5 minutes; stale-but-served between 5 and 10; recomputed inline after 10. Move or clone captured data into the closure because it may run after the response is sent:

```rust
let posts: u64 = cache::flexible("posts:count", 5.minutes(), 10.minutes(), async || {
    Post::query().count().await
})
.await?;
```

Writes, conditional writes, bulk writes, counters:

```rust
use laravel::cache;
use laravel::prelude::*;
use serde_json::json;

cache::put("user:42:name", "Taylor", 10.minutes()).await?;
cache::put("settings", json!({ "theme": "dark" }), 1.day()).await?;

if cache::add("report:monthly:started", true, 10.minutes()).await? {
    // This request generates the report...
}

cache::put_many([("user:1:name", "Taylor"), ("user:2:name", "Abigail")], 10.minutes()).await?;
cache::touch("report:monthly", 30.minutes()).await?;

let hits = cache::increment_or_add("hits:203.0.113.7", 1, 1.minute()).await?;
let visits: Option<i64> = cache::increment("visits", 1).await?;
let remaining: Option<i64> = cache::decrement("credits", 1).await?;

cache::forget("user:42:name").await?;
cache::flush().await?;
```

`cache::memo()?` wraps the default store so repeated `get` calls for one key within a request hit the store once (`cache::store("reports")?.memo()` for another store); writes clear the memoized entry. Deserialization differs by method: `get` returns an **error** when the stored JSON does not match the requested type; `remember` and `flexible` treat it as a miss and recompute.

### Atomic locks

Locks on `database` and `redis` span all servers; `memory` locks only one process; `discard` enforces none.

```rust
use laravel::cache;
use laravel::prelude::*;

let lock = cache::lock("reports", 10.seconds())?;

if lock.acquire().await? {
    // Lock acquired for 10 seconds...

    lock.release().await?;
}
```

The closure form acquires, runs, and releases automatically (even on error or request cancellation); `None` means another process holds the lock. `block` waits, failing with `LockTimeout` (`423 Locked` from a handler):

```rust
let sent: Option<()> = cache::lock("invoices", 2.minutes())?
    .get(async || {
        // Send the invoices...

        Ok(())
    })
    .await?;

let report: String = cache::lock("reports", 10.seconds())?
    .block(5.seconds())
    .get(async || {
        // Generate the report...

        Ok(String::from("..."))
    })
    .await?;
```

To handle the timeout yourself, `match lock.block(5.seconds()).await` and test `error.is::<LockTimeout>()`. Cross-process release: capture `lock.owner().to_owned()`, pass it to a job, then `cache::restore_lock("processing", &self.owner)?.release().await?`. `force_release` ignores the owner. Long work calls `lock.refresh().await?` periodically (or `refresh_for(1.minute())` on a restored lock, which does not know its original duration).

### Custom drivers

Implement `laravel::cache::Store` (`get`, `put`, `add`, `increment`, `forget`, `flush`; optional `acquire_lock`/`release_lock`/`force_release_lock`/`refresh_lock`/`lock_owner` and `compare_and_swap` for rate limiting). Register with `app.cache().extend("memcached", async |_app, _definition| { ... })` inside `.with_services` in `src/app.rs`, declare `StoreConfig::custom("memcached")`, and set `CACHE_STORE=memcached`.

### Testing

Tests use `memory` (`src/testing.rs` sets `CACHE_STORE=memory`); each test starts with an empty, isolated cache:

```rust
use laravel::cache;
use laravel::testing::prelude::*;

#[laravel::test]
async fn reports_are_cached(app: Application) -> laravel::Result<()> {
    app.get("/reports/monthly").await.assert_ok();

    assert!(cache::has("report:monthly").await?);

    Ok(())
}
```

Expiry follows the application clock, so use `app.travel(..)` instead of sleeping.

---

## 3. File storage (`laravel::storage`)

### How it works

Files live on named disks; `FILESYSTEM_DISK` picks the default for the top-level functions. Paths are relative to the disk root; a path starting with `/` or containing `..` is rejected with `storage::InvalidPath`.

| Disk | Location | Access |
| --- | --- | --- |
| `local` | `storage/app/private` | Handlers and temporary URLs only. Default disk. |
| `public` | `storage/app/public` | Served at `/storage/<path>`, no symlink. |
| `s3` | Bucket from `AWS_*` | Requires the `s3` Cargo feature; bucket policy decides visibility. |

On Laravel Cloud, buckets attached in the dashboard are registered automatically under the chosen disk name (replacing a built-in disk of the same name) with no Cargo feature. From outside Cloud, register `LaravelCloudDisk::new(bucket, endpoint, key, secret)` (optionally `.public_url(..)`) in `src/config/filesystems.rs`.

### Configuration

| Variable | Purpose |
| --- | --- |
| `FILESYSTEM_DISK` | Default disk. |
| `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` | S3 credentials; omit both to use the SDK default chain (IAM roles). |
| `AWS_DEFAULT_REGION`, `AWS_BUCKET` | Region and bucket. |
| `AWS_ENDPOINT` | Custom endpoint (R2, Spaces, MinIO). |
| `AWS_USE_PATH_STYLE_ENDPOINT` | `true` for MinIO-style URLs. |
| `AWS_URL` | Base for public URLs (for example a CDN). |

Enabling S3 is a `Cargo.toml` change plus env:

```toml
[dependencies]
laravel-rust = { version = "0.1", features = ["s3"] }
```

```ini
FILESYSTEM_DISK=s3

AWS_ACCESS_KEY_ID=your-key
AWS_SECRET_ACCESS_KEY=your-secret
AWS_DEFAULT_REGION=us-east-1
AWS_BUCKET=your-bucket
```

Extra disks are added in `src/config/filesystems.rs` (absent in this project):

```rust
// src/config/filesystems.rs
use laravel::config::filesystems::{Filesystems, LocalDisk};
use laravel::config::{self, Env};

#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);

    filesystems.add_disk("documents", LocalDisk::new("storage/app/documents"));

    filesystems
}
```

A custom local disk is not served over HTTP until it has `.mount("/documents")` (temporary URLs only) and additionally `.public()` for direct downloads. Extra buckets use `S3Disk::new("bucket", "region")` with `.credentials(..)`, `.endpoint(..)`, `.path_style()`, `.public_url(..)`. `ReadThroughDisk::new("s3", "local")` reads from the primary and falls back to the secondary during migrations, promoting hits unless `.without_promotion()`.

### Reading, writing, deleting

```rust
use laravel::prelude::*;
use laravel::storage;

pub async fn store() -> laravel::Result<Redirect> {
    storage::put("reports/monthly.csv", "name,total\nTaylor,42\n").await?;

    Ok(Redirect::back())
}
```

`storage::disk("s3")?.put("reports/monthly.csv", "...").await?` targets a named disk with the same methods.

```rust
use laravel::storage;
use serde::Deserialize;

#[derive(Deserialize)]
struct Settings {
    theme: String,
    notifications: bool,
}

let contents = storage::get("reports/monthly.csv").await?;

let settings: Settings = storage::json("settings.json").await?;
```

`get` and `json` buffer the whole file and refuse more than 8 MiB with `storage::TooLarge`; use `storage::get_with_limit(path, 32 * 1024 * 1024)` or `storage::read_stream(path)` (its `.stream` field yields chunks via `try_next()`).

A missing file is `storage::NotFound`, which a handler renders as `500`. Convert to `404` when the user chose the name:

```rust
use laravel::prelude::*;
use laravel::storage::{self, Bytes, NotFound};

pub async fn show(Params(name): Params<String>) -> laravel::Result<Bytes> {
    match storage::get(&format!("reports/{name}")).await {
        Err(error) if error.is::<NotFound>() => Err(laravel::abort(404)),
        contents => contents,
    }
}
```

Downloads go through your handler so you can authorize them. `storage::download(path)?` prompts a save (chain `.name("Invoice.pdf")`), `storage::response(path)?` displays inline; both return `FileResponse` and `404` when missing. URLs, temporary URLs, and metadata:

```rust
let url = storage::disk("public")?.url("avatars/1.png").await?;
let url = storage::temporary_url("invoices/1.pdf", 5.minutes()).await?;
let upload = storage::temporary_upload_url("incoming/video.mp4", 5.minutes()).await?;
// Send upload.url, upload.method, and upload.headers to the browser...

let metadata = storage::metadata("reports/monthly.csv").await?; // .size, .content_type, .last_modified
```

`size`, `last_modified`, and `mime_type` also exist individually. Local temporary URLs are signed with `APP_KEY` and served from the disk mount; S3 and Laravel Cloud return presigned bucket URLs. `mime_type` comes from the filename or backend, never from the bytes, so do not rely on it for security.

Streaming, copying across disks, directories:

```rust
use laravel::http::client;
use laravel::storage;
use laravel::stream::TryStreamExt;

let export = client::get("https://partner.example.com/exports/orders.csv")
    .stream()
    .await?;

storage::disk("s3")?
    .write_stream("exports/orders.csv", export.chunks())
    .await?;

let local = storage::disk("local")?;
let s3 = storage::disk("s3")?;

local.copy_to_disk(&s3, "reports/annual.pdf").await?;
local.move_to_disk_as(&s3, "reports/annual.pdf", "archive/annual.pdf").await?;

let reports: Vec<String> = storage::files("reports")?.try_collect().await?;

storage::make_directory("reports/2026").await?;
storage::delete_directory("reports/2025").await?;
storage::delete("avatars/1.png").await?;   // succeeds even if missing
```

`copy` and `move_to` work within a disk; `all_files`, `directories`, `all_directories` complete the listing set. A cross-disk move deletes the original only after the copy succeeds.

### File uploads

Uploads arrive as `UploadedFile` fields on a validated input struct. `store` chooses a random filename with an extension derived from the contents; `store_as` lets you pick the name (never the client-supplied one):

```rust
use laravel::http::UploadedFile;
use laravel::prelude::*;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateAvatar {
    #[validate(required, image, max_kilobytes(2048))]
    avatar: UploadedFile,
}

pub async fn update(Valid(form): Valid<UpdateAvatar>) -> laravel::Result<Redirect> {
    let path = form.avatar.store("avatars").disk("public").await?;

    // Save the path on the user...

    Ok(Redirect::back())
}
```

With `store_as`, derive the name yourself: `form.avatar.store_as("avatars", format!("{}.{extension}", user.id)).disk("public").await?`, where `extension` comes from `form.avatar.extension().unwrap_or("png")` (inspected from the bytes, so safe after the `image` rule).

### Testing

`storage::fake(disk)` replaces any disk, including `s3`, with an empty temporary directory for the test:

```rust
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_can_upload_an_avatar(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    app.post("/avatar")
        .acting_as(&user)
        .attach("avatar", Attachment::from_path("tests/fixtures/avatar.png"))
        .await
        .assert_redirect();

    disk.assert_exists(&format!("avatars/{}.png", user.id)).await;

    Ok(())
}
```

The fake also provides `assert_missing` and `assert_contents`.

---

## 4. HTTP client (`laravel::http::client`)

### How it works

The client wraps reqwest; everything lives in `laravel::http::client`. Awaiting a request sends it and buffers the body. A `404` or `500` is still `Ok(response)`; `?` fails only on transport problems unless you chain `ensure_successful()`. Defaults: 30 s request timeout, 10 s connect timeout, `User-Agent: Laravel-Rust/<version>`.

### Making requests

```rust
use laravel::http::client;

let response = client::get("https://example.com/users").await?;
```

| `Response` method | Returns |
| --- | --- |
| `status()` | `StatusCode`, comparable with integers (`response.status() == 404`). |
| `successful()`, `redirect()`, `failed()`, `client_error()`, `server_error()` | Status-class booleans. |
| `header("x-name")`, `headers()` | `Option<&str>` / `&HeaderMap`. |
| `url()` | Final URL after redirects. |
| `bytes()`, `text()` | Body as `&Bytes` / `&str` (synchronous). |
| `json::<T>()` | Deserialized body as `Result<T, Error>`. |

`json()` decodes into any `Deserialize` struct (`let user: GitHubUser = client::get(url).await?.json()?;`) or into `serde_json::Value` when only a few fields matter. Request data, headers, authentication:

```rust
use laravel::http::client;
use serde_json::json;

client::post("https://example.com/users")
    .json(json!({ "name": "Steve", "role": "Network Administrator" }))
    .await?;

client::get("https://example.com/users")
    .query([("name", "Taylor"), ("role", "admin")])
    .await?;

client::post("https://example.com/users")
    .headers([("x-tenant", "acme"), ("x-locale", "en")])
    .header("idempotency-key", "user-1234")
    .json(json!({ "name": "Taylor" }))
    .await?;

let response = client::get("https://api.github.com/user")
    .token("your-token")
    .await?;

let response = client::get("https://example.com/user")
    .basic_auth("taylor@laravel.com", "secret")
    .await?;
```

`query` also accepts a `json!` object or a `Serialize` struct (use those for mixed value types). `.form([("name", "Sara")])` sends URL-encoded bodies, `body(text, content_type)` sends a raw body and `body_file(path, content_type)` streams a file. Multipart uploads use `.attach("report", Attachment::from_path("storage/app/reports/q3.pdf"))` or `Attachment::from_data(bytes, "avatar.png")` (`.named(..)`, `.mime(..)` to override), and an incoming `UploadedFile` can be forwarded with `.attach("photo", &form.photo)` inside the handler itself. `Authorization`, `Proxy-Authorization`, and `Cookie` are redacted from debug output.

Keep tokens in a config section (`#[derive(Clone, Section)] pub struct GitHub { #[env("GITHUB_TOKEN", required)] pub token: String }` in `src/config/services.rs`) and inject it as `Section<GitHub>`. Reusable templates and safe URL parameters:

```rust
use laravel::http::client::{self, PendingRequest};

use crate::config::services::GitHub;

fn github(config: &GitHub) -> PendingRequest {
    client::base_url("https://api.github.com")
        .token(&config.token)
        .accept_json()
        .ensure_successful()
}

// let user: serde_json::Value = github(&config).get("/user").await?.json()?;
```

Never `format!` user input into a URL; write `client::get("https://api.github.com/repos/{owner}/{repo}").url_parameters([("owner", "laravel"), ("repo", "framework")])`. `url_parameters` percent-encodes each value as a single path segment; `{+name}` expands without encoding.

### Timeouts, retries, errors

```rust
use laravel::http::client::{self, Backoff};
use laravel::prelude::*;

client::get("https://example.com").timeout(3.seconds()).await?;

client::get("https://api.github.com/users/taylorotwell")
    .timeout(2.seconds())
    .retry(5, Backoff::exponential(200.milliseconds()))
    .total_timeout(5.seconds())
    .await?;
```

`retry(attempts, delay)` takes a fixed span or `Backoff::exponential`. `Retry-After` on `429`/`503` is honoured when it fits the remaining budget. `retry_when(|error, attempt| ..)` filters which errors retry. Retrying resends the same request, so only retry idempotent calls.

| `client::Error` variant | Cause |
| --- | --- |
| `Error::Connection` | No response (unreachable host, TLS, timeout; `error.is_timeout()`). |
| `Error::Status` | Non-2xx with `ensure_successful` or `retry`; `error.response()` to inspect. |
| `Error::Decode` | `json()` failed to deserialize. |
| `Error::Invalid` | Bad URL or header. |

```rust
use laravel::http::client::{self, Error};

let request = client::get("https://api.github.com/users/taylorotwell")
    .ensure_successful();

match request.await {
    Ok(response) => {
        // ...
    }
    Err(Error::Connection(error)) if error.is_timeout() => {
        // ...
    }
    Err(Error::Status(response)) if response.status() == 404 => {
        // ...
    }
    Err(error) => return Err(error.into()),
}
```

Through `?` into `laravel::Error`, a handler responds `500` and logs the URL and the start of the body.

### Concurrency and streaming

```rust
use laravel::http::client;
use laravel::task;

let (repository, release) = task::try_join!(
    client::get("https://api.github.com/repos/laravel/framework").send(),
    client::get("https://api.github.com/repos/laravel/framework/releases/latest").send(),
)?;
```

Bound many requests with `stream::iter(..).map(|x| client::get(..).send()).buffered(5).collect()`. `stream()` resolves to a `StreamedResponse` when headers arrive; `chunks()` yields bytes (pipe into `storage::write_stream`), `events()` yields server-sent events (`event.data()`, `event.json()`), and `into_response()` buffers the remainder. While streaming, the timeout applies per chunk read.

### Configuring the client

Application-wide defaults are set by registering a `Client` with `app.instance` (not a lazy singleton) in `src/app.rs`:

```rust
use laravel::http::client::Client;
use laravel::prelude::*;

Application::configure()
    .with_services(|app| {
        app.instance(
            Client::new()
                .timeout(10.seconds())
                .connect_timeout(5.seconds())
                .user_agent("Acme/1.0")
                .before_sending(|request| request.header("x-tenant", "acme"))
                .after_response(|response| {
                    tracing::debug!(status = %response.status(), "API response");
                }),
        );
    })
```

`configure_transport(|transport| ..)` exposes reqwest's `ClientBuilder` (import `laravel::http::client::reqwest`). A dedicated `Client` for one integration should live in a service registered once with `app.instance(..)` and injected via `Inject<T>`, since each `Client` owns a connection pool. Logging: `LOG_LEVEL=info,laravel::http::client=debug`.

### Testing

```rust
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn shows_a_github_profile(app: Application) {
    let http = client::fake()
        .with(
            "api.github.com/users/*",
            json!({ "login": "taylorotwell", "name": "Taylor Otwell" }),
        )
        .with(
            "api.stripe.com/*",
            client::response()
                .status(402)
                .json(json!({ "error": "card_declined" })),
        )
        .with("example.com/health", 503)
        .with("*", "Hello World");

    app.get("/profile").await.assert_ok();

    http.assert_sent_count(1);
}
```

Patterns match anywhere in the URL with `*` wildcards, in registration order; unmatched requests get an empty `200`. Also: `client::failed_connection()`, `client::sequence().push(..).when_empty(..)`, closures receiving `&Request`, `.prevent_stray_requests()`, `.allow_stray_requests([..])`, and `assert_sent(|request| ..)`, `assert_not_sent`, `assert_sent_count`, `assert_nothing_sent`, `sent()`, `recorded()`. `Request` exposes `method`, `url`, `header`, `has_header`, `headers`, `body`, `data`, `json`, `files`, `has_file`. Keep the handle alive for the whole test; faked requests still run hooks and retries without sleeping. Third-party SDKs with their own client are not intercepted.

---

## 5. Feature flags (`laravel::feature`)

### How it works

A flag is a function annotated with `#[flag]` that computes the initial value for a scope (`&User`, `&Team`, `Option<&User>` for guests, or none for application-wide flags). The result is stored so the scope keeps the same outcome until updated or purged. Flags are discovered automatically and conventionally live in `src/features.rs`. `#[flag]` also generates a unit struct with the function's name, which is what you pass to checks, so misspellings fail at compile time.

### Configuration

| Variable | Default | Purpose |
| --- | --- | --- |
| `FEATURE_STORE` | `database` | `database`, `memory`, or a custom store. `memory` is used automatically when no database is configured. |
| `DB_FEATURE_CONNECTION` | Default connection | Connection for the database store. |
| `DB_FEATURE_TABLE` | `features` | Table name. |

The `features` table is **not** created by default:

```rust
// database/migrations/2026_01_01_000000_create_features_table.rs
laravel::feature::table!();
```

### Defining flags

```rust
// src/features.rs
use laravel::feature::flag;
use laravel::lottery::Lottery;

use crate::models::User;

#[flag]
pub fn new_api(user: &User) -> bool {
    user.is_staff || Lottery::odds(1, 100).draw()
}
```

Use `#[flag(name = "new_api")]` to keep the stored name when renaming a function. A flag may be `async` and return `laravel::Result<bool>` to query the database, and may take `Inject<T>` and `Section<T>` parameters after the scope; these are resolved only on a scope's first check. Rich values return `Option<T>` with `T: Serialize + Deserialize + Clone`:

```rust
use laravel::feature::flag;
use serde::{Deserialize, Serialize};

use crate::models::User;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ButtonColor {
    BlueSapphire,
    SeafoamGreen,
    TartOrange,
}

#[flag(name = "purchase-button")]
pub fn purchase_button(user: &User) -> Option<ButtonColor> {
    Some(match user.id % 3 {
        0 => ButtonColor::BlueSapphire,
        1 => ButtonColor::SeafoamGreen,
        _ => ButtonColor::TartOrange,
    })
}
```

Guest-aware flags take `Option<&User>` (`None` for guests; all guests share one stored value). Application-wide flags take no parameter (`#[flag] pub fn maintenance_banner() -> bool { false }`).

### Checking flags

```rust
use laravel::prelude::*;

use crate::features;
use crate::models::User;

pub async fn index(user: Authenticated<User>) -> laravel::Result<Response> {
    if user.features().active(features::new_api).await? {
        return servers::v2::index().await;
    }

    servers::v1::index().await
}
```

`user.features().value(features::purchase_button).await?` returns the typed `Option<ButtonColor>`. Values are cached in memory for the rest of the request. Other scopes implement `laravel::feature::HasFeatures` with a single method, `fn feature_key(&self) -> ScopeKey { ScopeKey::new("Team", self.id) }`; the scope kind string must stay permanent because changing it orphans stored values, and a flag typed `&Team` cannot be checked on a `User`. For guests, extract `Auth<User>` and call `.features()` on the `Option<User>` from `auth.user().await?`, or use `feature::guest::<User>()`. Application-wide checks use `feature::active(features::maintenance_banner).await?`. Avoid N+1 lookups with `feature::load(features::billing_v2, &teams).await?`.

Routes are guarded with `.middleware(RequireFeature::new(features::new_api))` (`400` when inactive; `.otherwise(async || Redirect::to("/upgrade"))` for a custom response). `user.features().all().await?` returns a JSON object keyed by stored name for Inertia `share`; server-rendered templates get `{% if feature("new_api") %}` after appending `ShareFeatures::<User>::new()` to the `web` middleware group. Hiding UI never protects a route.

### Updating values

```rust
user.features().activate(features::new_api).await?;

user.features()
    .activate_with(features::purchase_button, ButtonColor::TartOrange)
    .await?;

user.features().deactivate(features::new_api).await?;
user.features().forget(features::purchase_button).await?;

feature::everyone().activate(features::new_api).await?;
```

`everyone()` only modifies stored rows; unchecked users still get the function's result, so update the function when finalising a rollout. `laravel feature:purge [names..]`, `--except`, and `--except-defined` delete stored rows. `feature::find(&name)` returns an `AnyFlag` for admin UIs; `feature::defined()` lists every flag. Custom backends implement `laravel::feature::FeatureStore` and register via `app.features().extend("redis", |_app| async { Ok(RedisFeatureStore) })`.

### Testing

Tests use the `memory` store (`FEATURE_STORE=memory` in `src/testing.rs`), so no table is needed:

```rust
use laravel::feature;
use laravel::testing::prelude::*;

use app::features::{self, ButtonColor};

#[laravel::test]
async fn the_new_api_lists_servers(app: Application) {
    feature::fake(features::new_api, true);
    feature::fake(features::purchase_button, Some(ButtonColor::TartOrange));

    app.get("/api/servers").await.assert_ok();
}
```

`feature::fake_using(features::new_api, |user| user.id == 1)` varies by scope. Prefer `feature::fake` over `Lottery::fix` in HTTP tests, because session cleanup and `ShareFeatures` may consume fixed draws first.

---

## 6. Processes (`laravel::process`)

### How it works

`process::run` executes a program and waits. Arguments are an array; nothing passes through a shell unless you use `Process::shell`. Stdout, stderr, and exit code are captured; the default timeout is 60 seconds; a cancelled request or dropped handle terminates the child (and its process group on Unix).

```rust
use laravel::process;

pub async fn show() -> laravel::Result<String> {
    let result = process::run(["git", "log", "-1", "--format=%h %s"]).await?;

    Ok(result.output().into_owned())
}
```

```rust
result.command();       // "git log -1 '--format=%h %s'"
result.successful();    // exited with code 0
result.failed();        // exited with another code, or was killed
result.exit_code();     // Some(0), or None when killed
result.output();        // standard output, as text
result.error_output();  // standard error, as text
result.see_in_output("Merge");
result.see_in_error_output("warning");
```

A non-zero exit is `Ok(result)`; `ensure_successful()` converts it into `ProcessFailed` (`500` from a handler). `run` itself errors when the binary cannot start (`io::Error` with `ErrorKind::NotFound`) or on `ProcessTimedOut` (`error.result()` has captured output, `error.is_idle()` tells which timeout fired); inspect with `error.downcast_ref::<ProcessTimedOut>()`.

```rust
let result = process::run(["git", "pull"]).await?.ensure_successful()?;

let result = Process::shell("cat storage/logs/*.log | grep -c ERROR")
    .run()
    .await?;
```

Never interpolate untrusted input into `Process::shell`; pass it as arguments to `Process::new`.

### Options

```rust
use laravel::prelude::*;
use laravel::process::Process;

let result = Process::new(["bash", "import.sh"])
    .path("scripts")
    .timeout(2.minutes())
    .env("IMPORT_PATH", "storage/imports")
    .run()
    .await?;
```

- `path(..)`: relative to the base path, or absolute.
- `timeout(span)`, `forever()`, `idle_timeout(span)`.
- `env`, `envs([..])`, `remove_env`, `without_inheriting_env()` (then pass `PATH` explicitly) to keep `APP_KEY` away from untrusted programs.
- `input("...")` writes stdin and closes it; otherwise stdin is closed immediately.
- `on_output(|output| ..)` receives chunks (`output.kind()` is `OutputKind::Stdout`/`Stderr`, `output.text()`, `output.bytes()`); `quietly()` stops buffering output into the result.

### Starting, streaming, stopping

`Process::new(["bash", "import.sh"]).forever().start()?` returns a `RunningProcess` immediately; `import.wait().await?.ensure_successful()?` collects the result later. `RunningProcess` has `id()`, `running()`, `chunks()` (an async stream, once per process), `wait_until(|output| output.text().contains("Listening"))` (returns `false` if the process exited first), `stop(10.seconds())` (SIGTERM then kill on Unix), and `signal(Signal::User2)` on Unix. Run several concurrently with `task::try_join!(process::run(..), process::run(..))`.

### Testing

```rust
use laravel::process::{self, Invocation};
use laravel::testing::prelude::*;

#[laravel::test]
async fn importing_runs_the_script(app: Application) {
    let processes = process::fake()
        .with("git rev-parse *", "a1b2c3\n")
        .with(
            "bash import.sh",
            process::result()
                .output("Importing...\n")
                .error_output("No such file\n")
                .exit_code(1),
        )
        .with("ls *", process::sequence(["first\n", "second\n"]));

    app.post("/imports").await.assert_ok();

    processes.assert_ran("bash import.sh");
}
```

Unmatched commands succeed with empty output unless `.prevent_stray_processes()` is chained. A closure `|process: &Invocation| process::result().output(..)` can compute results from `process.input()`. Failures: `process::result().timed_out()`, `.failed_to_start(io::ErrorKind::NotFound)`. Assertions: `assert_ran`, `assert_ran_times`, `assert_not_ran`, `assert_ran_in_order([..])`, `assert_ran_where(|process| ..)`, `assert_nothing_ran`. `Invocation` exposes `command`, `program`, `arguments`, `path`, `timeout`, `env`, `input`; compare `program()`/`arguments()` for exact lists because `command()` quotes arguments with spaces. Keep the handle alive; dropping it restores real execution.

---

## 7. Utilities

### 7.1 Time (`laravel::time`, `laravel::now()`)

Jiff is re-exported as `laravel::time`.

| Type | Use |
| --- | --- |
| `ZonedDateTime` | Instant plus timezone; what `laravel::now()` returns (UTC). Formatting and calendar math. |
| `Timestamp` | Timezone-independent instant; database columns and comparisons. |
| `civil::Date` | Calendar date without time. |

The `Dates` trait (in the prelude) adds `is_past`, `is_future`, `is_today`, `is_tomorrow`, `is_yesterday`, `is_weekend`, `is_weekday`, `is_same_day`, `is_between`, `plus`, `minus`, `diff_in_days/hours/minutes/seconds`, `for_humans`, `compact_for_humans`, `format`. `ToSpan` (also in the prelude) turns integers into spans: `5.minutes()`, `1.week()`, `2.hours().minutes(30)`.

```rust
use laravel::time::{Dates, ToSpan};

let now = laravel::now();

now.year();                      // 2026
now.format("%B %-d, %Y");        // October 5, 2026
now.format("%A, %-I:%M %p");     // Monday, 2:30 PM

now.plus(1.week());
now.minus(3.days());
now.plus(1.month());             // A month after January 31 is February 28

let chicago = laravel::now().in_tz("America/Chicago")?;
```

`format` panics on an invalid directive, so cover formats with tests. A `Timestamp` formats in UTC; `in_tz` first. Templates offer `{{ post.created_at|date }}`, `|date("%b %-d, %H:%M")`, `|date(tz="America/Chicago")`, and `|for_humans`.

```rust
if user.created_at.plus(30.days()).is_past() {
    return Ok(Redirect::to("/billing").into_response());
}

let trial_ends_at = user.created_at.plus(30.days());

let days_left = laravel::now().timestamp().diff_in_days(&trial_ends_at);

user.created_at.for_humans();           // 3 minutes ago
user.created_at.compact_for_humans();   // 3m ago
```

Jiff's `start_of_day()?`, `end_of_day()?`, `first_of_month()?`, `last_of_month()?`, `round(Unit::Minute)?`, `since`, `until`, `checked_add`, `checked_sub` are available. Parse with `"2026-10-05T19:30:00Z".parse::<Timestamp>()?` or build with `civil::date(2026, 10, 5).at(14, 30, 0, 0).in_tz("America/Chicago")?`. Store `Timestamp` in models (it maps to `timestamps()` columns and serializes as RFC 3339); `DB_TIME_PRECISION` controls stored precision (default microseconds).

Framework durations (`cache::put`, job delays, `temporary_url`) are spans. Configured durations are `ExactDuration` values that compare against spans and deref to `std::time::Duration`; assign with `.into()`, as this project's `src/config/cors.rs` does with `max_age: Some(0.seconds().into())`.

Testing: in a `#[laravel::test]`, `app.travel(31.days());` moves the clock and then holds it still until `app.travel_back()`, so `app.get("/dashboard").acting_as(&user).await.assert_redirect_to("/billing")` passes for the trial check above without sleeping. `travel_to(time)`, `freeze_time()`, and `freeze_second()` are also available, and each test has its own clock.

### 7.2 Strings (`laravel::str`, the `Str` trait)

`Str` is an extension trait on `&str` and `String`, imported by the prelude (or `use laravel::str::Str`). Lengths count Unicode characters. Slicing methods return `&str`; transforming methods return `String`.

```rust
use laravel::prelude::*;

let slug = "My First Post".slug();                                       // my-first-post
let label = "first_name".headline();                                     // First Name
let table = "BlogPost".snake().plural();                                 // blog_posts
let preview = "Thanks for the detailed write-up on queues".limit(20);    // Thanks for the detai...
```

| Group | Methods |
| --- | --- |
| Case | `snake`, `kebab`, `studly`, `camel`, `title`, `headline`, `upper_first`, `lower_first`, `split_upper`, `slug`, `slug_with("_")`, `ascii` |
| Plurals | `plural`, `singular` (English; last word of `BlogPost`) |
| Substrings | `after`, `after_last`, `before`, `before_last`, `between`, `between_first`, `chop_start`, `chop_end`, `take` |
| Replacing | `start`, `finish`, `replace_last`, `replace_start`, `replace_end`, `swap(&[(from, to)])`; std `replace`/`replacen` otherwise |
| Shortening | `limit`, `limit_with`, `words`, `words_with`, `excerpt` (`Option`), `word_wrap`, `word_count` |
| Padding/masking | `pad_start`, `pad_end`, `pad_both`, `mask('*', 3..)`, `squish`, `deduplicate('/')`, `digits` |
| Matching | `resembles("posts/*")` (whole string, case-sensitive) |

`"Café".slug()` keeps the accent; call `.ascii()` first to drop it. Random values use the OS CSPRNG:

```rust
use laravel::str::{self, Ulid, Uuid};

let token: String = str::random(40);         // 40 letters and digits
let password: String = str::password(16);    // letters, digits, and symbols
let id: Uuid = str::uuid();                  // a version 4 UUID
let ordered: Uuid = str::uuid7();            // a version 7 UUID, which sorts by time
let ulid: Ulid = str::ulid();                // a ULID, such as 01K7XRWX0E4CMFRGZ8F5T0XFJN
```

`uuid7` and `ulid` sort chronologically and suit primary keys; models with `Uuid`/`Ulid` keys generate them automatically.

### 7.3 Lottery (`laravel::lottery::Lottery`)

`let survey = Lottery::odds(1, 20).draw();` (from `laravel::lottery::Lottery`) is `true` on roughly one call in twenty. Every `draw()` is independent. For one draw per user kept forever, draw inside a `#[flag]` function. The framework draws (2 in 100 requests) to prune expired sessions.

```rust
Lottery::always_win();                 // Every draw wins, whatever its odds...
Lottery::always_lose();                // Every draw loses, whatever its odds...
Lottery::fix([true, false]);           // The next draw wins, then one loses, then draws are random again...
Lottery::determine_results_normally(); // Draws are random again...
```

These control every draw in the test's application (session cleanup and feature flags included) and are isolated per test.

---

## 8. Where it lives in this project

| Item | State in `portfolio` |
| --- | --- |
| `Cargo.toml` features on `laravel-rust = "0.2"` | `database-postgres`, `redis`, `sqs`. |
| Optional features **not** enabled | `s3`, `ses`, `opentelemetry`, `search`, `reverb` (also `database-mysql`, `database-sqlite`). |
| `database/migrations/0001_01_01_000001_create_cache_table.rs` | Present; exactly `laravel::cache::tables!();` (creates `cache` and `cache_locks`). |
| `features` table migration | **Absent.** Only `create_users_table`, `create_cache_table`, `create_jobs_table` exist. Add `laravel::feature::table!();` before using flags with `FEATURE_STORE=database`. |
| `src/features.rs` | **Absent.** No `#[flag]` functions; `src/lib.rs` has no `features` module. |
| `src/config/` | `cors.rs`, `database.rs`, `services.rs` (a `Sentry` section reading optional `SENTRY_DSN`). No `cache.rs` or `filesystems.rs`, so only built-in stores and disks exist. |
| `.env.example` cache | `CACHE_STORE=database`, `DB_CACHE_CONNECTION=`, `DB_CACHE_TABLE=cache`, `DB_CACHE_LOCK_CONNECTION=`, `DB_CACHE_LOCK_TABLE=cache_locks`. Redis is wired (`REDIS_URL=redis://127.0.0.1:6379`, `REDIS_DB=0`, `REDIS_CACHE_DB=1`), so `CACHE_STORE=redis` is a one-line switch. |
| `.env.example` storage | `FILESYSTEM_DISK=local`; `AWS_ACCESS_KEY_ID=`, `AWS_SECRET_ACCESS_KEY=`, `AWS_DEFAULT_REGION=us-east-1`, `AWS_BUCKET=`, `AWS_USE_PATH_STYLE_ENDPOINT=false` present but empty; `AWS_ENDPOINT`/`AWS_URL` not listed. The `AWS_*` block is shared with the SQS driver (`SQS_PREFIX`, `SQS_QUEUE`, `SQS_SUFFIX`). |
| `.env.example` features | No `FEATURE_STORE` entry; the default `database` applies in development. |
| `storage/` | `storage/app/` and `storage/logs/`, each with a `.gitignore` of `*` / `!.gitignore`. The `storage/app/private` and `storage/app/public` subdirectories are not pre-created. Logs go to stderr (`LOG_CHANNEL=stderr`), so `storage/logs/` stays empty. |
| Root `.gitignore` | `/target`, Node/Vite artefacts, `/public/build`, `/public/hot`, `/bootstrap/ssr`, `.env`, `/.cargo/config.local.toml`. Storage contents are ignored by the nested files. |
| `src/testing.rs` | Overrides `CACHE_STORE=memory`, `FEATURE_STORE=memory`, `QUEUE_CONNECTION=sync`, `SESSION_DRIVER=memory`, `SEARCH_ENGINE=database`, and calls `.refresh_database()`. |
| HTTP client | Shared default `Client` (30 s / 10 s / `Laravel-Rust/<version>`); `src/app.rs` has no `.with_services`. |
| Usage in `src/` | Nothing yet calls `laravel::cache`, `laravel::storage`, `laravel::http::client`, `laravel::feature`, or `laravel::process`. |

---

## 9. Footguns & gotchas for a PHP developer

1. **Always `laravel::now()`.** `SystemTime::now()` and Jiff's `ZonedDateTime::now()` ignore the application clock, so `app.travel(..)`/`freeze_time()` will not affect them and cache expiry will not line up in tests.
2. **`laravel::now()` is a `ZonedDateTime`, not a `Timestamp`.** Call `.timestamp()` before comparing with `created_at: Timestamp` or passing to `diff_in_days`. Timestamps format in UTC.
3. **No `app.timezone`.** Everything is UTC; `is_today()` on a UTC value may be wrong for a Chicago user. Convert with `in_tz` first.
4. **Durations are spans, never integers.** `cache::put("k", v, 600)` does not compile; write `10.minutes()`. Config fields take `ExactDuration`, so `.into()` the span.
5. **Cache values are JSON, typed on read.** `cache::get::<String>` on a key holding a number is `Err`, not `None`; `remember`/`flexible` recover by recomputing.
6. **Every cache write needs a TTL; there are no tags** and no `rememberForever`.
7. **`cache::flush()` ignores `CACHE_PREFIX`** and empties the whole table or Redis database. Keep the Redis `cache` connection on its own database (`REDIS_CACHE_DB=1`).
8. **Locks from `acquire()`/`block()` are not released on drop or panic.** Use `.get(async || ..)` for automatic release, or `release()` explicitly with a duration longer than the work (or `refresh()`).
9. **Cache writes join open database transactions** on the same connection and roll back with them. Use `DB_CACHE_CONNECTION` if that matters.
10. **`memory` is per process.** `cache:clear` cannot reach a running server's memory store; restart it.
11. **The `public` disk is served at `/storage` automatically.** No `storage:link`, no symlink. `local` files are reachable only through signed `temporary_url`s. Custom local disks need `.mount(..)` and `.public()`.
12. **S3 needs the `s3` Cargo feature** in `Cargo.toml` and a rebuild; `FILESYSTEM_DISK=s3` alone is not enough. Laravel Cloud Object Storage does not need it.
13. **`storage::get` caps at 8 MiB** (`storage::TooLarge`); use `get_with_limit` or `read_stream`/`write_stream`.
14. **`storage::NotFound` renders as `500`, not `404`.** Convert it when the user supplies the filename.
15. **Never pass `client_name` to `store_as`.** Use `extension()` (content-derived) and your own filename.
16. **The HTTP client module is `laravel::http::client`.** A 4xx/5xx is `Ok(response)` until `ensure_successful()`; `json()`/`text()` are synchronous. Use `url_parameters`, not `format!`, for user input in URLs.
17. **Register a shared `Client` with `app.instance`, not a lazy singleton**, and never build a `Client` per request (each owns a connection pool).
18. **Flags use `#[flag]` from `laravel::feature::flag`,** which generates a unit struct named like the function. `let new_api = ...` will not compile; write `features::new_api`.
19. **`FEATURE_STORE` defaults to `database` but the `features` table does not exist here.** Add the `laravel::feature::table!()` migration or set `FEATURE_STORE=memory`.
20. **Renaming a flag orphans stored rows**; use `#[flag(name = "...")]`. `feature::everyone()` only touches existing rows, so update the function too.
21. **`Lottery::fix` is consumed by framework draws** (session pruning, `ShareFeatures`) before your handler. Prefer `always_win`/`always_lose` or `feature::fake`.
22. **Processes take argument arrays, not strings.** `process::run(["git", "pull"])`. `Process::shell` must never see untrusted input. Default timeout is 60 s; non-zero exit is `Ok` until `ensure_successful()`.
23. **Fake handles must stay alive.** `let http = client::fake();`, `let processes = process::fake();`; binding to `_` drops them and restores real behaviour.
24. **Spawn with `laravel::task::spawn`, not `tokio::spawn`,** when background work needs the cache or HTTP client context.
25. **Trait methods need their imports.** `"x".slug()`, `date.is_past()`, `5.minutes()`, and `.features()` come from `Str`, `Dates`, `ToSpan`, and `HasFeatures`; without `use laravel::prelude::*` the compiler says the method does not exist.
26. **`format` with a bad directive panics**; `plural`/`singular` are English-only; `limit` counts characters, not bytes.

---

## 10. Doc references

All paths are under `/home/felipe/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-0.2.0/docs/`.

- `cache.md`: `#configuration`, `#the-database-store`, `#the-redis-store`, `#failing-over`, `#defining-your-own-stores`, `#retrieving-items`, `#retrieve-and-store`, `#stale-while-revalidate`, `#storing-items`, `#counters`, `#removing-items`, `#memoizing-reads`, `#atomic-locks`, `#managing-locks`, `#managing-locks-across-processes`, `#refreshing-locks`, `#logging`, `#custom-drivers`, `#testing`.
- `filesystem.md`: `#configuration`, `#the-public-disk`, `#laravel-cloud-object-storage`, `#s3-compatible-disks`, `#read-through-disks`, `#obtaining-disk-instances`, `#on-demand-disks`, `#retrieving-files`, `#downloading-files`, `#file-urls`, `#temporary-urls`, `#file-metadata`, `#storing-files`, `#streaming-large-files`, `#copying-and-moving-files`, `#file-uploads`, `#deleting-files`, `#directories`, `#testing`.
- `http-client.md`: `#making-requests`, `#responses`, `#request-data`, `#attaching-files`, `#headers`, `#authentication`, `#base-urls-and-reusable-requests`, `#url-parameters`, `#timeouts`, `#retries`, `#error-handling`, `#concurrent-requests`, `#streaming-responses`, `#server-sent-events`, `#configuring-the-client`, `#transport-options`, `#dedicated-clients`, `#logging`, `#faking-responses`, `#response-sequences`, `#fake-callbacks`, `#faking-streamed-responses`, `#inspecting-requests`, `#stray-requests`.
- `feature-flags.md`: `#storage`, `#the-features-table`, `#defining-features`, `#stored-names`, `#services-and-config`, `#rich-values`, `#checking-features`, `#users`, `#teams-and-other-scopes`, `#guests`, `#application-wide-features`, `#middleware`, `#sharing-features-with-pages`, `#eager-loading`, `#updating-values`, `#every-scope-at-once`, `#purging-features`, `#flags-by-name`, `#custom-stores`, `#testing`.
- `processes.md`: `#running-processes`, `#failed-processes`, `#shell-commands`, `#process-options`, `#working-directory`, `#timeouts`, `#environment-variables`, `#input`, `#process-output`, `#starting-processes`, `#reading-output-as-it-arrives`, `#waiting-for-output`, `#signals-and-stopping`, `#concurrent-processes`, `#testing`, `#faking-results`, `#faking-failures`, `#preventing-stray-processes`, `#available-assertions`.
- `lottery.md`: `#drawing`, `#testing`.
- `strings.md`: `#case`, `#plurals`, `#substrings`, `#replacing`, `#shortening-and-wrapping`, `#padding-masking-and-cleaning`, `#matching`, `#random-strings-and-identifiers`.
- `time.md`: `#the-current-time`, `#timezones`, `#formatting-dates`, `#dates-in-views`, `#date-arithmetic`, `#comparing-dates`, `#the-time-between-dates`, `#lengths-of-time`, `#parsing-dates`, `#storing-and-serializing-dates`, `#testing`.
- `testing.md`: `#configuring-your-tests`, `#time-travel`. `prelude.md`: `#what-the-prelude-includes`. `structure.md`: `#the-storage-directory`.
- Cargo feature names verified against the crate's `Cargo.toml` `[features]` table (`database-postgres`, `database-mysql`, `database-sqlite`, `redis`, `sqs`, `s3`, `ses`, `opentelemetry`, `search`, `reverb`).
