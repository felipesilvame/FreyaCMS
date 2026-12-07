# Laravel PHP → Laravel for Rust Cheatsheet

A one-stop translation table plus the Rust language concepts a Laravel PHP developer needs to read and write this codebase. Framework APIs below are taken from the bundled 0.2.0 docs; language notes are standard Rust.

---

## 1. Concept-by-concept translation

### Project & tooling
| Laravel PHP | Laravel for Rust |
| --- | --- |
| `composer.json` / `vendor/` | `Cargo.toml` / `~/.cargo/registry` + shared build cache |
| `php artisan x` | `laravel x` or `cargo run -- x`; prod: `./portfolio x` |
| `public/index.php` + `artisan` | `src/main.rs` |
| `bootstrap/app.php` | `src/app.rs` → `Application::configure()` builder |
| `config/*.php` | `src/config/*.rs`: `#[config::section] fn name(env: &Env) -> Section` or `#[derive(Section)] struct` |
| `config('app.name')` | `laravel::config().app.name` (typed field) |
| `config('services.stripe.key')` | `laravel::config().section::<Stripe>().key` or handler arg `Section<Stripe>` |
| `env('FOO', 'default')` (in config only) | `env.get("FOO").unwrap_or(...)`, `env.require("FOO")`, `#[env("FOO", default = ..)]` |
| `app()->environment('local')` | `laravel::config().app.env.is_local()` |
| Service provider `register()` | `with_services(\|app\| app.singleton(...))` or `#[singleton]` fn beside the service |
| Service provider `boot()` | `.booted(async \|app\| { ... Ok(()) })` |
| `app(Foo::class)` / `resolve()` | `laravel::resolve::<Foo>().await?` (returns `Arc<Foo>`) |
| Constructor injection | handler argument `Inject<Foo>` |
| Interface binding `bind(Contract::class, Impl::class)` | `#[singleton(as = dyn Contract)]` / `singleton_as`, needs `async-trait` |
| Facades | free functions and modules: `laravel::mail::to(..)`, `laravel::cache::...`, `laravel::storage::...` |
| `Str::`, `Arr::` | `laravel::str` helpers via prelude traits (`"Hello".snake()`); `Vec`/iterators for arrays |
| `now()`, Carbon | `laravel::now()` → `ZonedDateTime` in UTC (jiff, re-exported as `laravel::time`); `Timestamp` for DB columns; `5.minutes()`, `now.is_past()`, `laravel::time::today()` |
| `Log::info('x', [...])` | `tracing::info!(user.id = id, "x")` |
| `report($e)` | `laravel::report(err)` |
| `abort(404)` | `laravel::abort(404)` / `abort_if` / `abort_unless` / `opt.or_abort(404)?` |
| Custom exception | `#[derive(thiserror::Error)] enum MyError` + `impl` conversions into `laravel::Error` (see doc 03) |

### HTTP
| Laravel PHP | Laravel for Rust |
| --- | --- |
| `routes/web.php` | `src/routes/web.rs` → `pub fn routes(route: &mut Router)` |
| `Route::get('/posts/{post}', [PostController::class, 'show'])` | `route.get("/posts/{post}", posts::show)` |
| Controller class | handler module `src/http/handlers/posts.rs` with `pub async fn index/create/store/show/edit/update/destroy` |
| `->name('posts.show')`, `route('posts.show', $post)` | no string names: `route!(posts::show, &post)?` / `laravel::url::route(posts::show, id)` |
| `redirect()->route(...)`, `back()` | `redirect!(posts::show, &post)`, `Redirect::route(..)`, `Redirect::back()`, `.with(...)` for flash |
| `Route::middleware('auth')` | `.middleware::<Authenticate>()`-style builder (see doc 04) ; `without_middleware::<T>()` |
| Middleware class `handle($request, $next)` | `#[middleware] async fn name(request: Request, next: Next) -> Response { next.run(request).await }` |
| `web`/`api` groups in Kernel | `middleware.web(\|web\| web.append(...))` / `middleware.api(...)` in `app.rs` |
| `$request->input('x')`, `$request->all()` | `request.parse::<MyInput>()?` (body) ; `request.query::<MyQuery>()?` (query string) |
| FormRequest | `#[laravel::input] struct X` + `#[validate(...)]` + handler arg `Valid(x): Valid<X>` (last argument) |
| `$request->validated()` | the struct itself |
| `$fillable` + `Post::create($request->validated())` | `#[laravel::input(fills = Post)]` + `create!(Post { ..input })` |
| `$request->user()` | `Authenticated(user): Authenticated<User>` |
| `response()->json([...])` | `Json(json!({...}))` or `Json(serializable)` |
| `response()->download()` / streams | `laravel::http` response helpers (doc 04), event streams supported |
| `session()->get/put/flash` | `request.session()?.get::<T>("k")`, `.put`, `.flash`; `Session` extractor |
| `csrf_token()`, `@csrf` | handled by `PreventRequestForgery` middleware + Inertia; `without_middleware::<PreventRequestForgery>()` to opt out |
| `RateLimiter::for('api', ...)`, `throttle:60,1` | rate limiting API in doc 04 |
| `Inertia::render('Page', [...])` | `inertia::render("Page", props! { key => value, shorthand })` → `Page` |
| HandleInertiaRequests `share()` | `impl inertia::Middleware for HandleInertiaRequests { async fn share(&self, request) -> Result<Props> }` |
| Blade `app.blade.php` | `resources/views/app.html` (MiniJinja) |
| `view('x', [...])` | `view("x", data! { ... })` |

### Data
| Laravel PHP | Laravel for Rust |
| --- | --- |
| `class Post extends Model` | `#[model] pub struct Post { pub id: u64, ... }` (derives Clone/Debug/Serialize for you) |
| `$table`, `$primaryKey` | attributes on `#[model]` (doc 07) |
| `$hidden = ['password']` | `#[serde(skip)]` on the field |
| `$casts` | the field's Rust type: `Option<Timestamp>`, `bool`, `Decimal`, `#[derive(Enum)]`, `#[derive(Newtype)]` |
| default attribute values | `#[default]` on columns with DB defaults |
| `Post::find($id)` / `findOrFail` | `Post::find(id).await?` → `Option<Post>` / `Post::find_or_fail(id).await?` |
| `Post::where('votes', '>', 100)->orderByDesc('created_at')->get()` | `Post::query().where(Post::votes.gt(100)).order_by(Post::created_at.desc()).get().await?` (typed columns; exact chain in doc 07) |
| `Post::create([...])`, `$post->update([...])` | `create!(Post { title: "...", ... }).await?`, `update!(post { title: "..." }).await?` |
| `$post->delete()` | `post.delete().await?` |
| `hasMany`/`belongsTo` methods | struct fields: `#[has_many] pub comments: HasMany<Comment>`, `#[belongs_to] pub user: BelongsTo<User>` |
| `$post->comments` (lazy) | **no lazy loading**: `.with(Post::comments)` or `post.comments().get().await?` |
| `with('user')`, `withCount('comments')` | `.with(Post::user)`, `.with_count(Post::comments)` |
| `paginate(15)` | pagination API (doc 06), always with deterministic `order_by` |
| `DB::transaction(fn)` | transaction API in doc 06 (`AnyTransaction`) |
| Migration `up()`/`down()` | `pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()>`; **no down** |
| `Schema::create('posts', fn (Blueprint $t) ...)` | `tx.schema().create("posts", \|table\| { table.id(); table.string("title"); ... }).await` |
| `$table->foreignId('user_id')->constrained()->cascadeOnDelete()` | `table.foreign_id("user_id").constrained().cascade_on_delete();` |
| `HasFactory`, `database/factories/PostFactory.php` | `#[factory(Post)] pub struct PostFactory;` + `fn definition(fake: &mut Faker) -> impl IntoCreate<Post>` in the model file |
| `Post::factory()->count(3)->for($user)->create()` | `Post::factory().count(3).for_(Post::user, &user).create().await?` |
| `DatabaseSeeder` | `#[seeder(default)] pub async fn database() -> laravel::Result<()>` |
| `Redis::get()` | `laravel::redis` (feature `redis`) |

### Auth & security
| Laravel PHP | Laravel for Rust |
| --- | --- |
| `config/auth.php` guards | `with_auth(\|auth, _\| auth.session::<model::Users<User>>())` |
| `Authenticatable` contract | `#[derive(Authenticatable)]` on `User` |
| `Hash::make($pw)` / `Hash::check` | `PasswordHash` type; `BCRYPT_ROUNDS` env |
| `Auth::attempt([...])`, `Auth::login($user)`, `Auth::logout()` | see doc 08 |
| `auth` / `guest` middleware, `verified` | see doc 08 |
| Breeze/Fortify routes | `#[laravel::auth::page(login)]` etc. on your handlers |
| Policy class + `Gate::authorize('update', $post)` | `#[policy] impl PostPolicy { pub fn update(user: &User, post: &Post) -> bool }` + `user.authorize(PostPolicy::update, &post).await?` / `user.can(...)` |
| `Response::deny('msg')` | `Access::deny("msg")` |
| `Crypt::encryptString` | `laravel::crypt` |
| `Sanctum` tokens | request/token guard per doc 08 (`.token("...")` in tests) |

### Background & communication
| Laravel PHP | Laravel for Rust |
| --- | --- |
| `class SendEmail implements ShouldQueue` | `#[derive(Queueable)] pub struct SendEmail {..}` + `#[job] impl SendEmail { pub async fn handle(self) -> laravel::Result<()> }` |
| `SendEmail::dispatch($x)` | `SendEmail { .. }.dispatch().await?` |
| `php artisan queue:work` | same |
| `Event::dispatch(new OrderPlaced)` | `#[derive(Event)] struct OrderPlaced` → `OrderPlaced { .. }.dispatch().await?` |
| Listener class + EventServiceProvider | `#[listener] pub async fn send_receipt(event: Event<OrderPlaced>)` (auto-discovered) |
| `routes/console.php` schedule | `#[schedule::tasks] fn schedule(schedule: &mut Schedule) { schedule.command("inspire").hourly(); }` |
| `Schedule::job(new X)` / `->call(fn)` | `schedule.job(..)` / `schedule.call(..)` (doc 09) |
| Artisan `Command` class | `#[command("name")] async fn name(console: &mut Console, arg: ..., opt: ...)`; doc comment = description |
| `Concurrency::run([...])` | `laravel::task` (in-process, not durable) |
| (Laravel Workflow pkg / none) | **`#[workflow]` durable workflows** with `run.step`, `run.sleep`, resumable via `/_workflow/resume` |
| `Mailable` + markdown view | `src/mail/` mailables + MiniJinja templates (doc 13) |
| `Notification` + channels | `src/notifications.rs` (mail, database, slack, sms, broadcast) |
| `ShouldBroadcast`, `routes/channels.php`, Echo/Reverb | broadcast API, `src/routes/channels.rs`, `REVERB_*`, `reverb` feature |
| `Storage::disk('s3')` | `laravel::storage`, `s3` feature |
| `Http::get()` | `laravel::http::client` (`client::get(..).await?`) |
| `Cache::remember` | `laravel::cache` (doc 12) |
| Pennant | `laravel::feature`, `#[flag]` functions in `src/features.rs`, `laravel::feature::table!()` migration |

### Testing
| Laravel PHP | Laravel for Rust |
| --- | --- |
| `tests/Feature/PostTest.php` | `tests/posts.rs` (separate crate; only `pub` modules of `app` visible) |
| `RefreshDatabase` | `.refresh_database()` already in `src/testing.rs` |
| `public function test_x()` / `it('x')` | `#[laravel::test] async fn x(app: Application)` |
| `$this->get('/')->assertOk()` | `app.get("/").await.assert_ok()` |
| `$this->actingAs($user)->post('/x', [...])` | `app.post("/x").acting_as(&user).form([("k","v")]).await` |
| `->assertJson([...])` | `.assert_json(json!({...}))` |
| `assertDatabaseHas('posts', [...])` | `app.assert_database_has("posts", json!({...})).await` |
| `Queue::fake(); Queue::assertPushed(X::class)` | `let queue = queue::fake(); queue.assert_pushed::<X>()` (bind the guard!) |
| `Mail::fake()`, `Event::fake()`, `Notification::fake()`, `Http::fake()`, `Storage::fake()` | `mail::fake()`, `event::fake()`, `notification::fake()`, `client::fake()`, `storage::fake("public")?` |
| `$this->travel(5)->days()` | `app.travel(5.days())`, `app.freeze_time()` |
| `$this->mock(Foo::class)` | `app.swap(Foo::fake())` / `app.swap_as::<dyn Contract>(...)` |
| `php artisan test --filter x` | `cargo test x` |

---

## 2. Rust language survival kit for a PHP developer

You understand the framework concepts; these are the language features that will trip you up most in the first weeks.

### Ownership and borrowing (the big one)
- Every value has exactly one **owner**. Passing a value to a function **moves** it unless the type is `Copy` (integers, `bool`, `&T` references). After a move you can't use the original.
- `&T` is a shared borrow (read-only, many at a time). `&mut T` is an exclusive borrow (one at a time). The compiler enforces this at compile time; no runtime cost, no data races.
- In this framework: handler arguments like `post: Post` are owned; `user.authorize(PostPolicy::update, &post)` borrows `post` so you can keep using it. Job/event structs must hold **owned** data (`u64` ids, `String`), never references.
- `.clone()` makes a deep copy when you need two owners. It is fine for small things; for big shared things use `Arc<T>` (atomic reference count), which is what `Inject<T>` and `resolve` hand you.
- Strings: `String` (owned, growable) vs `&str` (borrowed slice). Convert with `.to_owned()` / `.to_string()` / `String::from`. Literal `"hello"` is a `&'static str`.

### `Option<T>` and `Result<T, E>` replace `null` and exceptions
- `Option<T>` is `Some(value)` or `None`. There is no `null`. `Post::find(id).await?` gives `Option<Post>`; `.or_abort(404)?` turns `None` into an HTTP 404.
- `Result<T, E>` is `Ok(value)` or `Err(error)`. The `?` operator returns the error early (like an uncaught exception bubbling up) and converts it via `From`. Handlers return `laravel::Result<T>` so `?` works with database, validation, and HTTP client errors.
- `match`, `if let Some(x) = ...`, `let Some(x) = ... else { return ... };`, `.unwrap_or(default)`, `.map(...)`, `.ok()` are the everyday tools. Avoid `.unwrap()` in app code: it panics on `None`/`Err`.

### Structs, enums, traits (instead of classes and interfaces)
- `struct` holds data; `impl Type { fn method(&self) }` adds methods. No inheritance.
- `enum` variants may carry data (`enum Status { Draft, Published { at: Timestamp } }`) and are matched exhaustively.
- `trait` is an interface, implemented with `impl Trait for Type`. Trait methods only exist where the trait is in scope: this is why `use laravel::prelude::*;` is needed for `.or_abort`, `5.minutes()`, `.snake()`.
- `#[derive(...)]` auto-implements traits (`Clone`, `Debug`, `Serialize`, `Event`, `Queueable`, `Authenticatable`, `Section`).
- Attribute macros like `#[model]`, `#[laravel::input]`, `#[job]`, `#[command("x")]`, `#[middleware]` rewrite/annotate the item at compile time. Function-like macros end in `!`: `props! {}`, `create! {}`, `update! {}`, `json! {}`, `route!()`, `redirect!()`, `laravel::db::migrations!()`.

### Modules and visibility
- `mod foo;` in a parent file includes `foo.rs` or `foo/mod.rs`. **Undeclared files are not compiled.**
- `pub` makes an item visible outside its module; `pub use x::Y;` re-exports. `crate::` is the root of this crate (`app`), `super::` the parent module. In tests, your crate is `app::...`.

### Async
- `async fn` returns a future; nothing happens until `.await`. All handlers, jobs, listeners, commands, tests are async on Tokio.
- Never block the thread (`std::thread::sleep`, blocking IO, long CPU loops) inside async code; use `tokio::time::sleep` (except in workflows, where `run.sleep` is required) or `laravel::task`.
- Don't hold a `std::sync::Mutex` guard across an `.await`; use `tokio::sync::Mutex` or scope the lock.
- `tokio::spawn` loses the Laravel context; use `laravel::task::spawn`.

### Generics and turbofish
- `request.parse::<MyInput>()`, `resolve::<Stripe>()`, `session.get::<String>("k")`: the `::<T>` ("turbofish") tells a generic function which type to produce when it can't infer it.
- `Inject<T>`, `Valid<T>`, `Query<T>`, `Authenticated<T>` are generic wrapper types; destructure them in the argument list: `Valid(input): Valid<StorePost>`.

### Closures
- `|x| x + 1` / `async || ...` / `async |app| { ... }`. Closures capture variables from their scope; the builder closures in `app.rs` (`|routing, _| {...}`) receive the builder and the config. `_` means "I'm ignoring this argument".

### Cargo and compile errors
- The compiler is your test suite's first layer: misspelled column, wrong type in `props!`, missing `#[validate(anyone)]`, `Valid<T>` not last, missing `#[serde(skip)]` on `PasswordHash` are all compile errors. Read the error top to bottom; `rustc` usually suggests the fix.
- `cargo check` is faster than `cargo build` when you only want type errors. `cargo clippy` adds lints (CI treats warnings as errors). `cargo fmt` formats.
- First build takes minutes (compiles the framework); subsequent builds take seconds thanks to incremental compilation and the shared cache.

### Idioms the project's skills insist on
- Resource handlers with the seven CRUD verbs; sub-resource modules (`published_posts::store`) instead of custom verbs.
- Model + policy + factory in one file under `src/models/`.
- Plain `pub async fn` action functions in `src/actions/` for reusable multi-step logic; no repository/manager layers.
- Comments only for a non-obvious *why*, ending in `...`.
- Tests: feature tests through HTTP with fakes; jobs/listeners tested directly; never hardcode IDs; never `let _ = fake()`.

---

## 3. Mental model summary

> A Laravel for Rust app is **one compiled async server binary** whose structure is declared in `src/lib.rs`, assembled in `src/app.rs`, and extended by **attribute-annotated items the compiler registers for you**. Requests flow through Tower middleware groups into Axum handlers whose **argument types do the extracting and validating**. Data access is through **typed models without lazy loading**, schema changes are **forward-only migrations compiled into the binary**, and the **same binary is the CLI**, the queue worker and the scheduler. Everything that would be a runtime error in PHP is pushed to compile time wherever the framework can manage it.
