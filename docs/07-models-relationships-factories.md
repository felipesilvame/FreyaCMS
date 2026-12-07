# Models, Relationships, Factories & Search (the Eloquent equivalent)

This document explains how the data layer of this application works in Laravel for Rust (`laravel-rust` 0.2.0, imported as `laravel::`), aimed at a developer who knows Eloquent well and is new to Rust. It covers declaring models, querying with typed columns, writing with `create!` / `update!`, every relationship type, model factories, and the optional `search` feature, and it points out where the Rust framework deliberately departs from Eloquent. Everything described here is drawn from the framework's bundled guides (`models.md`, `model-relationships.md`, `factories.md`, `search.md`); the section at the end lists the exact anchors used.

---

## 1. Coming from Laravel PHP

| Eloquent (PHP) | Laravel for Rust | Notes |
| --- | --- | --- |
| `class User extends Model` | `#[model] pub struct User { ... }` | Each field is a column. The macro derives `Clone`, `Debug`, `Serialize` for you. |
| `protected $table = 'people'` | `#[model(table = "people")]` | Also `connection = "..."`, `route_key = "slug"`, `morph = "..."`. |
| `protected $primaryKey` | `#[key]` on a field (default: the `id` field) | Key type decides generation: integers by the DB, `Uuid` (v7) and `Ulid` by `create`, `String` must be given. |
| `$fillable` / `$guarded` | `#[laravel::input(fills = Post)]` fill struct + `create!(Post { user: &user, ..input })` | The fill struct *is* the allow-list; mass assignment of undeclared fields is impossible. |
| `$casts` | The field's Rust type (`bool`, `Decimal`, `Timestamp`, `Option<T>`), `#[derive(Enum)]` for enums, `#[derive(db::Json)]` for JSON structs, `#[embed]` for multi-column values | No cast array; the compiler enforces the type. |
| `$hidden` | `#[serde(skip)]` on the field | `PasswordHash`, `RememberToken`, `Encrypted<T>` *must* be skipped or the model fails to compile. |
| `$attributes` defaults | `#[default]` on the field | Marks a column with a *database* default; `create!` may omit it and returns the DB-assigned value. |
| `$timestamps = true` | Just declare `created_at: Timestamp` and `updated_at: Timestamp` | Automatic on `create!`/`update!`; not on bulk `insert` or raw `db::table`. |
| `User::find($id)` / `findOrFail` | `User::find(id)` → `Option<User>`; `User::find_or_fail(id)` → 404 on miss | Also `find_many([..])`, `first_where(cond)`, `.first()`, `.first_or_fail()`. |
| `User::all()` | `User::all().await?` | Returns `Vec<User>`. |
| `where('votes', '>', 100)` | `Post::query().filter(Post::votes.gt(100))` | Typed column constants; wrong type is a compile error. Combine with `&`, `\|`, `!`. |
| `orderBy('x', 'desc')` / `latest()` | `.order_by(Post::votes.desc())` / `.latest(Post::created_at)` | |
| `whereHas` / `doesntHave` / `has('posts', '>=', 3)` | `.has(User::posts)`, `.has_where(User::posts, cond)`, `.doesnt_have(..)`, `.filter(User::posts.count().ge(3))` | |
| `withCount('comments')` | `.with_count(Post::comments)` then `post.comments.count()` | Also `with_sum`, `with_max`, `with_min`, `with_avg`, `with_exists`. |
| `chunkById` / `lazyById` / `cursor` | `.chunk_by_id(100)`, `.lazy_by_id(..)`, `.cursor()` | Chunk methods return streams consumed with `try_next()`. |
| `public function comments() { return $this->hasMany(Comment::class); }` | `#[has_many] pub comments: HasMany<Comment>` field | Relationships are struct fields, not methods. `post.comments` reads the loaded data; `post.comments()` builds a query. |
| `$post->comments` (lazy load) | **No equivalent.** Eager load with `.with(Post::comments)` or query with `post.comments()` | Reading an unloaded relationship panics with a message naming the missing `.with(..)`. |
| `with(['user', 'comments.user'])` | `.with((Post::user, Post::comments.with(Comment::user)))` | Tuples for several, chained `.with` for nested, `.query(\|q\| ..)` to constrain. |
| `$user->load('posts')` / `loadMissing` | `user.load(User::posts).await?` / `load_missing` | Also `load_count`, `load_sum`, etc. |
| `$post->comments()->create([...])` | `create!(post.comments() { body: "..", user: &user })` | FK is filled in automatically. |
| `attach` / `detach` / `sync` / `toggle` / `updateExistingPivot` | `post.tags().attach(..)`, `detach`, `sync`, `toggle`, `update_join_row` | `sync`/`toggle` return `SyncChanges { attached, detached, updated }`. |
| `withPivot([...])` / `$role->pivot->level` | `#[join_row(table = "role_user")] struct Membership` + `BelongsToMany<Role, Membership>`; read `role.join.level` | Typed, compile-checked pivot columns; written with `joined!`. |
| `morphTo` / `morphMany` / `morphToMany` | `#[morph] enum Commentable { Post(Post), Video(Video) }` + `#[morph_to]`, `#[morph_many(Comment::commentable)]`, `#[morph_to_many(Tagging::taggable)]` | The enum defines the closed set of parent types. |
| Accessors / mutators (`getXAttribute`) | **No equivalent.** Write ordinary `impl Post { pub fn ... }` methods; for derived *stored* columns use `Hooks` | No magic attribute interception. |
| Local scopes (`scopePublished`) | Associated fn returning `db::Condition` (`Post::is_published()`), or `fn(Builder<Post>) -> Builder<Post>` chained with `.scope(..)` | |
| Global scopes | **No equivalent documented.** Use filtered relationships (`#[has_many(filter = ..)]`) and explicit scopes | |
| Observers / `creating` / `updating` / `deleting` | `#[model(hooks)]` + `impl Hooks for Article { async fn creating(..) .. }` | Hooks run *before* the write and can abort it. |
| Model events `created` / `updated` / `deleted` | `Created<M>`, `Updated<M>`, `Deleted<M>` events + `#[listener]` | Dispatched *after* the write, delayed until the transaction commits. |
| `saveQuietly` / `withoutEvents` | `.quietly()` on `create!`/`update!`, `delete_quietly()`, `model::without_events(async { .. })` | |
| `SoftDeletes` trait | **No equivalent in the model layer.** `schema` can create a `deleted_at` column via `soft_deletes()`, but nothing auto-scopes or restores | Model it yourself with `Option<Timestamp>` + a scope. |
| `$post->save()` | **No equivalent.** Writes are `create!` / `update!` / `.delete()` | There is no dirty-tracking "save". |
| `$post->update([...])` | `update!(post { title: "..", ..input }).await?` | Writes only changed columns; skips the query entirely when nothing changed. |
| `increment('views')` | `update!(post { views += 1 })` or `post.increment(Post::views, 1)` | Atomic SQL. |
| `firstOrCreate` / `updateOrCreate` | `User::first_or_create(cond, create!(User { .. }))`, `update_or_create` | `.found_or_created()` tells you which happened. |
| `insert([...])` / `upsert` | `User::insert(row!([..]))`, `User::upsert(rows, [User::email], [User::name])` | No hooks, no events, no model hydration. |
| `replicate()` | `create!(Address { kind: "billing", ..shipping.replicate() })` | `.except(..)` to drop columns. |
| `$model->fresh()` / `refresh()` | `post.fresh().await?` → `Option<Post>`; `post.refresh().await?` | |
| `$a->is($b)` | `a.is(&b)` / `is_not` | Compares key + connection. |
| `toArray()` / `toJson()` | Serde `Serialize` (automatic) via `Json(post)` or `props! { post }` | Unloaded relationships are omitted automatically. |
| `HasFactory` + `database/factories/UserFactory.php` | `#[factory(User)] pub struct UserFactory;` with `fn definition(fake: &mut Faker) -> impl IntoCreate<User>` | Lives in the model file; gives `User::factory()`. |
| Factory states (`->unverified()`) | `pub fn unverified(self) -> Self { self.state(\|user, _\| ..) }` | |
| `->count(3)->for($user)->has(Post::factory())` | `.count(3).for_(Post::user, &user).has(User::posts, Post::factory().count(3))` | `for_` has a trailing underscore (`for` is a keyword). |
| `->make()` | **No equivalent.** `create()` inserts; `insert()` bulk-inserts without hydration | No in-memory unsaved model. |
| Laravel Scout | `search` Cargo feature: `#[model(searchable)]`, `#[search]` field marks, `impl Searchable for Post {}`, `Post::search("rust")` | **Not enabled in this project's `Cargo.toml` yet.** |
| Route model binding | Same idea: handler parameter `post: Post` for `{post}` | Also `{post:slug}`, `scope_bindings()`. |

---

## 2. Concepts, following the guides

### 2.1 Declaring a model

A model is a struct with named fields annotated with `#[model]`. Each field maps to a column of the same name; nullable columns are `Option<T>`; columns with a database default carry `#[default]`. Relationship fields are *not* columns.

```rust
// src/models/post.rs
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct Post {
    pub id: i64,
    pub user_id: i64,
    pub title: String,
    pub body: Option<String>,
    #[default]
    pub votes: i64,
    #[default]
    pub views: i64,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}
```

`#[model]` derives `Clone`, `Debug`, and `Serialize`. Do not add those derives yourself. It also generates associated functions (`query`, `find`, `create`, `update`, `delete`, ...) and a typed column constant per field (`Post::title`, `Post::votes`), so a field cannot be named after one of those functions; rename the Rust field and map it with `#[column("query")]`.

#### Naming conventions and overrides

| Convention | Rule | Override |
| --- | --- | --- |
| Connection | The default connection | `#[model(connection = "directory")]` |
| Table | Struct name in snake case, pluralized (`BlogPost` → `blog_posts`, `Category` → `categories`) | `#[model(table = "people")]` |
| Key | The `id` field | `#[key]` on another field |
| Column | The field's name | `#[column("is_admin")]` on the field |
| Route key | The key | `#[model(route_key = "slug")]` |

```rust
use laravel::model::model;
use laravel::str::Uuid;

#[model(table = "people", connection = "directory", route_key = "slug")]
pub struct Person {
    #[key]
    pub uuid: Uuid,
    pub slug: String,
    #[column("is_admin")]
    pub admin: bool,
}
```

#### Primary keys

| Key type | New keys |
| --- | --- |
| `i64`, `i32`, and the other integer types | Assigned by the database (the auto-increment column from `table.id()`) |
| `Uuid` | `create` generates a time-ordered version 7 UUID |
| `Ulid` | `create` generates a ULID |
| `String` | Must be provided explicitly when creating |

The guides use `id: i64`. This project's starter `User` uses `id: u64`; unsigned integers are in the supported type list, so both work, but keep the same type on both ends of a relationship (`user_id` must match `User::id`).

#### Column types (the `$casts` replacement)

| Rust type | Import | Column kind |
| --- | --- | --- |
| `i8`..`i64`, `u8`..`u64`, `usize` | Prelude | Integers |
| `f32`, `f64` | Prelude | Floats |
| `Decimal` | `laravel::numeric::Decimal` | Exact decimals (money, rates) |
| `bool` | Prelude | Booleans |
| `String` | Prelude | Text / `VARCHAR` |
| `Vec<u8>` | Prelude | Binary |
| `Timestamp` | `laravel::time::Timestamp` | Timestamps |
| `civil::Date`, `civil::Time`, `civil::DateTime` | `laravel::time::civil` | Calendar dates/times |
| `Uuid`, `Ulid`; `IpAddr`, `Ipv4Addr`, `Ipv6Addr` | `laravel::str`; `std::net` | Identifiers; IP addresses |
| `Json<T>`, `serde_json::Value`, `#[derive(db::Json)]` | `laravel::db` | JSON columns |
| `#[derive(Enum)]` | Prelude | Enum stored as text |
| `Vector` | `laravel::db::Vector` | Vector embeddings |
| `Encrypted<T>` | `laravel::crypt::Encrypted` | Encrypted columns |
| `PasswordHash` | `laravel::hash::PasswordHash` | Hashed passwords |
| `RememberToken` | `laravel::auth::RememberToken` | Remember-me tokens |

Any of these may be wrapped in `Option<T>` for a nullable column.

#### Timestamps

If the struct has `created_at` and `updated_at` (`Timestamp` or `Option<Timestamp>`), both are set on `create!` and `updated_at` is refreshed on every update, including `update`, `increment`, and `decrement` on a query. An explicitly passed timestamp is preserved (useful for imports). Bulk `insert` and raw `db::table` queries do *not* maintain timestamps.

### 2.2 Enum, JSON, and embedded columns

**Enum columns** store a Rust enum as text using its Serde name:

```rust
use laravel::prelude::*;
use laravel::model::model;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Plan {
    Free,
    Pro,
}

#[model]
pub struct Customer {
    pub id: i64,
    pub email: String,
    pub plan: Plan,
}
```

They work in typed queries and writes: `Customer::plan.eq(Plan::Pro)`, `update!(customer { plan: Plan::Pro })`. An enum whose variants carry data must go in a JSON column instead.

**JSON columns** use a struct deriving `Clone, Debug, Serialize, Deserialize, db::Json` (or `Json<Vec<T>>`, `Json<HashMap<K, V>>`, `serde_json::Value`) backed by `table.json(..)`/`table.jsonb(..)`. Inside `create!`, pass a JSON struct as a variable or wrap an inline literal in parentheses so it is not parsed as a nested related model. Update one key in place with `user.update_values(values! { "preferences->theme": "dark" })`, and filter with `User::preferences.path("theme").eq("dark")`.

**Embedded values** spread one struct over several columns (`total_amount`, `total_currency`) with `#[derive(db::Embed)]` and `#[embed]` on the model field; `Order::total.amount.gt(1000)` filters a sub-column.

### 2.3 Retrieving models

Entry points:

```rust
let posts = Post::all().await?;

let posts = Post::query()
    .filter(Post::published_at.is_not_null())
    .order_by(Post::published_at.desc())
    .limit(10)
    .get()
    .await?;

let post: Option<Post> = Post::find(1).await?;
let post = Post::find_or_fail(id).await?;          // 404 (ModelNotFound) if missing
let posts = Post::find_many([1, 2, 3]).await?;

let post = Post::first_where(Post::title.eq("Hello")).await?;
let post = Post::query().filter(Post::slug.eq(slug)).first_or_fail().await?;
```

`keys()` on a `Vec`/slice of models extracts primary keys in order (`Post::user_id.is_in(users.keys())`). `pluck(Post::title)` returns `Vec<T>` and `value(Post::title)` returns `Option<T>` without hydrating models.

#### Typed columns and operators

```rust
let posts = Post::query()
    .filter(Post::title.starts_with("Laravel") & Post::votes.ge(10))
    .filter(Post::updated_at.gt(Post::created_at))
    .order_by(Post::votes.desc())
    .get()
    .await?;
```

Each comparison accepts an owned value, a reference, or another column of the same type; `String` columns accept `&str`; `Option<T>` columns accept `T`.

| Method | Columns | SQL |
| --- | --- | --- |
| `eq`, `ne`, `lt`, `le`, `gt`, `ge` | Every column | `=`, `<>`, `<`, `<=`, `>`, `>=` |
| `is_in(values)`, `is_not_in(values)` | Every column | `in (...)`, `not in (...)`; empty `is_in` matches nothing, empty `is_not_in` matches everything; also accepts a subquery |
| `between(low, high)` | Every column | `between ... and ...` |
| `is_null()`, `is_not_null()` | `Option<T>` columns | `is null`, `is not null` |
| `like(pattern)` | `String` / `Option<String>` | `like` (`%`, `_` wildcards) |
| `like_case_sensitive(pattern)` | `String` / `Option<String>` | Case-sensitive `like` on every database |
| `starts_with`, `ends_with`, `contains` | `String` / `Option<String>` | `like`, with `%` and `_` in the text escaped |
| `is_past()`, `is_future()` | `Timestamp` columns | `<` / `>` now |
| `is_today()`, `is_before_today()`, `is_after_today()` | `Timestamp` columns | Date comparison against today (UTC) |
| `asc()`, `desc()` | Every column | Ordering |

Combine with `&`, `|`, `!`. For SQL the typed columns cannot express, mix in `db::raw!("extract(dow from created_at) = 1")`.

#### Aggregates and subqueries

```rust
let published = Post::query().filter(Post::published_at.is_not_null()).count().await?;
let total_votes: Option<i64> = Post::query().sum(Post::votes).await?;
let average_votes: Option<f64> = Post::query().avg(Post::votes).await?;

// `select_column` turns a model query into a subquery usable in `is_in` or any comparison
let average = Post::query().select_column(Post::votes.avg());
let popular = Post::query().filter(Post::votes.gt(average)).get().await?;
```

#### Ordering

```rust
let posts = Post::query()
    .order_by(Post::votes.desc())
    .order_by(Post::title)        // tie-breaker
    .get()
    .await?;

let posts = Post::query().latest(Post::created_at).limit(10).get().await?;
```

`in_order_of(Ticket::priority, [Priority::Urgent, Priority::High])` sorts by position in a list (type-checked against the column); unlisted values come last.

For pages, `paginate(15)`, `simple_paginate(15)`, and `cursor_paginate(..)` return paginators (see `pagination.md`); pair them with a deterministic `order_by`.

#### Scopes

A scope is an associated function returning `db::Condition`, passed to `filter`:

```rust
use laravel::db::Condition;

impl Post {
    pub fn is_published() -> Condition {
        Post::published_at.is_not_null()
    }

    pub fn by(user: &User) -> Condition {
        Post::user_id.eq(user.id)
    }
}

let posts = Post::query()
    .filter(Post::by(&user) & Post::is_published())
    .get()
    .await?;
```

Give scopes names that do not collide with column constants (`is_published`, not `published_at`). A scope that needs ordering, limits, or eager loads takes and returns `Builder<Self>` and is applied with `.scope(Post::trending)`.

#### Chunking and streaming

```rust
use laravel::stream::TryStreamExt;

let mut pages = Post::query().filter(Post::votes.eq(0)).chunk_by_id(100);

while let Some(posts) = pages.try_next().await? {
    for post in posts {
        post.delete().await?;
    }
}
```

`chunk_by_id` pages by primary key (safe while deleting/updating); `lazy_by_id` yields one model at a time; `chunk` uses the query's own `order_by`; `_desc` variants walk keys downward. All chunked methods honour `with(..)` eager loads per page. `cursor` streams rows over one query and therefore cannot eager-load.

To compare two instances, `a.is(&b)` / `a.is_not(&b)` check primary key and connection only; derive `PartialEq` for field-level `==`. When a `#[belongs_to]` is not loaded, compare `post.user_id == user.id`.

### 2.4 Creating models

`create!` inserts a row and returns the stored model with its generated key, timestamps, and database defaults:

```rust
use laravel::model::create;
use laravel::prelude::*;

use crate::models::{Post, User};

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let post = create!(Post { title: "My first post", user: &user }).await?;

    Ok(redirect!(posts::show, &post))
}
```

Accepted conversions per field: the column type or a reference to clone, `&str` for `String`, `T` for `Option<T>`, `laravel::now()` for `Timestamp`, and a plain-text password for `PasswordHash` (hashed with `hash::make` before storing). A `#[belongs_to]` field accepts the related model and fills the foreign key.

**Required columns are checked at compile time.** Every non-nullable column without `#[default]` that is not a generated key or a managed timestamp must be supplied, or compilation fails with a message such as `can't create a Post without user (or user_id) and title`. Ending the fields with `..` opts out of the compile-time check (the check then runs before the insert).

#### Fill structs (`$fillable`)

```rust
#[laravel::input(fills = Post)]
#[validate(authenticated)]
pub struct NewPost {
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(required)]
    pub body: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewPost>,
) -> laravel::Result<Redirect> {
    let post = create!(Post { user: &user, ..input }).await?;

    Ok(redirect!(posts::show, &post))
}
```

Only fields declared on the fill struct are written, so a client cannot submit `user_id` or `is_admin`. Explicit fields before `..input` override the input. `#[fill(column = "nickname")]` remaps a field; `#[fill(skip)]` excludes it (e.g. `tag_ids` handled separately); `..&input` borrows so you can read `input` afterward. Outside HTTP, `#[derive(Validate, Fill)] #[fills(Post)]` gives the same behaviour.

#### Nested and batched creates

```rust
let post = create!(Post {
    title: "Hello",
    user: User { name: "Abigail", email: "abigail@laravel.com", password: "secret" },
})
.await?;
```

A bracketed list `create!([Post { .. }, Post { .. }])` inserts several rows and returns a `Vec`. Both forms run in one transaction; the returned models already have the created relationships hydrated.

When the columns depend on runtime conditions, `Post::create()` returns a builder with a setter per column and relationship plus `.fill(input)`: `let mut create = Post::create().user(&user).fill(input); if verified { create = create.published_at(laravel::now()); } let post = create.await?;`.

#### `first_or_create` / `update_or_create`

```rust
let user = User::first_or_create(
    User::email.eq(email),
    create!(User { name, password, .. }),
)
.await?;
```

`eq` values combined with `&` in the lookup condition are copied into the insert, so the trailing `..` says "the condition supplies the rest". Chain `.found_or_created()` to get `FoundOrCreated::Created(model)` or `Found(model)`. Put a unique index on the lookup column; with one in place, a losing concurrent insert is caught and the winning row is fetched.

#### Bulk `insert` and `upsert`

```rust
use laravel::model::row;

let rows = row!([
    User { email: "taylor@laravel.com", name: "Taylor", password: "secret" },
    User { email: "abigail@laravel.com", name: "Abigail", password: "secret" },
]);

let inserted = User::insert(rows).await?;

// or, when some rows may already exist: match on `email`, update only `name`
let affected = User::upsert(more_rows, [User::email], [User::name]).await?;
```

Columns of mixed types go in a tuple instead of an array: `(User::name, User::email_verified_at)`. `insert` still sets timestamps and hashes passwords. Neither `insert` nor `upsert` runs hooks, dispatches events, or creates nested related models.

To replicate, `create!(Address { kind: "billing", ..shipping.replicate() })` copies columns (fresh key and timestamps, no relationships); `.except((Flight::last_flown_at, Flight::last_pilot_id))` drops columns.

### 2.5 Updating models

`update!` writes only the columns that changed, plus `updated_at`, and updates the in-memory model. If nothing changed, no query, hooks, or events run.

```rust
use laravel::model::update;

#[laravel::input(fills = Post)]
#[validate(anyone)]
pub struct EditPost {
    #[validate(required, max_length(255))]
    pub title: String,
}

pub async fn update(mut post: Post, Valid(input): Valid<EditPost>) -> laravel::Result<Redirect> {
    update!(post { published_at: laravel::now(), ..input }).await?;

    Ok(redirect!(posts::show, &post))
}
```

Note `mut post`: the model is mutated in place after the await.

- **Partial updates:** wrap fill-struct fields in `Sometimes<T>` so omitted JSON fields are skipped rather than written as `NULL`; `Sometimes<Option<T>>` distinguishes "absent" from explicit `null`.
- **Atomic counters:** `update!(post { views += 1 })`, `update!(post { votes -= 1 })`, or `post.increment(Post::views, 1)`.
- **Builder:** `post.update().fill(&input).published_at(None::<Timestamp>).await?` (annotate `None` with its inner type).
- **Bulk updates:** pass a query instead of a model. Returns the affected row count, maintains `updated_at`, skips hooks/events.

```rust
update!(user.posts().filter(Post::published_at.is_null()) {
    published_at: laravel::now(),
})
.await?;

update!(Post::query().filter(Post::user_id.eq(old_author.id)) { user: &new_author }).await?;
```

- **Untyped values:** `update_values(values! { "options->theme": "dark", score: col("votes") * 2 })` for JSON paths or SQL expressions. On a model it reloads the row afterward.
- **Reload:** `post.fresh().await?` returns a new `Option<Post>`; `post.refresh().await?` reloads in place including loaded relationships.

### 2.6 Deleting models

```rust
post.delete().await?;                                   // consumes the model
let deleted = Post::destroy([1, 2, 3]).await?;          // loads each, runs hooks + events
let deleted = Post::query().filter(Post::votes.eq(0)).delete().await?;   // SQL only, no hooks/events
let deleted = Post::query().oldest(Post::created_at).limit(1000).delete().await?;
```

`delete` takes the model by value, so Rust prevents using it afterwards. `post.tags().delete()` on a many-to-many deletes the `Tag` rows; use `detach` to only unlink.

### 2.7 Serialization (JSON responses and Inertia props)

Because `#[model]` derives `Serialize`, models go straight into `Json(post)`, `props! { post }`, or `data! { post }`. Every column is included unless marked `#[serde(skip)]` (or `#[serde(skip_serializing)]` if the model also derives `Deserialize`).

```rust
#[model]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[serde(skip)]
    pub api_secret: Option<Encrypted<String>>,
}
```

`PasswordHash`, `RememberToken`, and `Encrypted<T>` deliberately do not implement `Serialize`; `#[model]` rejects them at compile time unless skipped. Automatically omitted: unloaded relationships, aggregates not requested, and framework metadata. Standard Serde attributes work (`rename`, `rename_all = "camelCase"` which also renames relationships and aggregates, `skip_serializing_if`). For a different shape, define a `#[derive(Serialize)]` response struct and `impl From<User>`.

Loaded relationships serialize under their field name; aggregates as `posts_count`, `posts_exists`, `posts_sum_votes`, `posts_max_published_at`; join rows nest under `"join"`; a loaded `#[morph_to]` serializes as the bare parent object with the `*_type` column indicating which model. `user.without_relations()` returns a copy with only columns.

### 2.8 Hooks and events (observers)

**Hooks** run *before* a write and may mutate pending values or abort:

```rust
use laravel::model::{Changes, Draft, Hooks, model};
use laravel::str::Str;

#[model(hooks)]
pub struct Article {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub locked: bool,
}

impl Hooks for Article {
    async fn creating(article: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(slug) = article.get(Article::title).map(|title| title.slug()) {
            article.set(Article::slug, slug);
        }

        Ok(())
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        if changes.has(Article::title) {
            laravel::abort_if(self.locked, 409)?;

            self.slug = self.title.slug();
        }

        Ok(())
    }

    async fn deleting(&self) -> laravel::Result<()> {
        laravel::abort_if(self.locked, 409)
    }
}
```

`creating` receives a `Draft` (no model exists yet): `draft.get(column)` / `draft.set(column, value)`.

**Events** are dispatched *after* a single-model write: `Created<M>`, `Updated<M>`, `Deleted<M>` from `laravel::model`, handled with `#[listener] async fn send_welcome_email(event: Event<Created<User>>) -> laravel::Result<()>`; the record is on `event.model`. `Updated` carries `event.changes` (`has`, `old`, `new`, iteration). Inside a transaction, listeners wait for commit and are skipped on rollback. Mute with `.quietly()`, `delete_quietly()`, or `model::without_events(async { .. })` (hooks still run).

| Write | Hooks | Event |
| --- | --- | --- |
| `create!`, `create`, lists, related models, creates through a relationship | `creating` per row | `Created` per row |
| `first_or_create`, `update_or_create` | `creating` on insert, `updating` on update | `Created` / `Updated` |
| `update!`, `update`, `increment`, `decrement` | `updating` | `Updated` |
| `delete`, `destroy` | `deleting` | `Deleted` per model |
| `insert`, `upsert`, `update_values`, and `update!`/`update`/`delete` on a *query* | None | None |

### 2.9 Relationships

A relationship is a field with an attribute and a matching wrapper type. Queries return relationship fields *unloaded*; they are never loaded lazily.

```rust
#[model]
pub struct Post {
    pub id: i64,
    pub user_id: i64,
    pub title: String,
    #[default]
    pub votes: i64,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_many]
    pub comments: HasMany<Comment>,
}
```

Three things exist for every relationship field named `comments`:

| Form | Meaning |
| --- | --- |
| `post.comments` | The loaded data (derefs to `&[Comment]`; panics if not loaded) |
| `post.comments()` | A `db::Builder<Comment>` scoped to this post |
| `Post::comments` | A descriptor used in `with`, `with_count`, `has`, `for_`, `has(..)` |

#### Has one / has many

```rust
#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,

    #[has_many]
    pub posts: HasMany<Post>,
    #[has_one]
    pub profile: HasOne<Option<Profile>>,
    #[has_many(foreign_key = "author_email", local_key = "email")]
    pub authored_posts: HasMany<Post>,
}
```

Default foreign key: parent snake-case name + `_id` (`user_id`). Use `HasOne<Option<Profile>>` unless every parent is guaranteed a row; loading a non-optional `HasOne<Profile>` fails when none exists.

#### Belongs to

```rust
#[model]
pub struct Post {
    pub id: i64,
    pub user_id: i64,
    pub editor_id: Option<i64>,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub editor: BelongsTo<Option<User>>,
    #[belongs_to(foreign_key = "author_email", owner_key = "email")]
    pub author: BelongsTo<User>,
}
```

The field name + `_id` is the foreign key (`user` → `user_id`). Use `BelongsTo<Option<User>>` when the FK is nullable or the parent might be missing.

#### Belongs to many

```rust
#[model]
pub struct Post {
    pub id: i64,

    #[belongs_to_many]
    pub tags: BelongsToMany<Tag>,
}
```

Join table: both snake-case names alphabetically joined with `_` (`post_tag`), columns `post_id` and `tag_id`. Override with `#[belongs_to_many(table = "role_user", foreign_join_key = "member_id", related_join_key = "role_id")]`. The migration should add `table.unique(["post_id", "tag_id"])`.

Calling `post.tags()` returns `model::ManyToMany`; call `.query()` on it before chaining `filter`/`order_by`.

#### Has one of many

```rust
#[has_many]
pub orders: HasMany<Order>,
#[has_one(latest_of_many)]
pub latest_order: HasOne<Option<Order>>,
#[has_one(of_many(Order::price, max))]
pub largest_order: HasOne<Option<Order>>,
```

`latest_of_many` / `oldest_of_many` pick by primary key unless given a column (`latest_of_many = Order::placed_at`); `of_many(col, max|min)` picks by value. Conditions in `has_where` apply to the single chosen row.

#### Through relationships

```rust
#[has_many]
pub environments: HasMany<Environment>,
#[has_many_through(Project::environments, Environment::deployments)]
pub deployments: HasManyThrough<Deployment>,
```

`#[has_one_through(Mechanic::car, Car::owner)]` is the single-row variant. Through attributes name two existing relationships and take no key options. They are read-only: create through the intermediate (`create!(environment.deployments() { .. })`).

#### Filtered relationships

```rust
#[has_many]
pub posts: HasMany<Post>,
#[has_many(filter = !Post::published_at.is_null())]
pub published_posts: HasMany<Post>,
```

Works with `with`, `with_count`, `has`, and `user.published_posts()`. Creating through a filtered relationship auto-fills `eq` constraints (e.g. `approved: true`), but not inequality constraints. On `#[belongs_to_many]`, `filter` may constrain join-row columns (`filter = Membership::level.eq("admin")`), and `sync`/`detach`/`toggle` then only touch matching join rows.

#### Querying through a relationship

```rust
let drafts = user
    .posts()
    .filter(Post::published_at.is_null())
    .order_by(Post::created_at.desc())
    .get()
    .await?;

let count = user.posts().count().await?;
user.posts().filter(Post::votes.lt(-10)).delete().await?;
```

Each `filter` call is wrapped in its own parentheses, so `|` inside a filter never escapes the parent scope.

#### Filtering by related rows (`whereHas`)

```rust
let authors = User::query().has(User::posts).get().await?;
let popular = User::query().has_where(User::posts, Post::votes.gt(10)).get().await?;
let lurkers = User::query().doesnt_have(User::posts).get().await?;   // also doesnt_have_where

let users = User::query()
    .filter(User::posts.exists() | User::email.ends_with("@laravel.com"))
    .get()
    .await?;

let prolific = User::query().filter(User::posts.count().ge(3)).get().await?;
let popular = User::query().filter(User::posts.count_where(Post::votes.gt(10)).ge(3)).get().await?;
let busiest = User::query().order_by(User::posts.count().desc()).limit(10).get().await?;
```

#### Eager loading

```rust
let posts = Post::query().with(Post::user).get().await?;

let posts = Post::query().with((Post::user, Post::comments)).get().await?;

let users = User::query()
    .with(User::posts.with((Post::comments, Post::tags)))
    .get()
    .await?;

let users = User::query()
    .with(User::posts.query(|posts| {
        posts
            .filter(!Post::published_at.is_null())
            .order_by(Post::published_at.desc())
            .limit(3)
    }))
    .get()
    .await?;
```

One query runs per relationship. `limit`/`offset` inside an eager load apply per parent; always add `order_by` when limiting. `with` and `query` chain in either order and nest.

#### Counting and aggregating related rows

```rust
let posts = Post::query().with_count(Post::comments).get().await?;

for post in &posts {
    println!("{} has {} comments", post.title, post.comments.count());
}

let users = User::query()
    .with_sum(User::posts, Post::votes)
    .with_max(User::posts, Post::published_at)
    .get()
    .await?;

let votes: i64 = users[0].posts.sum(Post::votes);
let latest: Option<Timestamp> = users[0].posts.max(Post::published_at);
```

| Method | Return type |
| --- | --- |
| `sum(column)` | `i64` / `f64` / `Decimal` (`0` when no rows) |
| `avg(column)` | `Option<f64>` |
| `max(column)`, `min(column)` | `Option<T>` |

`with_exists((User::posts, User::profile))` plus `user.posts.exists()`. Constrained descriptors (`Post::comments.query(..)`) work with every aggregate.

#### Loading onto models you already have

```rust
user.load(User::posts.with(Post::comments)).await?;   // `mut user: User` from route binding
user.load_count(User::posts).await?;
user.load_sum(User::posts, Post::votes).await?;

users.load((User::posts, User::profile)).await?;      // also on Vec<User>
posts.load_missing(Post::user).await?;
```

`load` always queries and replaces; `load_missing` skips what is already loaded. A `with_count` does not mark the relationship as loaded.

#### Reading loaded relationships

A loaded field derefs to its value: `post.user.name` (`BelongsTo<User>` → `User`), `post.comments.len()` (`HasMany<Comment>` → `&[Comment]`). Unloaded access panics with `Post::comments isn't loaded; add .with(Post::comments) to the query`; guard with `post.user.is_loaded()` or `post.comments.try_loaded()` (returns `Option<&T>`).

#### Creating and updating through relationships

```rust
create!(post.comments() { body: "First!", user: &user }).await?;      // fills post_id
create!(post.comments() { ..input }).await?;                           // fill struct works too

let tag = create!(post.tags() { name: "Rust" }).await?;   // inserts tag + join row

let comment = post.comments().create().body("Nice post!").user(&user).await?;

update!(post { user: &user }).await?;                       // reassign belongs_to
```

#### Attaching, detaching, syncing

```rust
post.tags().attach(&rust).await?;                         // also [&rust, &release] or [1, 2]
post.tags().detach(&release).await?;

let changes = post.tags().sync(&input.tag_ids).await?;   // SyncChanges { attached, detached, updated }

post.tags().toggle([&rust, &release]).await?;

post.tags().attach((&rust, db::values! { pinned: true })).await?;
post.tags().update_join_row(&rust, db::values! { pinned: true }).await?;
```

#### Join-row models (typed pivots)

```rust
#[join_row(table = "role_user")]
pub struct Membership {
    pub level: String,
    pub expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[belongs_to_many]
pub roles: BelongsToMany<Role, Membership>,
```

Loaded items are `model::Joined<Role, Membership>`: deref to `Role`, join columns on `.join` (`role.join.expires_at`). `Membership::expires_at` is a typed column usable in constrained eager loads, `has_where`, `order_by`. Write join columns with `joined!(Membership { level, expires_at: laravel::now().plus(30.days()) })` in `attach`/`sync`/`update_join_row`, or `Membership::values().fill(input)` for a builder. `user.roles().joined().query(..).paginate(15)` pages roles together with join rows.

#### Polymorphic relationships

```rust
#[morph]
pub enum Commentable {
    Post(Post),
    Video(Video),
}

#[model]
pub struct Comment {
    pub id: i64,
    pub body: String,
    pub commentable_type: MorphType<Commentable>,
    pub commentable_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[morph_to]
    pub commentable: MorphTo<Commentable>,
}

// on Post
#[morph_many(Comment::commentable)]
pub comments: MorphMany<Comment>,
#[morph_one(Image::imageable)]
pub image: MorphOne<Option<Image>>,
```

The migration uses `table.morphs("commentable")`. The type column stores the snake-case struct name unless `#[model(morph = "clip")]`. Loaded `comment.commentable` derefs to the enum, so `match &*comment.commentable { Commentable::Post(post) => .., Commentable::Video(video) => .. }`. Per-variant nested loads: `.morph_with(Post::user)`, `.query::<Post>(|q| ..)`. Filter by parent type: `.has_where(Comment::commentable.of::<Post>(), Post::title.contains("Rust"))`, `.filter(Comment::commentable.is(&post))`, `Comment::commentable_type.eq(MorphType::of::<Video>())`. Write with `create!(post.comments() { .. })` or `create!(Comment { body: "..", commentable: &video })`. Many-to-many polymorphic uses a `#[join_row]` with a `MorphKey<Taggable>` field plus `#[morph_to_many(Tagging::taggable)]` / `#[morphed_by_many(Tagging::taggable)]`.

### 2.10 Factories

A factory is a unit struct with `#[factory(User)]`, which generates `User::factory()`. `definition` returns a `create!` expression; extra methods are states.

```rust
#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
```

Because `User::factory().create()` builds the same create as `create!`, hooks, events, and nested creates run, and each `create()` is one transaction. A definition must cover every required column; the compiler tells you when a new required column breaks it.

**Parents in a definition** are other factories, skipped whenever the caller supplies one via override, `for_`, or `has`:

```rust
#[factory(Post)]
pub struct PostFactory;

impl PostFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Post> {
        create!(Post {
            user: User::factory(),
            title: fake.sentence(),
            body: fake.paragraph(),
        })
    }

    pub fn published(self) -> Self {
        self.state(|post, _| post.published_at(laravel::now()))
    }
}
```

States run after `definition` in chained order; later wins. A parameterised state (`pub fn titled(self, title: impl Into<String>) -> Self`) must capture the value with `move` and pass it to the setter by reference, because the closure runs once per row. For a one-off tweak, call `.state(|post, _| post.title("Draft"))` inline.

**Creating:**

```rust
let user = User::factory().create().await?;
let users = User::factory().unverified().count(3).create().await?;
let users = User::factory().count(50).create().quietly().await?;

let taylor = create!(User::factory() { name: "Taylor", email: "taylor@laravel.com" }).await?;
let abigail = User::factory().unverified().create().name("Abigail").await?;

let users = User::factory()
    .count(10)
    .sequence(|user, _, index| user.email_verified_at((index % 2 == 0).then(laravel::now)))
    .create()
    .await?;
```

Call custom state methods **before** `count`: `count` turns the builder into `Many<User>`, which has `state`, `sequence`, and relationship helpers but not your custom methods (`User::factory().count(3).unverified()` does not compile).

**Relationships:**

```rust
// has_one / has_many (and morph_one / morph_many)
let user = User::factory()
    .has(User::posts, Post::factory().published().count(3))
    .create()
    .await?;
assert_eq!(user.posts.len(), 3);

// belongs_to (and morph_to): existing model or another factory
let posts = Post::factory().count(3).for_(Post::user, &user).create().await?;
let posts = Post::factory().count(3).for_(Post::user, User::factory().unverified()).create().await?;

// belongs_to_many: new or existing related models
let post = Post::factory().has(Post::tags, Tag::factory().count(3)).create().await?;
let posts = Post::factory().count(5).has(Post::tags, &tags).create().await?;
let post = Post::factory()
    .has(Post::tags, (Tag::factory().count(2), db::values! { pinned: true }))
    .create()
    .await?;

// reuse one model across the whole tree
let comments = Comment::factory().count(3).recycle(&user).create().await?;
```

`has` hydrates the relationship on the returned models (except typed join rows, which need `load`). Passing a factory of the wrong model to `has`, or a `create!` expression to `for_`, fails to compile.

**After-creating callbacks** run inside the factory transaction: `self.after_creating(|user| async move { ..; user.roles().attach(&role).await?; Ok(()) })`. The closure receives each created model with its factory-created relationships loaded; an error rolls the whole transaction back.

**`create()` vs `insert()`:** `create()` hydrates and returns models and runs hooks/events/callbacks. `insert()` writes batched multi-row inserts, returns `()`, sets timestamps, and skips hooks, events, `after_creating`, and nested parents (supply them with `recycle`/`for_`). There is no `make()`.

**Fake data** (`Faker`): `name()`, `first_name()`, `email()`, `word()`, `sentence()`, `paragraph()`, `slug()`, `number(1..=100)`, `decimal(1..=999, 2)`, `float(..)`, `boolean(25)`, `pick(&[..])`, `past(30.days())`, `future(1.week())`, `between(..)`, `past_date(..)`, address fields, `url()`, `ipv4()`, `uuid()`, `ulid()`, `alphanumeric(10)`. `fake.unique().email()` avoids repeats in memory (not against existing DB rows). A plain-text string into a `PasswordHash` inside a factory uses a per-application cached hash. `#[laravel::test]` seeds the faker from the test name; `Faker::seed(42)` elsewhere.

**In tests:**

```rust
#[laravel::test]
async fn users_can_delete_their_posts(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let post = Post::factory().for_(Post::user, &user).create().await?;

    app.delete(&format!("/posts/{}", post.id)).acting_as(&user).await.assert_redirect();

    app.assert_model_missing(&post).await;

    Ok(())
}
```

### 2.11 Search (optional `search` feature)

Search is an optional Cargo feature (`features = [.., "search"]`). **This project's `Cargo.toml` does not enable it**; the following applies once it is added. The default `SEARCH_ENGINE=database` runs against the model's table with `LIKE` and full-text indexes; Meilisearch, Typesense, and Turbopuffer are swappable via environment variables.

```rust
use laravel::model::model;
use laravel::search::Searchable;
use laravel::time::Timestamp;

#[model(searchable)]
pub struct Post {
    pub id: i64,
    #[search]
    pub title: String,
    #[search(full_text)]
    pub body: String,
    #[search(filterable)]
    pub published: bool,
    #[search(filterable, sortable)]
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Searchable for Post {}
```

Marks: `#[search]` / `#[search(text)]` is searchable text, `#[search(weight = 3)]` ranks a text field higher on engines with weights, `filterable` allows filtering, `sortable` allows ordering, and `text` can be combined with either. The primary key is always indexed.

```rust
let posts = Post::search(terms)
    .filter(Post::published.eq(true))
    .latest(Post::created_at)
    .with(Post::author)
    .limit(15)
    .get()
    .await?;

let post = Post::search("rust").first().await?;
let ids = Post::search("rust").keys().await?;
```

`Post::search` returns `laravel::search::Query<Post>`; `paginate`/`simple_paginate` return the usual paginators. Filters use `eq`, `ne`, `lt`, `le`, `gt`, `ge`, `is_in`, `is_not_in` on `filterable` fields or the key; `when_some(value, |q, v| ..)` / `when(bool, ..)` apply optional filters. Compound `&`/`|`/`!`, `like`, relationship `has`, and `db::raw!` are **not** supported on search queries; put such constraints in `Searchable::indexed(query: Builder<Self>) -> Builder<Self>`, which also decides which rows are indexed at all. The index syncs after `create!`/`update!`/`delete`/`destroy` commit (only when a marked field changed); `SEARCH_QUEUE=true` moves syncs to the queue.

---

## 3. Where it lives in this project

| Path | Contents |
| --- | --- |
| `src/models/<model>.rs` | One file per model, top-down: the `#[model]` struct (and its enums), then its `#[policy] impl <Model>Policy`, then `#[factory(<Model>)] struct <Model>Factory` |
| `src/models/mod.rs` | `mod user;` and `pub use user::{User, UserFactory};` (add each new model, policy, and factory here) |
| `database/migrations/` | Forward-only migration files that create the tables models map to |
| `database/seeders/mod.rs` | `#[seeder(default, without_events)] async fn database()` using `create!(User::factory() { .. })` |
| `src/app.rs` | `.with_auth(\|auth, _\| auth.session::<model::Users<User>>())` wires the `User` model into session auth |
| `tests/` | Integration tests using `User::factory()` etc. |

The starter `User` model (`src/models/user.rs`) as it exists today:

```rust
use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
```

Points to notice:

- `#[derive(Authenticatable)]` makes the struct usable by the auth guard configured in `src/app.rs`.
- `password: PasswordHash` accepts a plain string in `create!` and stores a hash; `remember_token: Option<RememberToken>` backs "remember me".
- Both carry `#[serde(skip)]`. This is not optional: `PasswordHash` and `RememberToken` do not implement `Serialize`, and `#[model]` refuses to compile unless they are skipped, so a `User` can never leak its hash into an Inertia prop or JSON body.
- `email_verified_at: Option<Timestamp>` is nullable; the `unverified()` state sets it with `None::<Timestamp>` (the inner type annotation is required on `Option` setters).
- The project uses `id: u64` where the guides show `i64`. Both are supported integer key types; be consistent when adding `user_id` foreign keys on other models.
- No model other than `User` exists yet, and there is no policy in `user.rs`; the "model, then policy, then factory" ordering is the convention to follow when adding `Post`, etc.
- The seeder runs `#[seeder(default, without_events)]`, so factories there do not dispatch `Created` events (no need for `.quietly()`).

---

## 4. Footguns & gotchas for a PHP developer

1. **No lazy loading, ever.** `post.comments` on an unloaded relationship panics at runtime. Add `.with(Post::comments)` to the query, call `post.load(..)`, or query via `post.comments()`. Use `is_loaded()` / `try_loaded()` when unsure. Unloaded relationships are silently omitted from JSON, so a missing `with` shows up as a missing key in the frontend, not an error.
2. **Do not derive `Clone`, `Debug`, or `Serialize` on a `#[model]` struct.** The macro already does; a second derive is a compile error.
3. **Nullable means `Option<T>`.** A non-`Option` field on a nullable column fails to load when the value is `NULL`. The same applies to relationships: `BelongsTo<Option<User>>`, `HasOne<Option<Profile>>`, `MorphTo<Option<Commentable>>` when the row may be absent.
4. **`#[default]` is about database defaults, not Rust defaults.** Without it, a non-nullable column must be supplied to `create!` and the build fails otherwise. With it, you may omit the field and get the DB value back.
5. **Required-column check is at compile time.** Adding a `NOT NULL` column without `#[default]` breaks every `create!`, factory `definition`, and `row!` that omits it. That is the intended feedback loop; fix the factory first.
6. **`$fillable` is now a type.** There is no model-level allow-list; each form gets its own `#[laravel::input(fills = Model)]` struct. Never pass a request body straight into `create!`. Explicit fields before `..input` win over the input.
7. **`Option` fields in fill structs write `NULL` when omitted.** For PATCH/Inertia partial forms use `Sometimes<T>` / `Sometimes<Option<T>>`.
8. **No `save()`, no dirty tracking on plain field assignment.** Mutating `post.title = ..` does nothing in the database; use `update!(post { title: .. })`. The variable must be `mut` because `update!` writes back into it.
9. **`delete()` consumes the model.** After `post.delete().await?`, `post` is gone; Rust will not let you use it.
10. **Bulk writes bypass hooks and events.** `insert`, `upsert`, `update_values`, and `update!`/`delete` on a *query* never run `Hooks` or dispatch `Created`/`Updated`/`Deleted`. Bulk `insert` also skips automatic timestamps on raw `db::table` queries (model `insert` still sets them).
11. **`updating` hook vs. `Updated` event.** Hooks run before the write and can abort (`laravel::abort_if(.., 409)`); events run after the transaction commits. Observers in PHP covered both; here they are two mechanisms.
12. **Scopes cannot share a name with a column.** `Post::published_at` is the column constant; name the scope `is_published`.
13. **Many-to-many query builder needs `.query()`.** `post.tags()` is a `ManyToMany` with `attach`/`sync`/`get`/`count`; chain `.query()` before `filter`/`order_by`. And `post.tags().delete()` deletes tags, not links; use `detach`.
14. **`None` into an `Option` setter needs a type.** Builders and states require `None::<Timestamp>`, not bare `None`.
15. **Factory states go before `count()`.** `User::factory().unverified().count(3)` compiles; `.count(3).unverified()` does not.
16. **Mixed-type column lists are tuples, not arrays.** `User::upsert(rows, [User::email], (User::name, User::email_verified_at))`; `replicate().except((A, B))`.
17. **Integer key type must match across models.** The project's `User::id` is `u64`; a `Post.user_id` should also be `u64` (the guides use `i64` throughout, do not mix them on one relationship).
18. **Never hard-code IDs in tests.** Auto-increment sequences keep counting across tests under `refresh_database`; assert against `user.id` / `post.id` returned by the factory, and against values your test set explicitly (fake data changes per run except that `#[laravel::test]` seeds it from the test name).
19. **Eager-load `limit` is per parent.** `User::posts.query(|p| p.limit(3))` gives each user three posts; always add `order_by` for determinism.
20. **`with_count` does not load the relationship.** `post.comments.count()` works but `post.comments.len()` panics, and `load_missing` will still fetch it.
21. **Through relationships are read-only.** Create via the intermediate model.
22. **No soft deletes, accessors, mutators, or global scopes in the model layer.** Build them explicitly: an `Option<Timestamp>` column plus a scope, plain `impl` methods, filtered relationships.
23. **`search` is a feature flag.** `#[model(searchable)]` will not compile until `"search"` is added to `laravel-rust` features in `Cargo.toml`; search queries reject compound conditions, `like`, and `has`.
24. **Model queries have no `select`.** Hydration needs every column. Use `pluck`/`value` for one column, relationship aggregates for computed values, or `db::table` into a `db::FromRow` struct.

---

## 5. Doc references

All paths relative to `/home/felipe/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-0.2.0/docs/`.

**`models.md`**
`#introduction`, `#declaring-models`, `#table-and-column-names`, `#primary-keys`, `#defining-fields`, `#timestamps`, `#enum-columns`, `#json-columns`, `#values-over-several-columns`, `#retrieving-models`, `#filtering-with-typed-columns`, `#aggregates`, `#comparing-with-subqueries`, `#paginating-results`, `#scopes`, `#chunking-and-streaming`, `#ordering-results`, `#comparing-models`, `#route-model-binding`, `#creating-models`, `#fill-structs`, `#fill-structs-outside-a-request`, `#required-columns`, `#creating-related-models-together`, `#building-a-create-in-steps`, `#finding-or-creating-models`, `#inserting-many-rows`, `#upserts`, `#replicating-models`, `#updating-models`, `#updating-only-the-fields-a-request-sends`, `#incrementing-a-column`, `#building-an-update-in-steps`, `#updating-many-rows`, `#reloading-from-the-database`, `#deleting-models`, `#serializing-models`, `#hooks`, `#events`, `#muting-events`, `#which-writes-run-hooks-and-events`, `#testing`.

**`model-relationships.md`**
`#introduction`, `#declaring-relationships`, `#has-one-and-has-many`, `#belongs-to`, `#belongs-to-many`, `#has-one-of-many`, `#has-many-through`, `#filtered-relationships`, `#querying-related-models`, `#filtering-by-related-rows`, `#filtering-by-the-number-of-related-rows`, `#eager-loading`, `#nested-eager-loading`, `#constraining-eager-loads`, `#counting-related-rows`, `#other-aggregate-functions`, `#loading-into-models-you-already-have`, `#reading-loaded-relationships`, `#creating-related-models`, `#attaching-and-syncing-join-rows`, `#defining-join-row-models`, `#accessing-join-row-attributes`, `#querying-join-rows-directly`, `#filtering-by-join-row-columns`, `#writing-join-row-columns`, `#polymorphic-relationships`, `#declaring-polymorphic-relationships`, `#loading-polymorphic-relationships`, `#filtering-polymorphic-relationships`, `#writing-polymorphic-relationships`, `#many-to-many-polymorphic-relationships`, `#serializing-relationships`.

**`factories.md`**
`#introduction`, `#defining-factories`, `#where-factories-live`, `#parents-in-a-definition`, `#factory-states`, `#creating-models-with-factories`, `#overriding-columns`, `#sequences`, `#factory-relationships`, `#has-one-and-has-many`, `#belongs-to`, `#belongs-to-many`, `#recycling-models`, `#after-creating-callbacks`, `#inserting-many-rows`, `#fake-data`, `#unique-values`, `#passwords`, `#repeatable-values`, `#testing-with-factories`.

**`search.md`**
`#introduction`, `#configuration`, `#making-models-searchable`, `#marking-fields`, `#choosing-which-rows-are-searchable`, `#searching`, `#filtering-and-ordering`, `#loading-relationships`, `#pagination`, `#keeping-the-index-in-sync`, `#queueing-syncs`.

**Single lookups:** `schema.md` (`soft_deletes()` column helper, cited only to note that no model-level soft-delete behaviour exists); `authorization.md` (`#[policy] impl PostPolicy` placement alongside the model). Project files read: `src/models/user.rs`, `src/models/mod.rs`, `database/seeders/mod.rs`, `src/app.rs`, `Cargo.toml`, `.agents/skills/database-and-models/SKILL.md`.
