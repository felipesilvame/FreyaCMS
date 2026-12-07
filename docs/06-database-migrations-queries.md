# Database Layer: Connections, Migrations, Schema Builder, Query Builder, Seeding, Pagination & Redis

This document describes how the `portfolio` application talks to its database and to Redis: how connections are configured, how raw SQL and the query builder are written, how schema changes are expressed as forward-only migrations compiled into the binary, how seed data and pagination work, and how Redis is reached. Everything here is drawn from the version-matched framework guides (`laravel-rust` 0.2.0, imported as `laravel::`) and from the files that currently exist in this repository; nothing is inferred from Laravel PHP or other Rust frameworks.

---

## 1. Coming from Laravel PHP

| Laravel PHP | Laravel for Rust (this project) | Notes |
| --- | --- | --- |
| `config/database.php` | `src/config/database.rs`: `#[config::section] fn database(env: &Env) -> Database` | Built from `Database::from_env(env)`, then `add_connection(name, ConnectionConfig)` |
| `DB_CONNECTION`, `DB_HOST`, `DB_DATABASE`, ... | `DB_CONNECTION=postgres` + one `DATABASE_URL` | Driver chosen from the URL scheme (`postgres://`, `mysql://`, `mariadb://`, `sqlite:`) |
| `composer require` a PDO driver | Cargo feature on `laravel-rust`: `database-postgres`, `database-mysql`, `database-sqlite` | **New.** Without a feature `laravel::db` does not exist |
| `DB::select('... ?', [$x])` | `db::query!("... {x}").select().await?` | Captured variables are always bound parameters |
| `DB::insert` / `update` / `delete` / `statement` / `unprepared` | `.insert()`, `.update()`, `.delete()`, `.statement()`, `.unprepared()` on `db::query!` | `update`/`delete` return rows affected |
| `DB::table('users')->where(...)->get()` | `db::table("users").filter(col("x").eq(v)).get::<T>().await?` | Rows decode into `db::FromRow` structs, tuples or scalars |
| `->where('a', '>', 1)->orWhere(...)` | `filter(col("a").gt(1) \| col("b").eq(2))` | `&` = and, `\|` = or, `!` = not |
| `DB::transaction(fn)` | `db::transaction(async \|tx\| { ... Ok(()) }).await?` | Commits on `Ok`, rolls back on `Err`; nested call = savepoint |
| `DB::transaction(fn, 3)` | `db::transaction_with_attempts(3, async \|tx\| { ... })` | Retries only deadlocks / lock timeouts |
| `DB::beginTransaction()` / `commit()` / `rollBack()` | `let mut tx = db::begin().await?; tx.commit().await?; tx.rollback().await?` | Dropping an uncommitted transaction rolls it back |
| `DB::afterCommit(fn)` | `db::after_commit(async move \|\| { ... }).await` | Held in memory only; use a queued job for durability |
| `DB::connection('reporting')` | `db::connection("reporting")?` | Handles are cheap to clone; pool opens on first query |
| `DB::listen(fn)` | `db::listen(\|query\| { ... })` in a `booted` hook | Receives `QueryInfo` (`connection`, `sql`, `elapsed`, `location`, `bindings`) |
| `DB::raw('...')` | `db::raw!("... {var}")` | Variables inside are still bound; `AssertSqlSafe` for verbatim strings |
| `Migration` class with `up()` / `down()` | `pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()>` | **Forward-only.** No `down` |
| `php artisan make:migration` | `laravel make:migration create_posts_table` (or `cargo run -- make:migration ...`) | Same name inference (`create_x_table`, `add_y_to_x_table`) |
| `php artisan migrate` / `migrate:fresh` / `migrate:status` | `laravel migrate`, `laravel migrate:fresh [--seed]`, `laravel migrate:status` | On a server: `./app migrate --force` |
| `php artisan migrate:rollback` / `reset` / `refresh` | **No equivalent** | Undo by writing a new forward migration |
| Migrations autoloaded from `database/migrations` at runtime | `laravel::db::migrations!(fn migrations = "database/migrations")` in `src/app.rs` + `build.rs` rerun hint | **New.** Embedded in the binary at compile time |
| `Schema::create('posts', fn (Blueprint $t) ...)` | `tx.schema().create("posts", \|table\| { ... }).await?` | Each schema op runs when awaited |
| `Schema::table(...)` | `tx.schema().alter("posts", \|table\| { ... }).await?` | |
| `Schema::rename` / `drop` / `dropIfExists` / `hasTable` | `tx.schema().rename(..)`, `.drop(..)`, `.drop_if_exists(..)`, `.has_table(..)` | |
| `Schema::withoutForeignKeyConstraints` | `db::default_connection()?.schema().without_foreign_key_constraints(async \|_\| {..})` | Runs inside a transaction |
| `php artisan schema:dump --prune` | `laravel schema:dump --prune` + `.with_schema(laravel::db::schema!("database/schema"))` | Dump embedded in the binary too |
| `DatabaseSeeder::run()` | `#[seeder(default, without_events)] pub async fn database() -> laravel::Result<()>` | Function name = CLI name |
| `$this->call([RoleSeeder::class])` | `roles().await?` (plain function call) | Each seeder runs at most once per `db:seed` |
| `php artisan db:seed --class=PostSeeder` | `laravel db:seed posts` | |
| `WithoutModelEvents` trait | `#[seeder(without_events)]` | |
| `->paginate(15)` / `simplePaginate` / `cursorPaginate` | `.paginate::<T>(15)`, `.simple_paginate::<T>(15)`, `.cursor_paginate(15)` | Returns `Paginator<T>` / `SimplePaginator` / `CursorPaginator`, all `Serialize` |
| `->withQueryString()` / `->appends()` / `->withPath()` | `.with_query_string()`, `.appends(&filters)`, `.with_path("/admin/users")` | |
| `Redis::get('k')` facade | `laravel::redis::get("k").await?` | Typed returns (`Option<String>`, `isize`, ...) |
| `Redis::connection('x')` | `redis::connection("x")?` with `use laravel::redis::Commands` | |
| `Redis::pipeline` / `Redis::transaction` | `.pipeline(\|pipe\| ..)`, `.transaction(\|tx\| ..)` on a connection | |
| `config/database.php` `redis` array | `Redis::from_env(env)` built in; optional `src/config/redis.rs` for extra connections | This project has no `redis.rs`; defaults are used |
| Eloquent lazy loading | **No equivalent** | Relationships are never lazy-loaded (see `07-models-relationships-factories.md`) |
| Column names as strings everywhere | Typed model columns (`Post::votes.gt(100)`) checked at compile time | **New.** The plain query builder (`col("votes")`) is still string-based |
| PDO | sqlx (`laravel::db::sqlx`) | **New.** Reachable for driver-specific work via `db::default_connection_for::<Postgres>()` |

---

## 2. Drivers and Cargo features

The database layer is built on sqlx. Each driver is compiled in only when its Cargo feature is on:

| Feature | Databases |
| --- | --- |
| `database-postgres` | PostgreSQL |
| `database-mysql` | MySQL and MariaDB |
| `database-sqlite` | SQLite |

This project's `Cargo.toml` enables PostgreSQL, Redis and SQS:

```toml
[dependencies]
laravel-rust = { version = "0.2", features = ["database-postgres", "redis", "sqs"] }
```

Without a database feature, the `laravel::db` module does not exist at all, and the `database` session, cache and queue drivers (which this project uses via `.env`) cannot run. To use SQLite locally, replace `database-postgres` with `database-sqlite` and set:

```ini
DB_CONNECTION=sqlite
DATABASE_URL=sqlite://storage/app/database.sqlite?mode=rwc
```

`mode=rwc` creates the file on first use (the parent directory must exist). `journal_mode`, `synchronous` and `busy_timeout` can be appended to the URL.

---

## 3. Connections and `DATABASE_URL`

### Configuration file

`src/config/database.rs` in this project:

```rust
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

- `Database::from_env(env)` makes the default connection read `DB_CONNECTION`, `DATABASE_URL`, `DB_MAX_CONNECTIONS`, `DB_TIME_PRECISION` and the read/write replica variables.
- `add_connection("postgres", ConnectionConfig::new(url))` registers a named connection with a hard-coded fallback URL.
- `.apply_env(env)` on that connection means every environment variable that is set replaces the setting it names, while unset variables leave the code-configured value in place. In practice `DATABASE_URL` from `.env` wins over the literal in the file.

`.env.example` ships with:

```ini
DB_CONNECTION=postgres
DATABASE_URL=postgres://postgres@127.0.0.1/laravel
```

The driver is chosen from the URL scheme. Use `mariadb://` (not `mysql://`) for MariaDB so the query builder emits MariaDB-compatible SQL.

### Pool settings

- Each connection keeps a pool of up to 10 connections; raise the default with `DB_MAX_CONNECTIONS=20`, or chain `.max_connections(20)` on a `ConnectionConfig`.
- Acquire timeout is 30 seconds; adjust with `.acquire_timeout(5.seconds())`, `.idle_timeout(..)`, `.max_lifetime(..)`.
- Pools open lazily on the first query, so an unreachable database does not stop boot.

### Additional connections

```rust
database.add_connection(
    "reporting",
    ConnectionConfig::new(env.get("REPORTING_DATABASE_URL").unwrap_or_default())
        .max_connections(20),
);
```

Driver-specific options (TLS, sockets, `search_path`) are built from sqlx option builders: `ConnectionConfig::postgres(PgConnectOptions::new().host("db.internal").ssl_mode(PgSslMode::Require)).initialize("SET search_path TO app, public")`, with `ConnectionConfig::mysql`, `::mariadb` and `::sqlite` taking the same shape (`laravel::db::sqlx::postgres::{PgConnectOptions, PgSslMode}`).

### Time precision

Timestamps use microsecond precision by default and are truncated (not rounded) before being sent, so a row written at `laravel::now()` is never in the future. `DB_TIME_PRECISION=0` (or `.time_precision(0)` per connection) stores whole seconds; changing it after migrations have run needs a new migration with `.precision(n).change()`.

### Using several connections

```rust
let reporting = db::connection("reporting")?;

let totals = db::query!(reporting, "SELECT region, SUM(total) FROM sales WHERE month = {month} GROUP BY region")
    .select()
    .await?;
```

`db::default_connection()?` returns the default; `connection.driver()` returns `Driver::Postgres | MySql | MariaDb | Sqlite` for engine-specific SQL. `db::using_connection("tenant_42", async { ... }).await?` changes the default for everything inside the future (raw, builder and model queries; `task::spawn` tasks inherit it, raw Tokio tasks do not). `Inject<DatabaseManager>` offers `add_connection` / `remove_connection` / `connect` at runtime.

### Read / write replicas

`DB_READ_HOSTS=reader-1,reader-2` (hosts or full URLs) and optionally `DB_WRITE_URL` configure replicas for the default connection. `select`, `select_one`, `scalar` and cursors read from a replica; writes, `RETURNING` methods and anything inside a transaction use the writer. Once a request/job/command writes, its later reads stick to the writer (`DB_STICKY=false` disables); `.use_write_connection()` forces one query onto the writer; the `PreventStaleDatabaseReads` middleware extends stickiness across requests in the same session (two seconds by default).

---

## 4. Raw queries and bindings

`db::query!` is the raw-SQL entry point. Rust variables wrapped in braces are bound as parameters, never interpolated:

```rust
use laravel::db;
use laravel::prelude::*;

pub async fn show(Params(id): Params<i64>) -> laravel::Result<String> {
    let user = db::query!("SELECT id, name FROM users WHERE id = {id}")
        .select_one()
        .await?
        .or_abort(404)?;

    let name: String = user.try_get("name")?;

    Ok(name)
}
```

The SQL is not checked against the schema at compile time; a misspelled column fails at runtime.

### Execution methods

| Method | Returns |
| --- | --- |
| `select()` | every row (`Vec<AnyRow>`), read with `try_get("name")` or `try_get(0)` |
| `select_one()` | `Option<AnyRow>` |
| `select_as::<T>()` / `select_one_as::<T>()` | rows mapped with `db::FromRow` (or a single column type such as `i64`) |
| `scalar::<T>()` | `Option<T>` for single-value queries |
| `select_result_sets()` | multiple result sets from a stored procedure |
| `insert()` | result with `.rows_affected()` |
| `update()` / `delete()` | rows affected |
| `insert_returning_id()` | `Option<i64>` (write `RETURNING id` on PostgreSQL/SQLite; omit on MySQL) |
| `insert_returning_as::<T>()`, `update_returning_as`, `delete_returning_as` | first returned row as `Option<T>` |
| `*_returning_all_as::<T>()` | every returned row as `Vec<T>` |
| `statement()` | nothing (for `DROP TABLE` etc.) |
| `unprepared()` | multiple `;`-separated statements, no bindings allowed |
| `each(async \|row\| { .. })` | streams rows one at a time; holds a pool connection |
| `cursor()` / `cursor_as::<T>()` | a `TryStream` of rows |

### Binding rules

- A capture is a name or field path: `{email}`, `{user.id}`, `{form.address.city}`. Compute anything else into a variable first.
- `{...roles}` spreads a `Vec`/array/slice into one parameter per item (`IN ({...roles})`). An empty list returns an error without running.
- `{...users(name, email)}` directly after `VALUES` expands a collection into one `(?, ?)` row per item.
- Parameter limits: 65,535 on PostgreSQL and MySQL, 32,766 on SQLite. Chunk large inserts.
- Literal braces are `{{` and `}}`; captures must sit outside SQL quotes and comments.

### Mapping rows to structs

```rust
#[derive(Debug, db::FromRow)]
struct Subscriber {
    id: i64,
    #[db(rename = "email_address")]
    email: String,
    nickname: Option<String>,
}

let subscribers = db::query!("SELECT id, email_address, nickname FROM subscribers")
    .select_as::<Subscriber>()
    .await?;
```

Extra columns are ignored; a missing column or a NULL into a non-`Option` field is an error. `#[db(json)]` decodes a JSON column into any `Deserialize` type. `#[derive(Newtype)]` wraps a single-field struct so it binds/decodes as its inner value. Implement `db::Decode` for custom conversions.

### Value types

| Need | Type | Storage |
| --- | --- | --- |
| JSON | `#[derive(Serialize, Deserialize, db::Json)]` struct/enum | native JSON on PostgreSQL/MySQL, text on SQLite |
| Fieldless enum as text | `#[derive(Serialize, Deserialize, Enum)]` (Serde rename rules apply) | text |
| UUID / ULID | `laravel::str::Uuid`, `laravel::str::Ulid` | native UUID on PostgreSQL, text elsewhere; ULID always text |
| IP address | `std::net::IpAddr` | text |
| Dates/times | `laravel::time::civil::Date`, `civil::Time`, `civil::DateTime`, `laravel::time::Timestamp` | `DATE`/`TIME`/`TIMESTAMP`/`TIMESTAMPTZ`; text on SQLite |
| Exact decimals | `laravel::numeric::Decimal` (parse from strings) | `NUMERIC`/`DECIMAL`; SQLite fractional values are floating point |

### Error handling

Errors are `laravel::Error`; `?` in a handler yields a 500. Messages include connection, driver and SQL but omit bound values. Classify constraint failures with:

| Helper | Matches |
| --- | --- |
| `db::is_unique_violation(&error)` | unique / primary key violation |
| `db::is_foreign_key_violation(&error)` | foreign key violation |
| `db::is_check_violation(&error)` | `CHECK` violation |
| `db::is_lost_connection(&error)` | dropped connection / failover |

---

## 5. Transactions

```rust
use laravel::db;

let (from, to, amount) = (1_i64, 2_i64, 25_i64);

db::transaction(async |tx| {
    db::query!(tx, "UPDATE accounts SET balance = balance - {amount} WHERE id = {from}")
        .update()
        .await?;

    db::query!(tx, "UPDATE accounts SET balance = balance + {amount} WHERE id = {to}")
        .update()
        .await?;

    Ok(())
})
.await?;
```

Key behaviours:

- Commit on `Ok`, roll back on `Err`. The closure may return a value, which `db::transaction` returns after the commit.
- Every query on that connection inside the closure joins the transaction, even ones that do not go through `tx` (helper functions, model queries, the database session/cache/queue stores, `unique`/`exists` validation rules).
- Nested `db::transaction` creates a savepoint; only the inner writes roll back on failure.
- `db::transaction_with_attempts(3, async |tx| { ... })` retries deadlocks and lock-wait timeouts. The closure must be `Clone` and may borrow but not mutate.
- `db::after_commit(async move || { ... }).await` registers work that runs only after the outermost commit (immediately if no transaction is active). It is lost if the process dies; use a queued job for durability. Jobs dispatched inside a transaction already wait for the commit.
- Manual control: `let mut tx = db::begin().await?; ... tx.commit().await?;`. `tx.begin()` on a transaction creates a savepoint; `savepoint.rollback().await?` undoes it. Dropping an uncommitted transaction rolls it back. Queries that do not go through the handle only join it inside `tx.scope(async |tx| { .. })`.
- Another connection: `db::connection("reporting")?.transaction(async |tx| { .. })`.

Inside a transaction:

- `task::spawn`-ed work cannot query (it could outlive the transaction).
- Writes that must survive a rollback go through `db::default_connection()?.outside_transaction()`.
- On MySQL and SQLite, a query inside an `each` closure fails; `select` first.
- MySQL implicitly commits on DDL (`CREATE TABLE`), so keep schema changes out of transactions.

---

## 6. Query builder

`db::table("name")` starts a builder; `col("name")` builds column expressions; nothing hits the database until an execution method is awaited. A builder is a plain value: clone it, store it, pass it to helpers.

```rust
use laravel::db::{self, col};
use laravel::prelude::*;
use serde::Serialize;

#[derive(db::FromRow, Serialize)]
struct User {
    id: i64,
    name: String,
    email: String,
}

pub async fn index() -> laravel::Result<Json<Vec<User>>> {
    let users: Vec<User> = db::table("users")
        .filter(col("active").eq(true) & col("votes").gt(100))
        .order_by(col("created_at").desc())
        .limit(10)
        .get()
        .await?;

    Ok(Json(users))
}
```

### Retrieval

| Method | Returns |
| --- | --- |
| `get::<T>()` | `Vec<T>` |
| `first::<T>()` | `Option<T>` |
| `find::<T>(id)` | row whose `id` equals `id`, `Option<T>` |
| `sole::<T>()` | exactly one row; 404 if none, 500 if several |
| `value::<T>(column)` | one column of the first row |
| `pluck::<T>(column)` | one column of every row |
| `exists()` | `bool` |
| `count()` | `u64` |
| `min` / `max` / `sum` | `Option<T>` (generic over the decoded type) |
| `avg` | `Option<f64>` |

Rows can decode into tuples matching the selected columns: `.select(["name", "title"]).get::<(String, String)>()`.

### Select

```rust
let users = db::table("users")
    .select(["id", "users.name as author"])
    .add_select(["email"])
    .distinct();

let totals = db::table("orders")
    .select(("user_id", col("total").sum().alias("lifetime_total")))
    .group_by(["user_id"]);
```

Arrays hold one type; use a tuple to mix names and expressions. Never pass untrusted input as a column name without an allowlist.

### Conditions (`filter`)

| Method | SQL |
| --- | --- |
| `eq`, `ne` | `=`, `<>` |
| `lt`, `le`, `gt`, `ge` | `<`, `<=`, `>`, `>=` |
| `like` | `like` (`ilike` on PostgreSQL) |
| `starts_with`, `ends_with`, `contains` | `like` with `%`/`_` escaped |
| `like_case_sensitive` | `like` (`glob` on SQLite) |
| `is_in`, `is_not_in` | `in (...)`, `not in (...)` (accepts arrays, `Vec`, slices, or a subquery) |
| `is_null`, `is_not_null` | `is null`, `is not null` |
| `between(a, b)` | inclusive range; bounds may be columns |
| `is_distinct_from` | treats `NULL` as a value |
| `date()`, `time()`, `year()`, `month()`, `day()` | component extraction before comparing |
| `is_past()`, `is_future()`, `is_today()`, `is_before_today()`, `is_after_today()` | compared against `laravel::now()` in UTC |
| `json_contains`, `json_has_key`, `json_length` | JSON helpers; `col("options->theme")` reads inside a JSON column |

Combine with `&`, `|`, `!`. Each `filter` call is wrapped in its own parentheses, so an `|` in one call never bypasses another call. `filter` skips `None`; `db::any(conditions)` and `db::all(conditions)` combine lists (`db::any` of nothing matches no rows).

```rust
let posts = db::table("posts")
    .filter(col("published").eq(true))
    .filter(col("status").eq("featured") | (col("votes").ge(50) & col("created_at").gt(since)));
```

Subqueries: pass a builder to `is_in`, compare against a scalar subquery (`col("total").eq(largest)`), use `db::expr(subquery).eq("Pro")` for the left side, `subquery.alias("posts_count")` inside `select`/`add_select`, `subquery.desc()` in `order_by`, and `db::exists(subquery)`.

Full-text search (PostgreSQL, MySQL, MariaDB) is `db::search(["title", "body"], terms)`, used in both `filter` and `order_by`; it needs a `table.full_text([...])` index on the same columns. Vector similarity (`similar_to`, `db::vector`, `cosine_distance`) is available on PostgreSQL with pgvector and MariaDB 11.7+.

### Ordering, grouping, limits

```rust
db::table("users").order_by(col("created_at").desc()).order_by("name");
db::table("logins").latest("created_at").limit(10);
db::table("tickets").in_order_of("status", ["escalated", "open", "pending"]).order_by("id");
db::table("quotes").order_by(db::random());
db::table("users").order_by("id").for_page(3, 15); // limit 15 offset 30

let busy_days = db::table("orders")
    .select((col("created_at").date().alias("day"), col("*").count().alias("orders")))
    .group_by([col("created_at").date()])
    .having(col("*").count().gt(100));
```

`unordered()` strips existing `order_by` clauses. Repeat the aggregate in `having` instead of referencing its alias (PostgreSQL rejects aliases there).

### Conditional clauses and reusable scopes

```rust
let users = db::table("users")
    .when(only_verified, |query| query.filter(!col("email_verified_at").is_null()))
    .when_some(per_page, |query, per_page| query.limit(per_page));

fn published(query: db::Builder) -> db::Builder {
    query.filter(col("published").eq(true) & !col("published_at").is_null())
}
```

### Joins and unions

```rust
let lines = db::table("orders as o")
    .join("users as u", col("u.id").eq(col("o.user_id")))
    .left_join("refunds as r", col("r.order_id").eq(col("o.id")) & col("r.status").eq("approved"))
    .select(["o.id", "u.email", "r.amount as refunded"]);

let users = db::union([no_first_name, no_last_name]).order_by("id");
```

`right_join` and `cross_join` also exist. `db::sub(query, alias)` joins a subquery or, passed to `db::table`, queries a derived table. `db::union_all` keeps duplicates; queries in a union must select the same number of columns, and unions of model queries return models.

### Raw expressions

```rust
let ranked = db::table("players")
    .select(["name"])
    .add_select([db::raw!("rank() over (order by score desc)").alias("position")])
    .filter(db::raw!("score * {multiplier} > {minimum}"))
    .filter(db::raw!("season in ({...seasons})"))
    .order_by(db::raw!("score * {multiplier}").desc());
```

`db::raw!` binds captures exactly like `db::query!`. For SQL assembled at runtime, wrap a verified string in `laravel::db::sqlx::AssertSqlSafe` (it is embedded verbatim).

### Inserts, upserts, updates, deletes

```rust
use laravel::db::{self, col, values};

db::table("users")
    .insert(values! { name: "Taylor", email: "taylor@example.com", votes: 0 })
    .await?;

db::table("users")
    .insert([values! { name: "Taylor", votes: 0 }, values! { name: "Abigail", votes: 3 }])
    .await?;

let id = db::table("users").insert_get_id(values! { name: "Taylor" }, "id").await?;

db::table("flights")
    .upsert(
        [values! { departure: "Oakland", destination: "San Diego", price: 99 }],
        ["departure", "destination"],
        ["price"],
    )
    .await?;

db::table("page_views")
    .upsert(
        values! { path: "/", views: 1 },
        ["path"],
        values! { views: col("page_views.views") + db::excluded("views") },
    )
    .await?;

db::table("users")
    .filter(col("id").eq(1))
    .update(values! { votes: col("votes") + 1, name: "Taylor" })
    .await?;

db::table("users").filter(col("id").eq(1)).increment("votes", 5).await?;
db::table("users").filter(col("id").eq(1)).update(values! { "options->theme": "dark" }).await?;
db::table("users").filter(col("votes").lt(10)).delete().await?;
db::table("sessions").truncate().await?;
```

Also available: `insert_or_ignore(rows)` (may hide errors beyond duplicates on MySQL), `insert_using(columns, subquery)`, `update_or_insert(lookup, values)` (check-then-write, so it can race; prefer `upsert`), `decrement`.

- `values!` keys are `column: value`; quote keys that are not Rust identifiers.
- On PostgreSQL/SQLite the upsert's identifying columns need a unique index; MySQL/MariaDB ignore the list and use every unique index.
- Table-level `update`/`delete` cannot carry joins, `having`, unions, ordering or limits; constrain with `col("id").is_in(subquery)` instead. Model queries wrap this for you.
- `truncate` refuses to run on a filtered query. On PostgreSQL it also truncates referencing tables.
- For model tables prefer `create!`, `insert`, `upsert` on the model so columns are checked and timestamps managed.

### Chunking, connections, locking, debugging

- `chunk_by_id::<T>(100, "id")` returns a `TryStream` of pages keyed on an integer column (safe to modify matched rows while iterating); `lazy_by_id` yields one row at a time; `chunk(size)` uses limit/offset and needs `order_by`; `cursor` streams one query and holds its connection.
- `.connection("reporting")` runs a builder query on another connection. Inside `db::transaction` every builder call on that connection joins the transaction.
- `lock_for_update()` and `shared_lock()` inside a transaction take row locks (`skip_locked()`, `no_wait()` tune waiting); locking queries always run on the writer. SQLite has no row locks (retry with `transaction_with_attempts`).
- `to_sql()?` returns the SQL without running it: `sql.text()` is `select * from "users" where "votes" > $1` on PostgreSQL.

---

## 7. Schema builder

Schema operations hang off `tx.schema()` inside a migration (or `connection.schema()` elsewhere). Each operation runs when awaited, so call `tx.schema()` once per statement.

```rust
use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("posts", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("title");
            table.string("slug").unique();
            table.text("body").nullable();
            table.timestamp("published_at").nullable();
            table.timestamps();

            table.index(["user_id", "published_at"]);
        })
        .await
}
```

### Table operations

| Call | Effect |
| --- | --- |
| `.create(name, \|table\| ..)` | `CREATE TABLE` |
| `.alter(name, \|table\| ..)` | add columns, `rename_column`, `drop_column`, change columns, manage indexes |
| `.rename(from, to)` | rename (indexes and foreign keys keep their old names) |
| `.drop(name)` / `.drop_if_exists(name)` | drop; `drop` errors if missing |
| `.has_table`, `.has_column`, `.has_columns`, `.has_index`, `.has_unique`, `.has_view`, `.tables()`, `.columns(table)`, `.indexes(table)`, `.foreign_keys(table)` | inspection |
| `.to_sql()` instead of `.await` | print the DDL without running it |
| `table.temporary()`, `.engine(..)`, `.charset(..)`, `.collation(..)`, `.comment(..)` | table options (mostly MySQL/MariaDB) |

SQLite rebuilds the table automatically for alterations it cannot do in place.

### Column types

| Method | Column | Rust type |
| --- | --- | --- |
| `id()` | auto-increment big integer PK named `id` | `i64` |
| `increments`, `big_increments`, `medium_increments`, `small_increments`, `tiny_increments` | auto-increment PK of that size | integer |
| `integer`, `big_integer`, `medium_integer`, `small_integer`, `tiny_integer` | integer | `i64` or smaller |
| `float`, `double` | floating point | `f64` |
| `decimal(name, total, places)` | exact decimal | `laravel::numeric::Decimal` |
| `boolean` | boolean | `bool` |
| `char`, `string` | up to 255 chars (`.length(n)`) | `String` |
| `tiny_text`, `text`, `medium_text`, `long_text` | long text (sizes matter only on MySQL/MariaDB) | `String` |
| `enumeration(name, [..])` | text restricted to values | `String` |
| `set(name, values)` | MySQL/MariaDB set | `String` |
| `json`, `jsonb` | JSON document (`jsonb` only differs on PostgreSQL) | `serde_json::Value` or `db::Json<T>` |
| `date`, `time`, `time_tz` | calendar date / time of day | `civil::Date`, `civil::Time` |
| `date_time` | wall-clock datetime without zone | `civil::DateTime` |
| `timestamp` | instant in UTC | `laravel::time::Timestamp` |
| `timestamps()` | nullable `created_at` + `updated_at` | `Timestamp` |
| `soft_deletes()` | nullable `deleted_at` | `Option<Timestamp>` |
| `year` | year | `i32` |
| `binary` | bytes | `Vec<u8>` |
| `uuid`, `ulid` | identifiers | `laravel::str::Uuid`, `laravel::str::Ulid` |
| `foreign_id`, `foreign_uuid`, `foreign_ulid` | key column ready for a FK | `i64`, `Uuid`, `Ulid` |
| `ip_address`, `mac_address` | network addresses as text | `std::net::IpAddr`, `String` |
| `geometry`, `geography` | spatial (PostGIS on PostgreSQL) | — |
| `vector(name, dimensions)` | embedding | `laravel::db::Vector` |
| `morphs`, `uuid_morphs`, `ulid_morphs` (+ `nullable_` forms) | `{name}_type` + `{name}_id` with index | — |
| `remember_token()` | nullable 100-char `remember_token` | `Option<String>` |

A `.nullable()` column maps to `Option<T>` in Rust.

### Column modifiers

| Modifier | Effect |
| --- | --- |
| `.nullable()` | allow NULL (columns are NOT NULL by default) |
| `.default(value)` | literal default (escaped) or `db::raw!(..)` (verbatim) |
| `.use_current()` | default to current time |
| `.use_current_on_update()` | MySQL/MariaDB: refresh on row change |
| `.stored_as(expr)` / `.virtual_as(expr)` | generated columns built with `col(..)` (`virtual_as` needs PostgreSQL 18+) |
| `.unsigned()` | MySQL/MariaDB unsigned |
| `.auto_increment()` | auto-increment, also makes it the PK |
| `.starting_value(1000)` | first auto-increment value (not SQLite) |
| `.length(n)` | string/char/binary length |
| `.precision(n)` | fractional seconds for time columns, or float bits |
| `.comment(text)` | column comment (PostgreSQL/MySQL/MariaDB) |
| `.charset(..)`, `.collation(..)` | MySQL/MariaDB text settings |
| `.after(col)`, `.first()`, `.invisible()` | MySQL/MariaDB placement and visibility |
| `.instant()`, `.lock(Lock::None)` | MySQL/MariaDB online DDL options |
| `.primary()`, `.unique()`, `.index()`, `.full_text()`, `.spatial_index()` | inline index |
| `.change()` | redefine an existing column (include every modifier it should keep) |
| `.using(db::raw!(..))` | explicit cast when changing a type on PostgreSQL |

Inside `alter`, `table.string("name").length(100).nullable().change()` redefines a column, `rename_column("bio", "about")` renames one, and `drop_column(["legacy_flags", "legacy_notes"])` drops one or several. `drop_timestamps`, `drop_soft_deletes`, `drop_remember_token` and `drop_morphs` remove the helper-created columns.

### Indexes

| Method | Index |
| --- | --- |
| `primary(columns)` | primary key |
| `unique(columns)` | unique |
| `index(columns)` | plain |
| `full_text(columns)` | full-text for `db::search` (PostgreSQL/MySQL/MariaDB) |
| `spatial_index(columns)` | spatial (not SQLite) |
| `vector_index(column)` | cosine-distance vector index |

Names follow `{table}_{columns}_{kind}` (`users_email_unique`); override with `.name(..)`, choose an algorithm with `.algorithm("gin")`, set full-text language with `.language("simple")`. PostgreSQL `.online()` emits `CREATE INDEX CONCURRENTLY` and must run in a non-transactional migration.

Drop with `drop_unique(["email"])`, `drop_index("users_team_id_created_at_index")`, `rename_index(old, new)`, plus `drop_full_text`, `drop_spatial_index`, `drop_vector_index`, `drop_primary()`.

### Foreign keys

```rust
table.foreign_id("user_id").constrained().cascade_on_delete();
table.foreign_id("author_id").nullable().references("users").null_on_delete();
table.foreign_uuid("team_uuid").references("teams").column("uuid");
table.foreign(["order_number"]).references("orders", ["number"]).cascade_on_update();
```

`constrained()` infers `users.id` from `user_id`. Chain `.nullable()` and other column modifiers before `constrained`/`references`. Actions: `cascade_on_delete/update`, `restrict_on_*`, `null_on_*`, `no_action_on_*`. Names follow `{table}_{columns}_foreign`. Drop with `drop_foreign(name_or_columns)` or `drop_constrained_foreign_id("author_id")` (constraint and column together).

To disable FK checks around truncation or seeding, call `db::default_connection()?.schema().without_foreign_key_constraints(async |_| { db::table("posts").truncate().await?; db::table("users").truncate().await }).await?`. It runs the callback in a transaction and restores the checks afterwards, even on error. On PostgreSQL this only defers constraints created with `.deferrable()`; SQLite verifies every reference at commit.

Check constraints use the condition API: `table.check("products_price_check", col("price").ge(0))`; remove with `table.drop_check(name)`.

---

## 8. Migrations

### Structure and naming

A migration is one `.rs` file in `database/migrations/` exposing a single `pub async fn migrate`. The filename (without `.rs`) is the identity recorded in the `migrations` table; files run in name order, so they begin with a UTC timestamp (or the `0001_01_01_...` prefix used by the starter files).

```shell
laravel make:migration create_posts_table
laravel make:migration add_slug_to_posts_table
laravel make:migration tidy_things --table=posts
```

`make:migration` infers the table and operation from the name: `create_posts_table`/`create_posts` scaffolds `create("posts", ..)` with `id` and timestamps; `add_slug_to_posts_table` scaffolds `alter("posts", ..)` (table taken after the last `_to_`, `_from_` or `_in_`). Use `--create=posts` or `--table=posts` to be explicit; otherwise the file starts empty.

### Transactions vs `&AnyConnection`

Default signature:

```rust
use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> { .. }
```

The migration and its `migrations` row are committed together. On PostgreSQL and SQLite a failure rolls back cleanly; fix and re-run. Raw queries (`tx.query(sql).statement()`, `db::query!`) and `config()`/container services are available inside.

Opt out of the transaction when a statement cannot run inside one (PostgreSQL `CREATE INDEX CONCURRENTLY`, batched backfills):

```rust
use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    // A failed concurrent build leaves an invalid index behind, so drop it before trying again.
    db.query("DROP INDEX CONCURRENTLY IF EXISTS posts_slug_index").statement().await?;

    db.schema()
        .alter("posts", |table| {
            table.index("slug").online();
        })
        .await?;

    Ok(())
}
```

Each statement commits immediately and the migration is recorded only when `migrate` returns `Ok`. A partial failure re-runs the file from the top, so write such migrations idempotently (`IF EXISTS`).

### MySQL / MariaDB DDL caveat

MySQL and MariaDB implicitly commit on every DDL statement, so a failing migration there can leave earlier statements applied. Keep each table change in its own migration file if MySQL is a target. (This project targets PostgreSQL.)

### Engine-specific SQL

The schema builder is portable; raw SQL is sent as written. When a migration needs engine-specific SQL (a PostgreSQL partial index, for example), `match tx.driver() { Driver::Postgres | Driver::Sqlite => .., Driver::MySql | Driver::MariaDb => .. }` and run the chosen string with `tx.query(sql).statement().await?` (`use laravel::db::{AnyTransaction, Driver}`).

### Framework tables

Instead of copying a driver's schema, a migration can consist of a single macro call:

| Macro | Creates |
| --- | --- |
| `laravel::cache::tables!()` | `cache`, `cache_locks` |
| `laravel::feature::table!()` | `features` |
| `laravel::queue::tables!()` | `jobs`, `failed_jobs`, `job_batches`, `job_batch_jobs` |
| `laravel::session::table!()` | `sessions` |
| `laravel::workflow::tables!()` | five `workflow_*` tables |

Each macro defines `migrate` and runs in a transaction. To change one of those tables later, write a new migration (the macro migration has already run).

### Running

```shell
laravel migrate                      # pending migrations, creates `migrations` table on first run
laravel migrate:status               # list with batch numbers
laravel migrate:fresh                # drop everything, run all from scratch
laravel migrate:fresh --seed         # then run the default seeder
laravel migrate:fresh --seeder=posts
laravel migrate --database reporting # another connection (also becomes default while running)
./app migrate --force                # production: compiled binary, no prompt
```

- On PostgreSQL/MySQL/MariaDB, `migrate` and `migrate:fresh` offer to create a missing database (`--force` skips the prompt; the DB user needs create permission).
- `migrate:status` shows `ran`, `pending`, `pending, out of order` (older timestamp than something already run; still executes) and `ran, not registered` (recorded but file renamed/deleted).
- `migrate:fresh` drops every table and view, including ones not created by migrations; on PostgreSQL also functions, custom types, domains and sequences on the search path (extensions survive). Never point it at a shared database.
- `migrate` and `migrate:fresh` prompt when `APP_ENV` is `production` or unset. `migrate` takes no distributed lock: run it from one server or one deploy step.

### Registration and compile-time embedding

```rust
// src/app.rs
laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        // ...
}
```

```rust
// build.rs
fn main() {
    println!("cargo::rerun-if-changed=database/migrations");
    println!("cargo::rerun-if-changed=database/schema");
}
```

`migrations!` reads the directory at compile time and embeds every `.rs` file directly inside it (no subdirectories). Cargo notices edits to an existing file by itself, but not new or deleted files; `build.rs` makes it watch the directory. Moving the directory means updating both `src/app.rs` and `build.rs`. Packages register theirs with `app.migrations().add(migrations())` in a service provider.

### Schema dumps (squashing)

```shell
laravel schema:dump            # writes database/schema/postgres-schema.sql
laravel schema:dump --prune    # and deletes the .rs migrations (package ones untouched)
laravel migrate:fresh --schema-path=database/schema/archive-schema.sql
```

The dump holds the schema plus the `migrations` rows (`--without-migration-data` omits them; `--path` relocates the file). A database with no recorded migrations loads the dump first, then runs the migrations added since. `--schema-only` loads only the dump. `laravel::db::schema!("database/schema")` embeds the dump in the binary; otherwise `database/schema/<connection>-schema.sql` is read from disk. Dumping/loading requires the database CLI (`pg_dump`/`psql`, `mysqldump`/`mysql`, `sqlite3`) on that machine, except in-memory SQLite tests. Commit the schema files.

---

## 9. Seeders and `db:seed`

A seeder is an `async fn` with no parameters returning `laravel::Result<()>`, annotated `#[seeder]`. The function name is the CLI name. `database/seeders/mod.rs` is mounted in `src/lib.rs` as `pub mod seeders` via `#[path = "../database/seeders/mod.rs"]`, and every `#[seeder]` compiled into the crate is discovered automatically.

```rust
// database/seeders/roles.rs
use laravel::db::seeder;
use laravel::model::row;

use crate::models::Role;

#[seeder]
pub async fn roles() -> laravel::Result<()> {
    let roles = ["admin", "editor", "viewer"].map(|name| row!(Role { name }));

    Role::upsert(roles, [Role::name], [Role::name]).await?;

    Ok(())
}
```

Composition is plain function calls (`roles().await?; posts().await?;` inside the default `database` seeder); each seeder runs at most once per `db:seed`, so a seeder can call the ones it depends on (`super::posts().await?`) without duplicating rows. New seeder files are declared as `mod x;` plus `pub use x::x;` in `database/seeders/mod.rs`. `without_events` mutes model events (not model hooks) for that seeder and the ones it calls. Factories (`User::factory().count(10).has(User::posts, Post::factory().count(5)).create()`) and bulk `insert` are available. Seeders run in the application context, so `config()`, `laravel::resolve`, and models all work.

```shell
laravel db:seed                   # default seeder
laravel db:seed posts             # one seeder
laravel db:seed --database=reporting
./app db:seed roles --force       # production without prompt
```

Each `db:seed` run is wrapped in one transaction (rolled back entirely on failure; MySQL/MariaDB `TRUNCATE` still commits implicitly). Running the default seeder twice fails on the users `email` unique index; use `migrate:fresh --seed` locally, or make production seeders idempotent with `first_or_create`, `update_or_create` or `upsert`. Reference data the app needs before serving requests belongs in a migration, not a seeder.

In tests, `app.seed(seeders::posts).await` runs a seeder inside the test's transaction; `.seed_once(crate::seeders::roles)` on the testing builder seeds each test database copy once after migrations.

---

## 10. Pagination

```rust
use laravel::db;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde::Serialize;

#[derive(db::FromRow, Serialize)]
pub struct Subscriber {
    id: i64,
    email: String,
}

pub async fn index() -> laravel::Result<Json<Paginator<Subscriber>>> {
    let subscribers = db::table("subscribers")
        .order_by("email")
        .paginate::<Subscriber>(15)
        .await?;

    Ok(Json(subscribers))
}
```

| Call | Returns | Queries | Links |
| --- | --- | --- | --- |
| `paginate(n)` | `Paginator<T>` | rows + a `COUNT` | numbered pages, `total`, `last_page` |
| `simple_paginate(n)` | `SimplePaginator<T>` | rows only | previous / next |
| `cursor_paginate(n)` | `CursorPaginator<T>` | rows (`n + 1`) keyed on last row's ordered values | previous / next via opaque `cursor` param |

The page comes from the request's `page` query parameter (or `cursor`); override with `.page(Some(n))` / `.cursor(..)` before awaiting, or read it with `pagination::current_page()` and build `Paginator::new(items, total, per_page, page)` by hand.

Deterministic order matters: always give an explicit `order_by`. For cursor pagination, order by a combination that uniquely identifies rows (timestamp then primary key), the ordered columns must be non-nullable, and `db::table` queries must select them. Model queries with no `order_by` default to the primary key.

```rust
let posts = Post::query()
    .order_by(Post::created_at.desc())
    .order_by(Post::id.desc())
    .cursor_paginate(15)
    .await?;
```

Model queries paginate without a type parameter; `.map(|post| PostSummary { .. })` transforms the current page's items.

Common methods on every paginator: `items()`, `into_items()`, `per_page()`, `has_more_pages()`, `previous_page_url()`, `next_page_url()`, `map(f)`, `with_query_string()`, `appends(query)`, `with_path(path)`. Offset paginators add `current_page()` and `url(page)`; `Paginator` adds `total()`, `last_page()`, `on_each_side(n)`; `CursorPaginator` adds `previous_cursor()`, `next_cursor()`, `on_first_page()`.

URLs default to the current path plus `page` only; `with_query_string()` keeps everything, `appends(&filters)` keeps a serializable subset (pairs well with `#[laravel::query]` structs), `with_path` rebases. Multiple lists on one page use `.page_name("users")` / `.cursor_name(..)` before awaiting.

Paginators implement `Serialize` with items under `data` plus metadata (`current_page`, `from`, `to`, `total`, `last_page`, `links[]`, `next_page_url`, ...). `SimplePaginator` omits `total`, `last_page`, `links`; `CursorPaginator` serializes `data`, `path`, `per_page`, `next_cursor`, `next_page_url`, `prev_cursor`, `prev_page_url`. For Inertia infinite scroll, pass `inertia::scroll_with(async || Post::query()...cursor_paginate(15).await)` as a prop.

---

## 11. Redis

Enabled by the `redis` Cargo feature (on in this project). Without it `laravel::redis` does not compile and the Redis cache/session/queue drivers are unavailable.

Configuration comes from `Redis::from_env`, which defines two connections:

| Connection | URL | Database |
| --- | --- | --- |
| `default` | `REDIS_URL` (default `redis://127.0.0.1:6379`) | `REDIS_DB` (0) |
| `cache` | `REDIS_URL` | `REDIS_CACHE_DB` (1) |

`.env.example` sets all three. A database in the URL itself applies to both connections. `rediss://` is TLS, `redis+unix:///run/redis.sock` a socket; percent-encode special characters in passwords. Connect timeout 1 s, response timeout 5 s (`.response_timeout(10.seconds())` on `ConnectionConfig`). Keys have no application prefix, so separate environments sharing a server must use different `REDIS_DB`/`REDIS_CACHE_DB` values.

Extra connections need a `src/config/redis.rs` (this project has none) with `#[config::section] fn redis(env: &Env) -> Redis`, starting from `Redis::from_env(env)` and calling `redis.add_connection("reports", ConnectionConfig::new("redis://reports.internal:6379").database(2))`, plus `mod redis;` in `src/config/mod.rs` (`laravel::config::redis::{ConnectionConfig, Redis}`). Clusters: `ConnectionConfig::cluster([..seed urls..])` (database 0 only, no Pub/Sub or blocking commands).

### Commands

```rust
use laravel::prelude::*;
use laravel::redis;

pub async fn view(Params(id): Params<i64>) -> laravel::Result<Json<isize>> {
    let views = redis::incr(format!("post:{id}:views"), 1).await?;

    Ok(Json(views))
}

redis::set("name", "Taylor").await?;
let name = redis::get("name").await?;          // Option<String>
let names = redis::lrange("names", 5, 10).await?; // Vec<String>
redis::expire("name", 5.minutes()).await?;
```

Top-level helpers on the default connection: strings/keys (`get`, `set`, `set_ex`, `set_nx`, `del`, `exists`, `expire`, `ttl`, `incr`, `decr`), hashes (`hget`, `hset`, `hdel`, `hgetall`), lists (`lpush`, `rpush`, `lpop`, `rpop`, `lrange`, `llen`), sets (`sadd`, `srem`, `smembers`, `sismember`), sorted sets (`zadd`, `zrem`, `zrange`, `zscore`). Missing keys yield `None`/empty, not errors. Values are strings: serialize structs yourself (e.g. `serde_json::to_string`).

For any other command, import `laravel::redis::Commands` and call it on a connection handle: `let mut redis = redis::default_connection()?; redis.mget(&["user:1:name", "user:2:name"]).await?`, `redis::connection("reports")?.hset("report:42", "status", "done").await?`, or build it by hand with `let info: String = redis.command("CLIENT").arg("INFO").await?`. `client::AsyncCommands` decodes into other types (e.g. `Option<Vec<u8>>`). Lookups are cheap; do not store handles on structs. The connection opens on the first command.

### Pipelines, transactions, Lua

```rust
let () = redis::default_connection()?
    .pipeline(|pipe| {
        for id in 1..=1000 {
            pipe.set(format!("post:{id}:views"), 0).ignore();
        }
    })
    .await?;

let (user_visits, total_visits): (i64, i64) = redis::default_connection()?
    .transaction(|tx| {
        tx.incr("user_visits", 1).incr("total_visits", 1);
    })
    .await?;
```

`pipeline` batches commands into one round trip (other clients may interleave); `transaction` is a `MULTI`/`EXEC` block returning a tuple of results, so one command cannot read another's result. For conditional logic use `.eval(lua_script).key("k1").arg(v)` (`KEYS`/`ARGV` in Lua), which runs atomically on the server.

### Pub/Sub, blocking commands, reconnects

- `connection.publish("orders", OrderShipped { id: 42 }).await?` sends any `Serialize` value (structs as JSON).
- `connection.subscribe("orders").await?` returns a stream of `Message` (`channel()`, `pattern()`, `body()`, `text()`, `json::<T>()`); `psubscribe("users.*")` for patterns. Run subscribers in a console command. Reconnects for up to 30 s; messages during a disconnect are lost (use a queue for guarantees).
- Blocking commands (`BLPOP`, `WATCH`) must go on `connection.dedicated().await?`, a standalone connection with no response timeout that does not auto-reconnect.
- On a lost connection the next command reconnects; in-flight reads retry once, writes return an error. Idle connections get a `PING` after five quiet seconds.
- Runtime connections: `redis::manager().add_connection(..)` / `remove_connection(..)`, or `app.resolve::<RedisManager>().await?` in a `booted` hook.

---

## 12. Where it lives in this project

### `database/migrations/0001_01_01_000000_create_users_table.rs`

Hand-written `users` and `sessions` tables in one transactional migration (`pub async fn migrate(tx: &mut AnyTransaction<'_>)`, two `tx.schema().create(..)` calls, two statements, one transaction):

- `users`: `id()`, `string("name")`, `string("email").unique()`, `timestamp("email_verified_at").nullable()`, `string("password")`, `remember_token()`, `timestamps()`.
- `sessions`: `string("id").primary()`, `big_integer("user_id").nullable().index()`, `string("ip_address").length(45).nullable()`, `text("user_agent").nullable()`, `long_text("payload")`, `timestamp("last_activity").index()`.

`sessions` is written out rather than using `laravel::session::table!()`; it backs `SESSION_DRIVER=database` / `SESSION_TABLE=sessions` from `.env.example`. The `User` model in `src/models/` maps onto `users` (`Option<Timestamp>` for `email_verified_at`, `Option<RememberToken>` for `remember_token`).

### `database/migrations/0001_01_01_000001_create_cache_table.rs`

```rust
laravel::cache::tables!();
```

Creates `cache` and `cache_locks` for `CACHE_STORE=database` (`DB_CACHE_TABLE=cache`, `DB_CACHE_LOCK_TABLE=cache_locks`).

### `database/migrations/0001_01_01_000002_create_jobs_table.rs`

```rust
laravel::queue::tables!();
```

Creates `jobs`, `failed_jobs`, `job_batches`, `job_batch_jobs` for `QUEUE_CONNECTION=database` (`DB_QUEUE_TABLE=jobs`, `DB_QUEUE_FAILED_TABLE=failed_jobs`).

### `database/seeders/mod.rs`

```rust
use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    // User::factory().count(10).create().await?;

    create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
    })
    .await?;

    Ok(())
}
```

One default seeder creating a single test user through the `User` factory with fixed name/email. It is not idempotent (unique `email`), so re-seed with `migrate:fresh --seed`.

### Wiring

- `src/app.rs`: `laravel::db::migrations!(fn migrations = "database/migrations");` and `.with_migrations(migrations()).with_schema(laravel::db::schema!("database/schema"))`.
- `build.rs`: `rerun-if-changed` for `database/migrations` and `database/schema`.
- `src/lib.rs`: `#[path = "../database/seeders/mod.rs"] pub mod seeders;`.
- `src/config/database.rs`: the `database` config section shown in section 3; `src/config/mod.rs` declares `mod database;` (no `redis.rs`, so Redis uses `from_env` defaults).
- `src/testing.rs`: `.refresh_database()` on the test builder, so tests run against numbered copies of the `DATABASE_URL` database built from these migrations and roll back per test.
- `Cargo.toml`: `features = ["database-postgres", "redis", "sqs"]`.
- `database/schema/` does not exist yet; it appears after the first `laravel schema:dump`.

---

## 13. Footguns & gotchas for a PHP developer

1. **Migrations are forward-only.** There is no `down()`, no `migrate:rollback`, `migrate:reset` or `migrate:refresh`. Undo a change by writing a new migration that drops/alters what the previous one did.
2. **Never edit or rename a migration that has run in a shared or production database.** Identity is the filename; an edited file does not re-run and a renamed file runs again. Before launch, editing and running `laravel migrate:fresh` locally is fine.
3. **New migration files need a rebuild.** Migrations are embedded at compile time by `migrations!`. `build.rs` tells Cargo to watch the directory, so `cargo run -- migrate` after adding a file works; if you ever see a migration "missing", check `build.rs` still names the directory and rebuild.
4. **`migrate:fresh` is destructive beyond your migrations.** It drops every table and view in the database (and PostgreSQL functions, types, sequences on the search path). Use a dedicated local database.
5. **Test rollbacks do not reset sequences.** Each test runs in an uncommitted transaction; auto-increment IDs keep climbing across tests. Assert on the IDs your code returns, never on literal `1`.
6. **Create tables in migrations, not in tests or seeders**, especially on MySQL where DDL commits the surrounding transaction.
7. **Raw `db::query!` SQL is not translated between engines** and not checked at compile time. The schema builder and query builder are portable; raw SQL is sent as written. Branch on `tx.driver()` when needed.
8. **`db::query!` captures are names and field paths only.** `{user.id}` works; `{user.id()}` does not. Compute into a variable first. Use `{...list}` for `IN` lists and `{...rows(a, b)}` for bulk `VALUES`.
9. **`insert_returning_id` differs by engine:** write `RETURNING id` on PostgreSQL/SQLite, omit it on MySQL/MariaDB. MySQL has no `RETURNING` at all.
10. **No lazy anything.** Pools open on first query, relationships are never lazy-loaded, and nothing runs until a builder method is awaited. Forgetting `.await` on a query is a silent no-op warning, not a request.
11. **`filter` calls are AND-ed and each is parenthesised.** An `|` inside one `filter` cannot escape another `filter`. `db::any([])` matches nothing; `db::all([])` matches everything; empty `is_in` matches nothing.
12. **Table-level `update`/`delete` cannot have joins, ordering or limits.** Use `col("id").is_in(subquery)`. Model queries handle this for you.
13. **`update_or_insert` races; `upsert` does not.** On PostgreSQL/SQLite the upsert's identifying columns need a unique index.
14. **Always `order_by` before paginating**, and for `cursor_paginate` order by non-nullable columns ending in a unique tie-breaker (`id`). `db::table` cursor queries must select the ordered columns.
15. **Pagination URLs drop the rest of the query string by default.** Call `.with_query_string()` or `.appends(&filters)` or search/sort filters vanish on page 2.
16. **`.change()` replaces the whole column definition.** Omitting `.nullable()` makes a nullable column `NOT NULL`.
17. **Renaming a table does not rename its indexes or foreign keys.** Later `drop_foreign`/`drop_index` calls must use the original names (`posts_user_id_foreign`).
18. **Transactions and spawned tasks don't mix.** A `task::spawn` inside `db::transaction` fails on query. `db::after_commit` is in-memory only; queued jobs dispatched inside the transaction already wait for the commit.
19. **`transaction_with_attempts` re-runs your closure.** Keep non-idempotent side effects (emails) out; it must be `Clone` and cannot mutate captured variables.
20. **Default seeder is not re-runnable.** `test@example.com` has a unique index. Local: `migrate:fresh --seed`. Production seeders: `upsert`/`first_or_create`.
21. **Redis keys have no prefix.** Shared servers across environments need distinct `REDIS_DB`/`REDIS_CACHE_DB`. A database number in `REDIS_URL` overrides both.
22. **Blocking Redis commands on the shared connection stall every request.** Use `.dedicated()`.
23. **Schema dumps need the database CLI** (`pg_dump`/`psql`) wherever they are produced or loaded, including CI and production.
24. **`DB_TIME_PRECISION` changes after the fact need a migration** with `.precision(n).change()` on existing time columns.
25. **Cargo features gate whole modules.** Drop `database-postgres` and `laravel::db` disappears, along with the database session/cache/queue drivers this `.env.example` relies on.

---

## 14. Doc references

All paths are under `/home/felipe/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-0.2.0/docs/`.

- `database.md`: `#configuration`, `#drivers`, `#sqlite`, `#defining-more-connections`, `#time-precision`, `#typed-options-and-session-policy`, `#raw-queries`, `#running-a-select-query`, `#running-insert-update-and-delete-statements`, `#captured-bindings`, `#bulk-row-expansion`, `#mapping-rows-to-structs`, `#typed-and-bulk-returning-writes`, `#json-collections-and-identifiers`, `#enums-and-ip-addresses`, `#dates-and-timestamps`, `#decimals`, `#scalars-streaming-and-multiple-results`, `#metadata-errors-and-escaping`, `#transactions`, `#retrying-concurrency-failures`, `#after-commit-work-from-business-logic`, `#managing-a-transaction-yourself`, `#driver-neutral-connections`, `#scoped-default-connections`, `#laziness-and-dynamic-connections`, `#read-and-write-connections`, `#preventing-stale-database-reads`, `#query-diagnostics`, `#native-sqlx-access`, `#testing`.
- `queries.md`: `#introduction`, `#retrieving-rows`, `#aggregates`, `#chunking-and-streaming`, `#select-statements`, `#comparing-columns-and-values`, `#combining-conditions`, `#lists-and-ranges`, `#subqueries-and-exists`, `#json-columns`, `#dates`, `#full-text-search`, `#vector-similarity`, `#ordering-grouping-limit-and-offset`, `#conditional-clauses`, `#joins`, `#unions`, `#raw-expressions`, `#inserts`, `#upserts`, `#updates`, `#deletes`, `#connections-and-transactions`, `#pessimistic-locking`, `#debugging`.
- `schema.md`: `#introduction`, `#creating-tables`, `#changing-tables`, `#renaming-and-dropping-tables`, `#table-options`, `#column-types`, `#column-modifiers`, `#defaults`, `#generated-columns`, `#changing-columns`, `#renaming-and-dropping-columns`, `#creating-indexes`, `#renaming-and-dropping-indexes`, `#foreign-keys`, `#turning-foreign-key-checks-off`, `#check-constraints`, `#vector-columns`, `#changing-large-tables`, `#inspecting-the-schema`.
- `migrations.md`: `#introduction`, `#generating-migrations`, `#migration-structure`, `#framework-tables`, `#changing-a-migration-that-has-run`, `#running-a-migration-without-a-transaction`, `#supporting-several-databases`, `#running-migrations`, `#creating-a-missing-database`, `#checking-which-migrations-have-run`, `#rebuilding-the-database`, `#choosing-a-connection`, `#running-migrations-in-production`, `#registering-migrations`, `#rebuilding-after-adding-a-migration`, `#package-migrations`, `#squashing-migrations`, `#testing`.
- `seeding.md`: `#introduction`, `#writing-seeders`, `#where-seeders-live`, `#using-model-factories`, `#calling-additional-seeders`, `#muting-model-events`, `#seeders-you-can-run-again`, `#running-seeders`, `#seeding-after-migrating`, `#choosing-a-connection`, `#forcing-seeding-production`, `#seeding-in-tests`.
- `pagination.md`: `#paginating-query-results`, `#paginating-models`, `#cursor-pagination`, `#paginator-methods`, `#customizing-pagination-urls`, `#multiple-paginators-per-page`, `#fetching-a-specific-page`, `#manually-creating-a-paginator`, `#converting-results-to-json`, `#infinite-scroll`.
- `redis.md`: `#introduction`, `#configuration`, `#clusters`, `#running-commands`, `#choosing-a-connection`, `#other-commands-and-return-types`, `#pipelines-and-transactions`, `#lua-scripts`, `#pubsub`, `#blocking-commands`, `#lost-connections`, `#adding-connections-at-runtime`.
- `testing.md`: `#refreshing-the-database`, `#seeding-the-database` (for the sequence-reset and `seed`/`seed_once` facts).

Project files read: `Cargo.toml`, `.env.example`, `build.rs`, `src/app.rs`, `src/lib.rs`, `src/testing.rs`, `src/config/mod.rs`, `src/config/database.rs`, `database/migrations/*.rs`, `database/seeders/mod.rs`, `.agents/skills/database-and-models/SKILL.md`.
