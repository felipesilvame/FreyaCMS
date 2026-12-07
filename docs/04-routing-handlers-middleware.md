# HTTP Layer: Routing, Handlers, Middleware, Requests, Responses, Sessions & Rate Limiting

This document describes how an HTTP request travels through this application: from `src/app.rs` and the route files in `src/routes/`, through the middleware groups, into a handler function in `src/http/handlers/`, and back out as a response. It is written for a developer who knows Laravel PHP and is new to Rust and to `laravel-rust` 0.2.0 (imported as `laravel::`). Every API named here comes from the framework's bundled docs for this exact version; where this project's starter files use an API, the file is named.

---

## 1. Coming from Laravel PHP

| Laravel PHP | Laravel for Rust (this project) | Notes |
| --- | --- | --- |
| `routes/web.php` | `src/routes/web.rs`, `pub fn routes(route: &mut Router)` | Registered in `src/app.rs` with `routing.web(routes::web::routes)`. Runs the `web` middleware group. |
| `routes/api.php` | `src/routes/api.rs`, same signature | Registered with `routing.api(..)`. Stateless `api` group, `/api` prefix added automatically. |
| `routes/channels.php` | `src/routes/channels.rs`, `pub fn routes(channel: &mut Channels)` | Registered with `routing.channels(..)`. Out of scope here (see broadcasting). |
| `Route::get('/x', [Ctrl::class, 'show'])` | `route.get("/x", posts::show)` | The handler is a plain `async fn` referenced by path, not a string. |
| Controllers (`PostController`) | Handler modules (`src/http/handlers/posts.rs`) with `index`, `show`, `store`, ... | No class; a module of free functions. |
| `Route::resource('photos', ...)` | `resource!(photos)` | Seven CRUD routes from a module's public functions. |
| `Route::prefix('/admin')->middleware('auth')->group(fn () => ...)` | `route.prefix("/admin").middleware(Authenticate).group(\|route\| { .. })` | |
| `Route::middleware('auth')` / `->middleware('verified')` | `.middleware(Authenticate)` / `.middleware((Authenticate, RequireVerifiedEmail))` | Middleware are types or `#[middleware]` functions, not string aliases. |
| `->withoutMiddleware(VerifyCsrfToken::class)` | `.without_middleware::<PreventRequestForgery>()` | Used by this project's web fallback. |
| `Route::fallback(...)` | `route.fallback(..)` | |
| `Route::redirect('/a', '/b')` / `permanentRedirect` | `route.redirect("/a", "/b")` / `route.permanent_redirect(..)` | |
| `Route::view('/about', 'about')` | `route.view("/about", "about")` or `route.inertia("/pricing", "Pricing")` | |
| `Route::domain('{account}.example.com')` | `route.domain("{account}.example.com").group(..)` | |
| Route model binding `(Post $post)` | Handler argument `post: Post` | `{post:slug}` for a custom column. |
| `$request->route('id')` / typed params | `Params<u64>`, `Params<(u64, u64)>`, `Params<MyStruct>` | Also `request.route("name")` / `request.route_as::<T>("name")`. |
| `$request->validate([...])` / FormRequest | `Valid<T>` with a `#[laravel::input]` struct | Must be the last argument. See the validation doc. |
| `$request->input()` / `$request->all()` | `request.parse::<T>()` (body) | Body only; typed struct, never an untyped array. |
| `$request->query()` | `Query<T>` with `#[laravel::query]`, or `request.query::<T>().await?` | Query string only. |
| `$request->json()` | `request.json::<T>()?` | For top-level arrays/scalars. |
| `$request->getContent()` | `request.content()` | Raw bytes (e.g. webhook signatures). |
| `$request->user()` / `auth()->user()` | `Authenticated<User>` argument, or `request.user()` / `Auth<User>` | `Authenticated` redirects guests before the handler runs. |
| `app(Service::class)` injection | `Inject<Service>` argument | Container service. |
| `response()->json($x)` | `Json(x)` | Any `Serialize` value. |
| `response($body, 202)` | `(StatusCode::ACCEPTED, body)` or `.with_status(202)` | |
| `->header('X', 'y')` | `.with_header("x", "y")` / `.with_headers([..])` | |
| `->cookie(...)` / `->withoutCookie()` | `.with_cookie(("theme", "dark"))` / `.without_cookie("theme")` | |
| `redirect()->route('posts.show', $post)` | `redirect!(posts::show, &post)` or `Redirect::route(handler, params)` | |
| `redirect('/x')` / `back()` | `Redirect::to("/x")` / `Redirect::back()` | |
| `redirect()->intended()` | `Redirect::intended(dashboard::show, ())` | |
| `->with('status', '...')` | `.with("status", "...")` on a `Redirect` | `web` group only (needs the session). |
| `route('posts.show', $post)` | `route!(posts::show, &post)?` | Returns `laravel::Result<String>`. |
| Named routes (`->name('posts.show')`) | **No equivalent.** Routes are identified by their handler function. | In templates, use the handler path string: `route("posts::show", post)`. |
| `url('/path')` | `url::to("/path")` | |
| `URL::signedRoute` / `temporarySignedRoute` | `url::signed_route(..)` / `url::temporary_signed_route(..)` | |
| `signed` middleware | `ValidateSignature` | |
| `session()->get/put/flash` | `Session` argument: `session.get`, `session.put`, `session.flash` | `web` group only. |
| `$request->cookie('x')` | `request.cookie("x")` | Decrypted on `web` routes. |
| `cookie('name', 'v', 60)` | `Cookie::new("name", "v").max_age(60.minutes())` | |
| `VerifyCsrfToken::$except` | `middleware.replace(PreventRequestForgery::new().except(["stripe/*"]))` in `src/app.rs` | |
| `@csrf` / `csrf_token()` | `{{ csrf_field() }}` / `{{ csrf_token() }}` in views; `XSRF-TOKEN` cookie for JS | |
| `RateLimiter::for('api', fn ...)` + `throttle:api` | **No named limiters.** `Throttle::per_minute(60)` middleware, or a `#[middleware]` fn that builds a `Throttle` per request. | |
| `throttle:60,1` | `.middleware(Throttle::per_minute(60))` | |
| `RateLimiter::attempt/hit/clear` | `rate_limit::attempt / check / hit / clear` | |
| `Kernel::$middleware` (global) | `with_middleware(\|middleware, _\| middleware.append(..))` in `src/app.rs` | |
| `Kernel::$middlewareGroups['web']` | `middleware.web(\|web\| web.append(..))` | |
| `Kernel::$middlewareAliases` | **No equivalent.** Middleware are referenced by type or function. | |
| `abort(404)` | `laravel::abort(404)` (fn, used in this project's fallbacks), `laravel::abort!(403)` (macro, inside middleware), `laravel::abort_unless(cond, 403)?` | |
| `php artisan route:list` | `laravel route:list` (or `cargo run -- route:list`) | `-v` shows middleware, `--json`, `--path=`, `--handler=`. |
| `config/cors.php` | `src/config/cors.rs` (`#[config::section] fn cors() -> Cors`) | |
| `/up` health route | `routing.health("/up")` in `src/app.rs` | |
| (new) | **Axum extractors**: every handler argument is an extractor built from the request. | Laravel's `Query<T>`/`Valid<T>` are preferred over Axum's. |
| (new) | **Tower layers**: `middleware.append(layer(CompressionLayer::new()))`. | Any Tower layer can be a middleware. |

---

## 2. Where the pieces live in this project

| Concern | File |
| --- | --- |
| Route files registration, middleware groups, health route | `src/app.rs` |
| Web routes (sessions, cookies, CSRF, Inertia) | `src/routes/web.rs` |
| API routes (stateless, `/api` prefix) | `src/routes/api.rs` |
| Broadcast channels | `src/routes/channels.rs` |
| Handlers (one module per resource) | `src/http/handlers/*.rs`, declared in `src/http/handlers/mod.rs` |
| App middleware | `src/http/middleware/mod.rs` (`example_middleware`), `src/http/middleware/handle_inertia_requests.rs` |
| CORS configuration | `src/config/cors.rs` |
| HTTP feature tests | `tests/welcome.rs`, `tests/api.rs` |

`src/app.rs` as shipped:

```rust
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
```

`src/routes/web.rs` as shipped:

```rust
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::welcome;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
```

`src/routes/api.rs` as shipped:

```rust
pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.fallback(async || laravel::abort(404));
}
```

What `laravel route:list -v` prints for this project today (run from the built binary):

```text
Method         URI                 Handler
GET|HEAD       /                   welcome::show
                                   ⇂ EncryptCookies
                                   ⇂ StartSession
                                   ⇂ PreventRequestForgery
                                   ⇂ HandleInertiaRequests
                                   ⇂ example_middleware
GET|HEAD       /api/version        Closure
POST           /broadcasting/auth  laravel::channels::Channels
                                   ⇂ EncryptCookies
                                   ⇂ StartSession
                                   ⇂ PreventRequestForgery
                                   ⇂ HandleInertiaRequests
                                   ⇂ example_middleware
GET|POST|HEAD  /_workflow/resume   laravel::url::accept
ANY            /{fallback}         Closure
                                   ⇂ EncryptCookies
                                   ⇂ StartSession
                                   ⇂ HandleInertiaRequests
                                   ⇂ example_middleware
ANY            /api/{fallback}     Closure
```

Read this output as the ground truth for the middleware groups:

- `web` group = `EncryptCookies`, `StartSession`, `PreventRequestForgery`, plus what this app appends: `HandleInertiaRequests` and `example_middleware`.
- `api` group = nothing. `/api/version` and `/api/{fallback}` list no middleware at all. Global middleware (security headers, trusted hosts, CORS, method spoofing, string trimming) are not shown per route because they run before routing.
- The web fallback lacks `PreventRequestForgery` because of `.without_middleware::<PreventRequestForgery>()`.
- Handler names are module paths (`welcome::show`), not route names.

---

## 3. Routing

### 3.1 Route files and how they are registered

A route file is a function that receives a `Router`. `src/app.rs` registers them inside `with_routing`:

- `routing.web(f)`: routes run inside the `web` middleware group (sessions, encrypted cookies, CSRF).
- `routing.api(f)`: routes are stateless, run inside the `api` group, and get `/api` prepended. Change the prefix with `routing.api(..).api_prefix("/api/v1")`.
- `routing.routes(f)`: routes run in **neither** group, get no prefix, no session, and no CSRF check. You attach middleware yourself. The docs use this for webhooks:

```rust
// src/app.rs
.with_routing(|routing, _| {
    routing
        .web(routes::web::routes)
        .api(routes::api::routes)
        .routes(routes::webhooks::routes);
})
```

```rust
// src/routes/webhooks.rs
use laravel::prelude::*;

use crate::http::handlers::webhooks;
use crate::http::middleware::verify_stripe_signature;

pub fn routes(route: &mut Router) {
    route.middleware(verify_stripe_signature).group(|route| {
        route.post("/webhooks/stripe", webhooks::stripe);
    });
}
```

`web`, `api`, and `routes` may be called more than once to split routes across files. The closure's second argument is the application config, so routes can be environment-conditional (`if config.app.debug { routing.web(routes::debug::routes); }`).

### 3.2 Router methods

```rust
route.get(uri, handler);
route.post(uri, handler);
route.put(uri, handler);
route.patch(uri, handler);
route.delete(uri, handler);
route.options(uri, handler);

route.on(&[Method::GET, Method::POST], "/search", search::show); // several methods
route.any("/webhooks/stripe", webhooks::stripe);                   // every method

route.redirect("/here", "/there");                 // 302
route.permanent_redirect("/here", "/there");       // 301
route.permanent_redirect("/posts/{post}", "/articles/{post}");
route.permanent_redirect("/blog/{*slug}", "https://blog.example.com/{*slug}");

route.view("/about", "about");        // render a view, no handler
route.inertia("/pricing", "Pricing"); // render an Inertia page, no handler
```

`GET` routes also answer `HEAD`. A handler may be a closure (`async || "Hello World"`, or `async |user: User| user.name`) or a function from `src/http/handlers`. Redirect, view, and inertia routes have no handler and therefore cannot be linked with `route!`; link to them by URI.

### 3.3 Route parameters

```rust
route.get("/users/{user}", users::show);
route.get("/posts/{post}/comments/{comment}", comments::show);
route.get("/files/{*path}", files::show);              // wildcard, captures slashes
route.get("/archive/{year?}/{month?}", archive::show); // optional, must be trailing
```

Read them with `Params<T>`:

```rust
use laravel::prelude::*;

pub async fn show(Params(id): Params<u64>) -> String {
    format!("User {id}")
}

pub async fn show_comment(Params((post, comment)): Params<(u64, u64)>) -> String {
    format!("Comment {comment} on post {post}")
}

#[derive(Deserialize)]
pub struct ArchiveParams {
    year: Option<u16>,
    month: Option<u8>,
}

pub async fn archive(Params(params): Params<ArchiveParams>) -> String {
    match params.year {
        Some(year) => format!("Archive for {year}, month {:?}", params.month),
        None => "All archives".to_owned(),
    }
}
```

The parameter's type is also its constraint: a value that does not parse (`/users/taylor` for `u64`) is a `404` before the handler runs. An enum with `#[derive(Deserialize)]` and `#[serde(rename_all = "lowercase")]` restricts a segment to a fixed set of values (the PHP `whereIn` equivalent).

Matching precedence: a fixed segment beats a parameter, and a parameter beats a wildcard, regardless of registration order.

### 3.4 Route model binding

Take the model as a handler argument. Laravel resolves `{post}` for `Post` (snake case of the struct name), loads the record, and responds `404` if it is missing:

```rust
use crate::models::Post;

pub async fn show(post: Post) -> String {
    post.title
}
```

- Bind by another column with `/blog/{post:slug}`.
- Mix a model with other parameters: take the model as its own argument and the rest via a `Params<Struct>` that names only the non-model parameters.
- In middleware or anywhere outside the arguments: `let post: Post = request.model("post").await?;`.

### 3.5 Linking to routes (no named routes)

Routes are identified by their handler function. `route!` and `redirect!` (both in the prelude) take the handler and its parameters:

```rust
let url = route!(users::show, 1)?;          // http://localhost/users/1
let url = route!(posts::show, &post)?;      // model: uses its route key
let url = route!(comments::show, &post, &comment)?;
let response = redirect!(users::show, 1);
```

Renaming or removing a handler makes every `route!`/`redirect!` a compile error instead of a broken link. Templates pass the handler path as a string: `{{ route("posts::show", post) }}`. Full details in section 7.

### 3.6 Route groups

```rust
use laravel::auth::{Authenticate, RequireVerifiedEmail};

route.prefix("/admin").middleware(Authenticate).group(|route| {
    route.get("/", admin::dashboard);
    route.get("/billing", admin::billing).middleware(RequireVerifiedEmail);
    route.get("/status", admin::status).without_middleware::<Authenticate>();
});
```

- `prefix("/admin")` prepends to every route in the group; nested groups concatenate prefixes.
- `middleware(..)` before `group` applies to every route; a route's own middleware runs after the group's.
- `without_middleware::<T>()` on a route or (before `group`) on a whole group skips a middleware, including `web`/`api` group middleware such as `PreventRequestForgery`.
- `domain("admin.example.com")` or `domain("{account}.example.com")` restricts to a host; domain parameters arrive first in `Params`. Routes with a domain take precedence; among them, first registered wins. In production, other domains must be in trusted hosts.
- `with_head(Head::new().title("Welcome"))` sets head metadata on a route or group.

### 3.7 Resource routes

`resource!` registers the seven CRUD routes from a handler module's public functions:

```rust
use laravel::routing::resource;

use crate::http::handlers::photos;

pub fn routes(route: &mut Router) {
    resource!(photos);
}
```

| Method | URI | Handler |
| --- | --- | --- |
| `GET` | `/photos` | `photos::index` |
| `GET` | `/photos/create` | `photos::create` |
| `POST` | `/photos` | `photos::store` |
| `GET` | `/photos/{photo}` | `photos::show` |
| `GET` | `/photos/{photo}/edit` | `photos::edit` |
| `PUT`, `PATCH` | `/photos/{photo}` | `photos::update` |
| `DELETE` | `/photos/{photo}` | `photos::destroy` |

Only functions that exist get routes (an API module without `create`/`edit` gets five). The resource name is the module name with underscores as dashes (`blog_posts` -> `/blog-posts/{blog_post}`), and the parameter is the singular.

Variants:

```rust
use laravel::routing::{Action, resource};

resource!(invoices::{index, show});                     // only some actions
resource!(photos).except([Action::Create, Action::Edit]);

resource!(photos::comments);            // nested: /photos/{photo}/comments/{comment}
resource!(photos::comments).shallow();  // /comments/{comment} for single-comment routes

resource!(profile).single();            // /profile, /profile/edit, PUT /profile (no index)

route.middleware(Authenticate).group(|route| {
    resource!(photos)
        .middleware_for([Action::Store, Action::Update, Action::Destroy], RequireVerifiedEmail)
        .without_middleware_for::<Authenticate>([Action::Index, Action::Show]);
});
```

A nested resource's handlers live in a submodule of the parent (`src/http/handlers/photos/comments.rs`, declared with `pub mod comments;` in `photos.rs`). If a folder is just a namespace (e.g. `admin/`), do not nest; `use crate::http::handlers::admin::users;` then `route.prefix("/admin").group(|route| { resource!(users); })`.

### 3.8 Fallback routes

`route.fallback(handler)` handles requests that match no route under the file's prefix. This project's fallbacks are `async || laravel::abort(404)`, which renders the Inertia error page (via `HandleInertiaRequests::error_page` returning `Some("Error")`) on web and JSON on api. The web fallback runs the `web` group (hence the session middleware in `route:list`), minus CSRF because the starter excludes it. Static files in `public/` are served before the fallback.

### 3.9 Form method spoofing

HTML forms can only `GET`/`POST`. The global `SpoofMethods` middleware reads a hidden `_method` field:

```html
<form action="/posts/1" method="POST">
    <input type="hidden" name="_method" value="DELETE">
    {{ csrf_field() }}
</form>
```

Inertia and JS clients send real `PUT`/`PATCH`/`DELETE`, so this app's React pages do not need `_method`.

### 3.10 Accessing the current route

```rust
if let Some(account) = request.route("account") { /* &str */ }
let user_id: u64 = request.route_as("user")?;   // 404 if it doesn't parse

if let Some(route) = request.current_route() {
    route.uri();     // "/users/{user}"
    route.handler(); // "app::http::handlers::users::show"
}

if request.route_is(users::show) { /* ... */ }
```

Global middleware run before routing, so `current_route()` is `None` there.

### 3.11 CORS

CORS is a global middleware (`HandleCors`) configured by `src/config/cors.rs`. This project's file allows any origin, method, and header on `api/*`, with `credentials: false`:

```rust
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

Restrict origins with `Allowed::only(["https://app.example.com"])`, add regex origins via `origin_patterns`, and set `credentials: true` to allow cookies.

### 3.12 The health route

`routing.health("/up")` answers `200` once the app has booted and `503` if boot failed. It runs before any middleware (so probes by IP work) and does not check the database; add a `booted(async |_| { db::query!("SELECT 1").statement().await?; Ok(()) })` callback in `src/app.rs` if the app should refuse to start without one.

---

## 4. Handlers

### 4.1 Shape

A handler is a `pub async fn` in a module under `src/http/handlers/`, declared in `src/http/handlers/mod.rs` (`pub mod welcome;`). Its arguments are extractors; its return value is anything that implements `IntoResponse`, or a `laravel::Result<T>` of one so it can use `?`. The docs' canonical example:

```rust
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::models::Post;

#[laravel::input(fills = Post)]
#[validate(authenticated)]
pub struct NewPost {
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(required)]
    pub body: String,
}

pub async fn index() -> laravel::Result<Page> {
    let posts = Post::all().await?;

    Ok(inertia::render("Posts/Index", props! { posts }))
}

pub async fn show(post: Post) -> Page {
    inertia::render("Posts/Show", props! { post })
}

pub async fn store(Valid(input): Valid<NewPost>) -> laravel::Result<Redirect> {
    let post = create!(Post { ..input }).await?;

    Ok(redirect!(show, &post))
}
```

This project's only handler, `src/http/handlers/welcome.rs`, is the minimal form:

```rust
use laravel::inertia::{self, Page, props};

pub async fn show() -> Page {
    inertia::render("Welcome", props! { laravelVersion => laravel::VERSION })
}
```

### 4.2 Handler argument extractors

| Argument | What it is |
| --- | --- |
| A model (`post: Post`) | Route model binding from the parameter of the same snake-case name. `404` if missing. |
| `Authenticated<User>` | The logged-in user; derefs to `User`. Redirects guests to login (or `401` for JSON). |
| `Auth<User>` | Authentication state (`auth.user().await?` is `Option`); for pages guests may also see, login/logout. |
| `Valid<T>` | Body input validated into a `#[laravel::input]` struct `T`. **Last argument.** |
| `ValidRequest<T>` | `Valid<T>` plus access to the `Request` (`input.request()`, `input.into_parts()`). **Last argument.** |
| `Query<T>` | Query string parsed into a `#[laravel::query]` struct. Any position. |
| `Request` | The raw request (headers, cookies, `parse`, `json`, `content`, `session()`, `user()`). **Last argument.** |
| `Session` | The session; only on `web` routes (server error on `api` routes). |
| `Params<T>` | Route parameters: scalar, tuple, or `Deserialize` struct. |
| `Inject<T>` | A container service. |
| `Section<T>` | One of your own configuration sections. |
| `Inertia` | Inertia state for page options beyond `inertia::render`. |

Ordering rule: `Valid<T>`, `ValidRequest<T>`, and `Request` read the body, which can be read once, so a handler takes at most one of them and it must be last. A wrong order fails to compile with "this function can't handle requests"; add `#[debug_handler]` (from `laravel::routing`) to the function to get a precise error.

```rust
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<EditProfile>,
) -> laravel::Result<Redirect> {
    update!(user { ..input }).await?;

    Ok(Redirect::back())
}
```

Any Axum extractor also works, but the docs say to prefer Laravel's `Query<T>` and `Valid<T>`: Axum's `Query`/`Form`/`Json` respond with plain text on bad input and bypass this app's error handling (no redirect back with errors, no JSON error body).

### 4.3 Attaching middleware to a handler's route

```rust
use laravel::auth::Authenticate;

route.post("/posts", posts::store).middleware(Authenticate);
```

---

## 5. Middleware

### 5.1 Defining middleware

A middleware is an async function marked `#[middleware]` (from `laravel::http::middleware`) that takes `Request` and `Next` and returns `Response` or `laravel::Result<Response>`. This project's placeholder in `src/http/middleware/mod.rs`:

```rust
use laravel::http::{Next, middleware};
use laravel::prelude::*;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
```

A rejecting middleware from the docs:

```rust
use laravel::http::{Next, Request, Response, middleware};

#[middleware]
pub async fn ensure_token_is_valid(request: Request, next: Next) -> laravel::Result<Response> {
    if request.header("x-api-token") != Some("my-secret-token") {
        laravel::abort!(403);
    }

    Ok(next.run(request).await)
}
```

- Code before `next.run` runs before the handler; code after runs on the response (e.g. `response.with_header("server-timing", ..)`).
- Extra extractor arguments (`Auth<User>`, `Inject<T>`, `Params<T>`, `Session`) go **before** `request`.
- Middleware parameters (values chosen at the route) go **after** `next`, and their types must be `Clone`: `ensure_role(auth, request, next, role: Role)` is attached as `.middleware(ensure_role(Role::Admin))`.
- The body is not read until something asks; call `request.load_input().await?` before `request.parse()` in a middleware. Use `request.transform_input(|input| ..)` to rewrite fields lazily (how `TrimStrings` works).

### 5.2 `HandleInertiaRequests` (trait-based middleware)

`src/http/middleware/handle_inertia_requests.rs` is not a `#[middleware]` fn but a struct implementing `inertia::Middleware`, wrapped with `inertia::middleware(HandleInertiaRequests)` in `src/app.rs`:

```rust
pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
```

`share` is the PHP `HandleInertiaRequests::share()`. It reads the `status` flash key via `request.session().ok()` so it degrades to `None` on routes without a session. `error_page` makes `laravel::abort(404)` and other errors render the `Error` Inertia page. `inertia::render` only works on routes that run this middleware, i.e. `web` routes.

### 5.3 Registering middleware in `src/app.rs`

```rust
.with_middleware(|middleware, config| {
    middleware.append(add_server_timing);          // global, end
    middleware.prepend(something_first);           // global, start

    middleware.web(|web| { web.append(add_server_timing); });
    middleware.api(|api| { api.prepend(ensure_token_is_valid); });

    middleware.replace(PreventRequestForgery::new().except(["webhooks/*"]));
    middleware.replace(TrimStrings::except(["secret"]));
    middleware.remove::<ConvertEmptyStringsToNull>();

    middleware.trust_proxies(["10.0.0.0/8"]);      // or ["*"]
    middleware.trust_hosts(["example.com", "*.example.com"]);
})
```

`replace` and `remove` search the global stack and both groups. `with_middleware` runs after packages add theirs, so it can alter package middleware too.

### 5.4 Assigning to routes, groups, and bundles

```rust
route.get("/profile", profile::show).middleware(Authenticate);
route.get("/billing", billing::show).middleware((Authenticate, RequireVerifiedEmail)); // tuple, in order

pub fn verified() -> MiddlewareGroup {
    MiddlewareGroup::new().with(Authenticate).with(RequireVerifiedEmail)
}
route.prefix("/billing").middleware(verified()).group(|route| { /* ... */ });
```

Exclude with `without_middleware::<Type>()`, or `without_middleware::<fn_name>()` for a `#[middleware]` function. Global middleware cannot be excluded per route; replace or remove them instead.

### 5.5 Ordering

1. Global middleware (run before routing; also for unmatched requests; cannot see session or user).
2. The `web` or `api` group.
3. Middleware on enclosing route groups, outer first.
4. Middleware on the route itself.

Responses pass back in reverse. `example_middleware` in this app sits at the end of `web`, so it runs after the session has started and after Inertia shared props are prepared.

### 5.6 Default middleware

| Middleware | Where | What it does |
| --- | --- | --- |
| Trusted proxies | Before all others | Strips `X-Forwarded-*` unless from a trusted proxy. |
| `SecurityHeaders` | Global | `X-Frame-Options: SAMEORIGIN`, `X-Content-Type-Options: nosniff`. |
| `TrustHosts` | Global | Rejects hosts other than `APP_URL` and its subdomains in production (`400`). |
| `HandleCors` | Global | Answers CORS per `src/config/cors.rs`. |
| `SpoofMethods` | Global | `_method` form field. |
| `TrimStrings` | Global | Trims string input except passwords. |
| `ConvertEmptyStringsToNull` | Global | Empty strings become `null`. |
| `EncryptCookies` | `web` | Encrypts outgoing / decrypts incoming cookies. |
| `StartSession` | `web` | Loads and saves the session. |
| `PreventRequestForgery` | `web` | CSRF check; `419` on failure. |

This app adds `HandleInertiaRequests` and `example_middleware` to `web`. The `api` group starts empty.

### 5.7 Limits, timeouts, caching, Tower layers

```rust
use laravel::http::middleware::{CacheHeaders, LimitBody, LimitUploads, Timeout};

route.post("/videos", videos::store).middleware(LimitUploads::megabytes(500));
route.post("/imports", imports::store).middleware(LimitBody::megabytes(10));
route.get("/reports/export", reports::export).middleware(Timeout::after(2.minutes()));
route.get("/pricing", pages::pricing).middleware(CacheHeaders::new().public().max_age(5.minutes()).etag());
```

Defaults: 2 MB in-memory body, 16 MB multipart, 1,000 fields (`SERVER_MAX_INPUT_VARS`), 20 files (`SERVER_MAX_FILE_UPLOADS`), 30 s timeout (`503`). `::none()` lifts a limit. Do not use `CacheHeaders::public()` on `web` routes; they set cookies.

```rust
use laravel::http::layer;
use tower_http::compression::CompressionLayer;

middleware.append(layer(CompressionLayer::new()));
middleware.remove::<CompressionLayer>();
```

---

## 6. Requests

### 6.1 Path, host, method, headers, negotiation

```rust
request.path();       // "/users/1"
request.url();        // "https://example.com/users/1"
request.full_url();   // with query string
request.origin(); request.host(); request.is_secure(); request.ip();
request.method() == Method::POST;
request.resembles("admin/*");
request.full_url_with_query([("sort", "name")]);
request.full_url_without_query(["page"]);

request.header("user-agent");  // Option<&str>
request.bearer_token();        // Option<&str>
request.headers();             // HeaderMap; .get_all("accept")

request.accepts(&["text/csv"]);
request.prefers(&["text/html", "text/markdown"]); // Option<&str>
request.wants_json();
request.prefetch();            // Sec-Purpose / Purpose: prefetch
request.cookie("theme");       // Option<String>, decrypted on web routes
```

Behind a load balancer, `ip`, `host`, and `is_secure` describe the proxy until you `trust_proxies`.

### 6.2 Input

Body and query string are strictly separate.

```rust
#[laravel::input]
pub struct NewUser {
    name: String,
    email: String,
    #[serde(default)]
    subscribe: bool,
}

pub async fn store(request: Request) -> laravel::Result<Redirect> {
    let user: NewUser = request.parse()?;   // body only; InvalidInput -> redirect back / 422
    // ...
    Ok(redirect!(users::index))
}
```

```rust
#[laravel::query]
pub struct ProductFilters {
    #[default]
    q: String,
    #[default = 1]
    #[validate(min_value(1))]
    page: u32,
    status: Option<Status>,
    max_price: Option<f64>,
}

pub async fn index(Query(filters): Query<ProductFilters>) -> String { /* ... */ }
```

`#[laravel::query]` fields with a fallback (`Option`, `#[default]`, `#[default = v]`) are lenient (bad values fall back); fields without one are required and a bad value is `400`. `request.query::<T>().await?` works when you already hold a `Request`.

Other body readers: `request.json::<Vec<Item>>()?` for top-level arrays/scalars (`400` if not JSON, `422` if shape is wrong), `request.content()` for raw bytes (`None` for multipart), `request.old::<T>("name")` for flashed old input, `Redirect::back().with_input(&request)` to flash it yourself. Uploaded files arrive as `UploadedFile` / `Option<UploadedFile>` / `Vec<UploadedFile>` fields on a validated struct, with `client_name`, `size`, `content_type`, `extension`, `bytes().await?`, `path()`, `store("avatars").disk("public").await?`, `store_as(..)`.

### 6.3 Validated input

```rust
#[laravel::input]
#[validate(anyone)]
pub struct NewUser {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(required, email)]
    email: String,
}

pub async fn store(Valid(user): Valid<NewUser>) -> Redirect {
    redirect!(users::index)
}
```

The handler only runs when input passes. Browsers are redirected back with errors and old input; API/JSON clients get `422` JSON. Rules, `fills = Model`, `Sometimes<T>`, custom messages and rules are covered in the validation doc (`validation.md`) and `.agents/skills/validation-and-input/SKILL.md`.

---

## 7. Responses and URL generation

### 7.1 Return types

Any `IntoResponse` works directly; wrap in `laravel::Result<T>` to use `?`.

| Return | Produces |
| --- | --- |
| `&str` / `String` | `text/plain` |
| `Json(value)` | `application/json`; any `Serialize`, including models and `serde_json::json!` values |
| `View` via `view("name", data! { .. })` | Server-rendered HTML |
| `Html::raw(..)` | Trusted raw HTML |
| `Page` via `inertia::render("Component", props! { .. })` | Inertia page (web routes only) |
| `Created(value)` / `NoContent` | `201` JSON / empty `204` |
| `(StatusCode::ACCEPTED, body)` | Status plus body |
| `Redirect` | Redirect (see 7.2) |
| `File::new(path)` / `File::download(path).name("x.pdf")` | File on disk (conditional/range requests, `404` if missing) |
| `Download::new("users.csv", csv)` / `Download::try_stream(..)` | Generated download |
| `Streamed::channel(async \|sender\| { .. })` | Chunked `text/plain` (or `.content_type(..)`) |
| `JsonStream::try_new(User::query().cursor())` | Streamed JSON array (`.key("users")`) |
| `EventStream::channel(..)` | Server-sent events |
| `Response` | Mixed branches: call `.into_response()` on each |

Modifiers on any response: `.with_status(StatusCode::..)` or `.with_status(503)`, `.with_header("k", "v")`, `.with_headers([..])`, `.with_cookie(..)`, `.without_cookie("name")`. Custom response types implement `IntoResponse` and gain the same modifiers.

```rust
pub async fn show(request: Request) -> laravel::Result<Response> {
    let posts = Post::all().await?;

    if request.wants_json() {
        return Ok(Json(posts).into_response());
    }

    Ok(view("posts.index", data! { posts }).into_response())
}
```

### 7.2 Redirects

```rust
Redirect::to("/home/dashboard");
Redirect::back();
redirect!(posts::show, &post);                        // by handler
redirect!(posts::show, &post).with_query([("tab", "comments")]).with_fragment("reply");
Redirect::route(handler, params);                      // function form
Redirect::back().with("status", "Profile updated!");  // flash to session (web only)
Redirect::intended(dashboard::show, ());               // after login
Redirect::to("/login").status(303);
Redirect::to("/new-home").permanent();                 // 301
```

With Inertia, `302` becomes `303` automatically after `PUT`/`PATCH`/`DELETE`. For a toast on the next Inertia page, call `inertia::flash("toast", "Saved!")?` before returning the redirect; `Redirect::with` only reaches an Inertia page if shared as a prop, which is exactly what this app's `HandleInertiaRequests::share` does for the `status` key.

### 7.3 URL generation

```rust
let url = route!(users::show, 1)?;                      // positional
let url = route!(users::show, user = 1, tab = "posts")?; // named; extras become query string
let url = route!(users::index, "utm-source" = "newsletter")?;
let url = route!(archive::show, 2026, None::<u8>)?;      // omit optional
let url = route!(users::show, "acme", 42)?;              // domain params first
let url = url::route(handler, params)?;                  // function form
let url = url::to("/about");                             // path -> absolute URL
```

Models pass as `&post` and contribute their route key or the `{post:slug}` column. Custom types implement `laravel::url::RouteParam`. During a request, URLs use the request's scheme and host; outside one (jobs, commands) they use `APP_URL`.

Signed URLs: `url::signed_route(newsletter::unsubscribe, 1)?`, `url::temporary_signed_route(invoices::download, 30.minutes(), 42)?`. Protect the route with `.middleware(ValidateSignature)` (or `ValidateSignature::ignore(["utm_source"])`), or check `request.has_valid_signature()` manually. The signature covers the URL only, never the body.

---

## 8. Sessions, flash data, cookies, CSRF

### 8.1 Sessions

`StartSession` is in the `web` group, so every `src/routes/web.rs` route has a session; `src/routes/api.rs` routes do not. Take `Session` as an argument (web routes only) or call `request.session()?` when the route may lack one.

```rust
pub async fn show(session: Session) -> String {
    let theme: Option<String> = session.get("theme");
    format!("You're using the {} theme", theme.as_deref().unwrap_or("light"))
}
```

| Call | Effect |
| --- | --- |
| `session.get::<T>("key")` / `"settings.theme"` | Read, typed, dot notation; `None` if missing or wrong type |
| `session.has("k")` / `session.exists("k")` | Present and non-null / present at all |
| `session.pull::<T>("k")` / `session.all()` | Read and remove / entire JSON map |
| `session.put("k", value)` | Store any `Serialize`; dot notation creates nesting |
| `session.flash("status", "Post published!")` | Available this request and the next |
| `session.reflash()` / `session.keep(["status"])` / `session.now("k", v)` | Extend / keep some / this request only |
| `session.forget("k")` / `session.flush()` | Remove one / all (CSRF token preserved) |
| `session.regenerate()?` / `session.invalidate()?` | New ID keeping data / new ID and cleared data; both rotate the CSRF token |
| `request.session()?.previous_url()` | Last visited URL |

Drivers via `SESSION_DRIVER`: `database` (new apps), `redis`, `file`, `cookie` (default if unset; 4 KB limit), `memory` (tests; this project's `src/testing.rs` sets it). `SESSION_LIFETIME` defaults to 120 minutes. The session is saved after the handler returns and before the body is sent, so set session data before returning a streamed response.

### 8.2 Cookies

```rust
use laravel::cookie::{Cookie, SameSite};

Response::new("Saved").with_cookie(("theme", "dark"));                        // session-scoped
Redirect::to("/settings").with_cookie(Cookie::new("theme", "dark").max_age(30.days()));
Response::new("Saved").with_cookie(Cookie::new("cookie_consent", "accepted").forever());
Response::new("Saved").with_cookie(Cookie::new("embed", "1").same_site(SameSite::None).secure(true));
Response::new("Dismissed").without_cookie("tour");
Response::new("Dismissed").without_cookie(Cookie::new("tour", "").path("/admin"));
```

Attributes: `max_age(span)`, `expires(time)`, `forever()` (400 days), `path`, `domain`, `secure(bool)`, `http_only(bool)`, `same_site(..)`. New cookies inherit `Path`/`Domain`/`Secure`/`SameSite` from the session config and are `HttpOnly`. On `web` routes `EncryptCookies` encrypts everything; exclude one with `middleware.replace(EncryptCookies::except(["theme"]))` in `src/app.rs` (and `http_only(false)` if JS must read it). `api` routes send cookies unencrypted.

### 8.3 CSRF

`PreventRequestForgery` (web group) checks every non-`GET`/`HEAD`/`OPTIONS` request: first the `Sec-Fetch-Site` header (same-origin passes), otherwise the session token must match or the response is `419`.

- Views: `{{ csrf_field() }}` renders the hidden `_token`; `{{ csrf_token() }}` for a `<meta>` tag read by `fetch` via `X-CSRF-TOKEN`.
- Inertia/Axios: nothing to do. The middleware sets an `XSRF-TOKEN` cookie on every web response and the client echoes it as `X-XSRF-TOKEN`.
- Exclusions: per route `.without_middleware::<PreventRequestForgery>()` (this project's web fallback), or globally `middleware.replace(PreventRequestForgery::new().except(["stripe/*", "webhooks/*"]))`. `PreventRequestForgery::new().allow_same_site()` accepts sibling subdomains.
- Webhooks belong in `src/routes/api.rs` (no CSRF, no session) or a `routing.routes(..)` file with a signature-verifying middleware.
- `419` with Inertia: see `inertia.md#expired-pages` for an `errors.respond` hook that redirects back with a message.

---

## 9. Rate limiting

There are no named limiters. `Throttle` is an ordinary middleware from `laravel::http::middleware`, backed by the default cache store (use database or Redis in production; this project enables the `redis` feature in `Cargo.toml`).

```rust
use laravel::http::middleware::Throttle;
use laravel::rate_limit::Limit;

route.post("/messages", messages::store).middleware(Throttle::per_minute(60));
route.post("/uploads", uploads::store).middleware(Throttle::per_minute(60).bucket("uploads"));
route.post("/signups", signups::store).middleware(Throttle::per_minute(1_000).bucket("signups").global());
route.prefix("/exports")
    .middleware(Throttle::per_minute(10).and(Limit::per_day(100)))
    .group(|route| { /* ... */ });
route.get("/status", status::show).without_middleware::<Throttle>();
```

- Constructors: `per_second`, `per_minute`, `per_hour`, `per_day`, `per(100, 5.minutes())`, `Throttle::new(limit)`.
- Token bucket, not fixed windows. Counter keyed by user ID when authenticated, else by IP. Routes with the same limit share a counter unless given a `bucket`. `by(key)` overrides who is counted; `global()` shares one counter for everyone.
- For request guards (`Authenticate::via::<ApiTokens>()`), attach `Throttle` **after** the auth middleware so it sees the user.
- Whole API: `middleware.api(|api| { api.append(Throttle::per_minute(60)); })` in `src/app.rs`.
- Responses carry `X-RateLimit-Limit` / `X-RateLimit-Remaining`; over the limit is `429` with `Retry-After`, from a `TooManyAttempts` error (JSON for API, page for browsers; customize with `errors.render`).

Dynamic per-request limits (the PHP `RateLimiter::for` closure) are a `#[middleware]` fn that builds a `Throttle` and calls `.handle(request, next).await`:

```rust
#[middleware]
pub async fn throttle_api(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    match auth.user().await? {
        Some(user) => {
            let team = Team::find_or_fail(user.team_id).await?;

            Throttle::per_minute(team.api_requests_per_minute)
                .by(format!("team:{}", team.id))
                .handle(request, next)
                .await
        }
        None => Throttle::per_minute(10).handle(request, next).await,
    }
}
```

Inside your own code: `rate_limit::attempt(&key, Limit::per_minute(5)).await??` (double `?`: cache error, then `TooManyAttempts`), or `check` / `hit` / `clear` to count only failures (login example in `rate-limiting.md`). In queued jobs, `??` releases the job until capacity returns.

---

## 10. The resource-oriented handler convention in this project

From `AGENTS.md` and `.agents/skills/writing-laravel-rust-apps/SKILL.md`:

- One module per resource in `src/http/handlers/`, limited to the seven actions `index`, `create`, `store`, `show`, `edit`, `update`, `destroy`. This is what `resource!` expects, and what `route:list` prints as `posts::index`, `posts::show`, etc.
- Anything that is not one of those verbs becomes a sub-resource module, not a custom function:
  - publish a post -> `published_posts.rs` (`store`, `destroy`)
  - archive a project -> `project_archives.rs` (`store`, `destroy`)
  - resend an invitation -> `invitation_resends.rs` (`store`)
  - export an invoice -> `invoice_exports.rs` (`store`, `show`)
- Handler bodies stay thin: typed arguments in, authorization (policy or `#[validate(..)]`), one action (`create!`/`update!`/delete, a function under `src/actions/`, or a dispatched job/event), one response (`inertia::render`, `redirect!`, `Json`).
- Routes and route-level rate limiters live in `src/routes/`; global ones in `src/app.rs`. Reusable middleware go in `src/http/middleware/`.
- Handlers and route files import `laravel::prelude::*` (`Request`, `Response`, `Redirect`, `Json`, `Query`, `StatusCode`, `Router`, `Params`, `Session`, `Inject`, `Application`, `Valid`, `Authenticated`, `route!`, `redirect!`, `view`, `data!`, `Enum`, `Newtype`, plus trait methods like `or_abort`, `with_cookie`, `5.minutes()`). `laravel::Result`/`laravel::Error` are deliberately not in the prelude; write them qualified.
- Feature tests use `app.get("/")`, `app.post("/x").json(..)`, `.assert_ok()`, `.assert_redirect_to(..)`, `.assert_json(..)`, `.with_session(..)`, `.cookie(..)`, `.acting_as(&user)`, `.with_ip(..)`, `app.travel(..)`; see `tests/welcome.rs` and `tests/api.rs`.

Adding a resource end to end:

```rust
// src/http/handlers/mod.rs
pub mod posts;
pub mod welcome;

// src/routes/web.rs
use laravel::auth::Authenticate;
use laravel::routing::resource;

use crate::http::handlers::posts;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.middleware(Authenticate).group(|route| {
        resource!(posts);
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
```

---

## 11. Footguns & gotchas for a PHP developer

1. **`Valid<T>`, `ValidRequest<T>`, and `Request` must be the last handler argument**, and only one of them may appear. Otherwise the route does not compile ("this function can't handle requests"); use `#[debug_handler]` to see which argument is wrong.
2. **Do not use Axum's `Form`, `Json`, or `Query` extractors.** They bypass Laravel's error handling and return plain text. Use `Valid<T>`, `Query<T>`, `request.parse()`, `request.query()`.
3. **No named routes.** `route!`/`redirect!` take the handler function. In templates the string is the handler path (`"posts::show"`), not a dotted route name. View/Inertia/redirect routes have no handler and cannot be linked with `route!`.
4. **No middleware aliases.** `'auth'` is `Authenticate`; `'verified'` is `RequireVerifiedEmail`; `'throttle:60,1'` is `Throttle::per_minute(60)`; `'signed'` is `ValidateSignature`.
5. **The `api` group has no session, no cookies encryption, no CSRF, and no Inertia.** `Session` as an argument, `Redirect::with`, `auth.login/attempt/logout`, and `inertia::render` all fail on api routes. Use `request.session()` (returns a `Result`) where a route may lack one, as `HandleInertiaRequests::share` does.
6. **Every `src/routes/api.rs` URI is prefixed with `/api`.** Write `route.get("/version", ..)` and test `/api/version`. Its fallback only covers `/api/..`.
7. **Body and query string are separate.** `Valid<T>`/`parse` never see `?page=2`; `Query<T>`/`query()` never see the body. Signed URL values must be read from route params or the query string, not the body.
8. **Global middleware cannot be excluded per route** (`without_middleware` only works on group/route middleware). Move `SecurityHeaders` into the `web` group if one page must be embeddable.
9. **Middleware argument order matters**: extractors before `request`, `next` after `request`, route-supplied parameters after `next`, parameters must be `Clone`.
10. **The body is lazy in middleware.** Call `request.load_input().await?` before `request.parse()`.
11. **Flash to Inertia pages is different.** `Redirect::with("status", ..)` lands in the session; the page sees it only because `HandleInertiaRequests::share` exposes `status`. For toasts, prefer `inertia::flash`.
12. **Session is saved before the response body streams.** Set session data before returning `Streamed`/`EventStream`.
13. **`CacheHeaders::public()` on web routes** leaks `Set-Cookie` into shared caches; use it on API routes only.
14. **Default limits are enforced before your handler**: 2 MB body, 16 MB multipart, 30 s timeout. Raise them per route with `LimitBody`, `LimitUploads`, `Timeout`.
15. **Behind a proxy, `request.ip()`/`is_secure()` are wrong until `trust_proxies`** is set; signed `https` URLs then fail their check and throttles key on the proxy IP.
16. **`route!` returns a `Result`** (the handler may not be routed, or a parameter missing); use `?` in handlers.
17. **`laravel::abort(404)` vs `laravel::abort!(403)`**: the function form is what the starter's fallback closures return; the macro form is used inside middleware/handler bodies; `laravel::abort_unless(cond, 403)?` for conditions.
18. **Model binding parameter name is the struct name in snake case** (`{blog_post}` for `BlogPost`), and `resource!` derives URIs from the module name (`blog_posts` -> `/blog-posts`). Keep them consistent.
19. **`route.get` also answers `HEAD`**; `route:list` prints `GET|HEAD`.
20. **Trait methods come from the prelude.** If `or_abort`, `with_cookie`, or `5.minutes()` "does not exist", the file is missing `use laravel::prelude::*;`.

---

## 12. Doc references

All paths are under `/home/felipe/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-0.2.0/docs/`.

- `routing.md`: `#basic-routing`, `#the-default-route-files`, `#available-router-methods`, `#redirect-routes`, `#view-and-inertia-routes`, `#listing-your-routes`, `#route-parameters`, `#optional-parameters`, `#restricting-parameter-values`, `#records-in-route-parameters`, `#routes-are-identified-by-their-handlers`, `#route-groups`, `#prefixes`, `#middleware`, `#domain-routing`, `#head-metadata`, `#resource-routes`, `#partial-resources`, `#nested-resources`, `#single-resources`, `#resource-middleware`, `#fallback-routes`, `#form-method-spoofing`, `#accessing-the-current-route`, `#cors`, `#the-health-route`.
- `handlers.md`: `#writing-handlers`, `#basic-handlers`, `#handlers-and-routes`, `#handler-arguments`, `#when-a-function-cant-handle-requests`.
- `middleware.md`: `#defining-middleware`, `#middleware-arguments`, `#middleware-and-responses`, `#global-middleware`, `#assigning-middleware-to-routes`, `#middleware-groups`, `#excluding-middleware`, `#ordering`, `#middleware-parameters`, `#laravels-default-middleware`, `#customizing-the-defaults`, `#trusting-proxies`, `#trusting-hosts`, `#security-headers`, `#body-size`, `#timeouts`, `#rate-limiting`, `#cache-headers`, `#tower-layers`.
- `requests.md`: `#accessing-the-request`, `#request-path-host-and-method`, `#request-headers`, `#content-negotiation`, `#cookies`, `#retrieving-input`, `#query-string-input`, `#the-raw-body-and-json`, `#old-input`, `#retrieving-uploaded-files`, `#keeping-uploaded-files`, `#typed-validated-input`, `#input-in-middleware`, `#transforming-input`.
- `responses.md`: `#strings-and-json`, `#html`, `#inertia`, `#created-and-no-content`, `#status-codes-and-headers`, `#cookies`, `#redirects`, `#redirecting-to-routes`, `#redirecting-with-flashed-session-data`, `#redirecting-to-the-intended-page`, `#redirect-status-codes`, `#file-downloads`, `#file-responses`, `#downloads-of-generated-content`, `#streamed-responses`, `#streamed-json-responses`, `#event-streams`, `#responses-of-your-own`, `#testing`.
- `urls.md`: `#configuration`, `#urls-for-routes`, `#route-parameters`, `#domain-parameters`, `#models-and-your-own-types`, `#urls-for-paths`, `#the-current-url`, `#signed-urls`, `#validating-signed-route-requests`.
- `csrf.md`: `#how-laravel-protects-your-application`, `#forms`, `#javascript-and-inertia`, `#excluding-uris-from-protection`, `#accepting-requests-from-subdomains`.
- `session.md`: `#configuration`, `#interacting-with-the-session`, `#retrieving-data`, `#storing-data`, `#flash-data`, `#deleting-data`, `#regenerating-the-session-id`, `#testing`.
- `cookies.md`: `#reading-cookies`, `#sending-cookies`, `#cookie-attributes`, `#deleting-cookies`, `#cookies-and-encryption`, `#excluding-cookies-from-encryption`.
- `rate-limiting.md`: `#cache-configuration`, `#throttling-routes`, `#how-requests-are-counted`, `#several-limits`, `#one-limit-for-every-client`, `#choosing-a-limit-for-each-request`, `#responses`, `#limiting-your-own-code`, `#counting-only-some-attempts`, `#testing`.
- `prelude.md`: `#what-the-prelude-includes`, `#importing-everything-else`, `#the-testing-prelude`.
- Supporting: `lifecycle.md#the-route`, `models.md#route-model-binding`, `validation.md#reading-the-request-with-the-input`, `inertia.md` (`HandleInertiaRequests`, `#flash-data`, `#expired-pages`), `authentication.md#retrieving-the-logged-in-user`, `#redirecting-guests`, `errors.md#error-pages`, `container.md` (`Inject<T>`).
- Project: `src/app.rs`, `src/routes/web.rs`, `src/routes/api.rs`, `src/http/middleware/mod.rs`, `src/http/middleware/handle_inertia_requests.rs`, `src/http/handlers/welcome.rs`, `src/config/cors.rs`, `src/testing.rs`, `AGENTS.md`, `.agents/skills/writing-laravel-rust-apps/SKILL.md`, `.agents/skills/validation-and-input/SKILL.md`.
