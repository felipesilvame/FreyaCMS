# Validation & Typed Request Input

This document explains how request input reaches a handler in this application: how a form or JSON body is described as a Rust struct, how rules are attached to its fields, how failures are reported back to the browser or API client, and how query-string filters are read separately from the body. It is written for a developer who knows Laravel PHP's `FormRequest`/`$request->validate()` model and needs the equivalent in `laravel-rust` 0.2.0 (imported as `laravel::`). Everything below is taken from the framework's bundled guides (`validation.md`, `requests.md`); nothing is inferred from Laravel PHP.

## Coming from Laravel PHP

| Laravel PHP | Laravel for Rust | Notes |
| --- | --- | --- |
| `FormRequest` class | `#[laravel::input]` struct, extracted with `Valid<T>` | The struct is both the "request class" and the validated DTO. |
| `rules()` returning an array | `#[validate(...)]` attribute on each field | Rules run in the order written. |
| `authorize()` | `#[validate(anyone)]`, `#[validate(authenticated)]`, `#[validate(authorize(Policy::method, route("param")))]`, or `impl ValidatesRequest { async fn authorize(...) }` | **New:** required. A struct validated from a request without one of these does not compile. |
| `$request->validated()` / `$request->safe()` | The struct itself (`Valid(form)` gives you `form.title`) | No array to pluck from; fields are typed. |
| `$fillable` / `Model::create($request->validated())` | `#[laravel::input(fills = Post)]` then `create!(Post { ..form })` | The fill struct is the allow-list; undeclared submitted fields are ignored. |
| `'string'`, `'integer'`, `'numeric'`, `'boolean'`, `'array'` | The Rust field type (`String`, `u32`, `i64`, `bool`, `Vec<T>`) | Type rules are unnecessary; a `u32` field rejects `"two"` on its own. |
| `'nullable'` | `Option<T>` | Empty text inputs become `null` via default middleware and land as `None`. |
| `'sometimes'` | `Sometimes<T>` (from `laravel::validation`) | Distinguishes "left out" (`Missing`) from "sent" (`Present`). |
| `Rule::enum(Status::class)` / `'in:a,b'` on enums | A field typed as your enum with `#[derive(Enum)]` | Accepts only the variants' Serde names. |
| `'exists:table,col'`, `'unique:table,col'` | `exists(Model::column)`, `unique(Model::column)` | Column-typed; a `String` field with `exists(Category::id)` does not compile. |
| `Rule::unique(...)->ignore($id)` | `unique(User::email, ignore = user)` or `ignore = route("team")` | Or `Rule::unique(..).ignore(id)` in a `rules` hook. |
| `Rule::unique(...)->where(...)` | `unique(..., filter = Model::col.eq(...))` | Uses query-builder conditions. |
| `messages()` method | `.message("...")` chained on a rule: `required.message("Please enter your :attribute.")` | **No `messages()` method.** Messages are per rule, inline. |
| `attributes()` method | `label = "email address"` inside `#[validate(...)]` | **No `attributes()` method.** Label is per field, inline. |
| `prepareForValidation()` | `#[transform(lowercase)]` / `#[transform(uppercase)]` on a field, or a middleware using `request.transform_input(...)` | Runs before rules, hooks, and the handler. |
| `withValidator()->after(...)` | `invalid!(field => "message")` or `InvalidInput::new().add(...)` in the handler after `Valid<T>` | Same response shape as a rule failure. |
| `$request->validate([...])` inline | `let form: T = request.validate().await?;` | Same redirect/422 behaviour with `?`; match `ValidationError` for custom handling. |
| `Validator::make($data, $rules)` | `#[derive(Validate)]` struct + `.validate().await` | For CSV rows, console input, etc. |
| `$errors` / `@error('title')` in Blade | Inertia: `errors` prop. MiniJinja: `error('title')`, `old('title', '')`, `errors` map, `form_errors` | Errors are flashed to the session on web routes, same as PHP. |
| `$errors->getBag('login')` / `->withErrors($v, 'login')` | `#[validate(anyone, form = "login")]` plus `errorBag="login"` in Inertia or `error("email", form="login")` in MiniJinja | Also via hidden `_form` input. |
| `Password::defaults()` | `app.instance(PasswordRule::min(8).letters()...)` in `with_services`; `password` rule on a `laravel::hash::Password` field | `password(min = 12, symbols)` overrides per field. |
| `$request->query('page')` / `Request::input()` for filters | `#[laravel::query]` struct + `Query<T>` | **Strictly separate from the body.** Lenient fallbacks for `Option`/`#[default]` fields. |
| `$request->all()` mixing query + body | No equivalent | `Valid<T>`/`parse()` read only the body; `Query<T>`/`request.query()` read only the query string. |
| Custom `Rule` object (`ValidationRule` interface) | `impl ValidationRule for MyRule { async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> }` | No registration; use the expression directly in `#[validate(...)]`. |
| `'bail'` | `bail` | Per field only. |
| `stopOnFirstFailure()` | No equivalent shown in the docs | `bail` stops one field; other fields keep validating. |
| `$request->file('avatar')` | `avatar: UploadedFile` field on the input struct | Rules `image`, `mimes(...)`, `max_kilobytes(...)` go on the field. |
| `old('title')` in a handler | `request.old::<String>("title")` | Returns `None` when absent or wrong type. |
| — | `ValidRequest<T>` | **New:** validated input + `Request` in one argument. |
| — | `Newtype` derive for ID wrappers (`CategoryId(i64)`) | **New:** validates as the wrapped type. |
| — | `invalid = "..."` on a field | **New:** replaces the message for a value that does not fit the field's type. |

## Defining input and handling the request

Describe the form as a struct. `#[laravel::input]` derives `Deserialize` and `Validate`; `fills = Post` additionally derives `Fill` for the `Post` model. Rules go in `#[validate(...)]` per field, and the struct-level `#[validate(anyone)]` says who may submit it.

```rust
use laravel::prelude::*;

use crate::models::Post;

#[laravel::input(fills = Post)]
#[validate(anyone)]
pub struct StorePost {
    #[validate(required, max_length(255), unique(Post::title))]
    title: String,
    #[validate(required)]
    body: String,
}
```

The handler takes `Valid<T>` as its **last** argument, because it reads the body. The handler body only runs when the input decodes into the struct and passes every rule.

```rust
use laravel::model::create;
use laravel::prelude::*;

use crate::models::Post;

pub async fn store(Valid(form): Valid<StorePost>) -> laravel::Result<Redirect> {
    let post = create!(Post { ..form }).await?;

    Ok(redirect!(show, post.id))
}
```

`fills = Post` makes `StorePost` a fill struct: each field fills the `Post` column of the same name, and `..form` spreads them into `create!`. It also acts as the mass-assignment allow-list: a submitted `is_admin=1` that is not a declared field is ignored. Two field attributes customise the mapping: `#[fill(column = "nickname")]` and `#[fill(skip)]` (for fields like `tag_ids` handled separately). Use `..&input` to keep using the input after the model write.

### `ValidRequest<T>`

`Valid<T>` and `Request` both consume the body, so a handler cannot take both. Take `ValidRequest<T>` as the last argument instead. `into_parts()` returns `(input, request)`; you may also read fields directly on it (`input.title`) and call `input.request()`.

```rust
use laravel::validation::ValidRequest;

pub async fn store(input: ValidRequest<StorePost>) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();

    let post = create!(Post { ip_address: request.ip().to_string(), ..form }).await?;

    Ok(redirect!(show, post.id))
}
```

### Optional fields: `Option<T>`

Declare a field the user may leave empty as `Option<T>`. The default `TrimStrings` and `ConvertEmptyStringsToNull` middleware turn empty text into `null` before validation, which arrives as `None`. Ordinary rules (`max_length`, `date`, ...) skip missing fields and blank strings; they skip `null` only on nullable fields. Add `required` when empty should fail.

```rust
#[laravel::input]
pub struct StorePost {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(date)]
    publish_on: Option<laravel::time::civil::Date>,
}
```

### Fields a request may leave out: `Sometimes<T>`

`Option` cannot tell "left out" from "sent empty". For JSON `PATCH` or Inertia forms that send only changed fields, use `Sometimes<T>`. A field the request leaves out is `Sometimes::Missing` and skips all rules, `required` included. A sent field is `Sometimes::Present` and its rules run.

```rust
use laravel::validation::Sometimes;

#[laravel::input]
#[validate(authenticated)]
pub struct EditProfile {
    #[validate(required, max_length(255))]
    pub name: Sometimes<String>,
    #[validate(max_length(1000))]
    pub bio: Sometimes<Option<String>>,
}
```

| The request | `name` | `bio` |
| --- | --- | --- |
| Leaves out both fields | `Missing` | `Missing` |
| Sends `name` as `"Taylor"` | `Present("Taylor")` | `Missing` |
| Sends `bio` as `null` or blank | `Missing` | `Present(None)` |
| Sends `name` as `null` or blank | Fails: "The name field is required." | `Missing` |

Helpers: `present()` returns the sent value as an `Option`, `is_missing()`, and `is_null()` for a `Sometimes<Option<T>>` sent empty. When a fill struct is saved with `update!`, every `Missing` field is skipped so the column keeps its current value.

### Enum and ID fields

Derive `Enum` on your own enum; the field then accepts only the variants' Serde names. With `#[serde(rename_all = "snake_case")]`, `visibility=published` decodes to `Visibility::Published` and `visibility=archived` fails validation. Rules such as `one_of` and `distinct` compare by Serde name, so write `one_of("draft")`, not the Rust variant name.

```rust
use laravel::prelude::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Draft,
    Published,
}

#[laravel::input]
pub struct StorePost {
    #[validate(required, max_length(255))]
    title: String,
    visibility: Visibility,
}
```

Derive `Newtype` on a single-field ID wrapper; it accepts and validates the same input as the wrapped type.

```rust
#[derive(Clone, Copy, Debug, Deserialize, Newtype)]
pub struct CategoryId(i64);

#[laravel::input]
pub struct StorePost {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(min_value(1))]
    category_id: CategoryId,
}
```

Both `Enum` and `Newtype` are in `laravel::prelude`.

### Transforming input fields

`#[transform(lowercase)]` / `#[transform(uppercase)]` normalise a string field as soon as the request binds into the struct, before rules, `rules` hooks, and the handler. It works on `String`, `Newtype` wrappers around `String`, and `Option`, `Sometimes`, `Box`, `Vec`, set and map fields holding strings, across `Valid<T>`, `ValidRequest<T>`, `request.parse()`, `request.json()`, and `Query<T>`. Old input keeps what the user typed.

```rust
#[transform(lowercase)]
#[validate(required, email, unique(User::email))]
email: String,
```

With this, `Taylor@Example.com` is queried and stored as `taylor@example.com`.

### Stopping on a field's first failure: `bail`

```rust
#[validate(bail, required, max_length(255), unique(Post::title))]
title: String,
```

`bail` stops only its own field. A failing presence rule (`required`, etc.) already skips the rest of that field's rules without `bail`.

## How validation failures are rendered

When validation fails, the response depends on the request:

- A browser form on a route in the `web` group gets a redirect back to the previous page; errors and submitted input are flashed to the session.
- An Inertia form gets the same redirect, and the page receives errors in its `errors` prop.
- A request that expects JSON, or any route in the `api` group, gets `422 Unprocessable Content` with the errors as JSON.
- A browser request to a route without a session gets the `422` error page.

The JSON body has a `message` (first error plus a count) and an `errors` object keyed by field; nested fields use dots:

```json
{
    "message": "The title field is required. (and 1 more error)",
    "errors": {
        "title": ["The title field is required."],
        "author.name": ["The author.name field is required."]
    }
}
```

### Inertia

This project renders with Inertia. The `errors` prop is populated automatically and the browser keeps the user's input, so no `old()` is needed. Inertia's `<Form>` (from `@inertiajs/react`) exposes `errors` through its render prop, so a page reads `errors.title` next to the input or iterates `Object.entries(errors)` for a summary.

### MiniJinja (server-side views)

`error('title')` reads a field's first error, `old('title', '')` refills the input, and `errors` is a map of all messages keyed by field (`errors.title`). In a handler, `request.old::<String>("title")` returns the flashed value (dotted paths allowed). Old input never includes `laravel::hash::Password` fields, nor fields named `password`, `password_confirmation`, or `current_password`; use `dont_flash` (errors guide) for others.

### Pages with several forms

Name the form on the input type so its errors are kept apart:

```rust
use laravel::hash::Password;

#[laravel::input]
#[validate(anyone, form = "login")]
pub struct Login {
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
}
```

Inertia receives them under `errors.login.email`; pass `errorBag="login"` to `<Form>` to scope the render prop. MiniJinja reads `error("email", form="login")` and `form_errors.login`. Errors a handler returns after validation (including `invalid!`) are scoped to the same named form. When several forms submit the same type, use a hidden `<input type="hidden" name="_form" value="reply-7">`; a submitted `_form` wins over the type's name.

## Authorization and rules from the request: `ValidatesRequest`

Implement `ValidatesRequest` on the input type when authorization or rules depend on the request. `authorize` is required, `rules` is optional. `Valid<T>` runs both before the handler. The `rules` argument already holds the struct's declared rules; `rules.field("name", ..)` adds to that field rather than replacing.

```rust
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};

#[laravel::input]
pub struct UpdateTeam {
    #[validate(required, max_length(255))]
    name: String,
}

impl ValidatesRequest for UpdateTeam {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        let admin = request
            .user::<User>()
            .await?
            .is_some_and(|user| user.is_admin);

        Ok(admin)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let premium = request
            .user::<User>()
            .await?
            .is_some_and(|user| user.is_premium);

        Ok(rules.field("name", [Rule::max_length(if premium { 255 } else { 50 })]))
    }
}
```

Only the struct the handler validates needs `ValidatesRequest`; nested structs and list items always use their own field rules.

### Authorizing the request

`authorize` runs before validation. Returning `false` gives a `403` with "This action is unauthorized." and skips validation. To explain the denial, `laravel::abort!(403, "Only team admins can rename a team.")` instead of returning `false`.

Shortcuts for the two common answers:

- `#[validate(anyone)]`: anyone who reaches the route (contact or login forms).
- `#[validate(authenticated)]`: any logged-in user. A guest gets the same response as the `Authenticate` middleware (redirect to login, or `401` for JSON).

If you also need `rules`, implement the trait yourself and have `authorize` return `request.authenticated().await?`. Note that a hand-written `authorize` returning `false` gives guests a `403`, not a login redirect; attach the `Authenticate` middleware to the route if guests should be sent to log in.

#### Authorizing with a policy

```rust
use crate::policies::PostPolicy;

#[laravel::input]
#[validate(authorize(PostPolicy::update, route("post")))]
pub struct UpdatePost {
    #[validate(required, max_length(255))]
    title: String,
}
```

On `PUT /posts/{post}`, the post is resolved and `PostPolicy::update` is checked for the current user. For a method without a record: `authorize(PostPolicy::create)`.

### Adding rules from the request

`request.model("product")` resolves a route-bound model inside `rules` (a missing record gives `404`; the model is found once per request, so the handler may also take `product: Product`). Since input is decoded before `rules` runs, `self` is available for input-dependent rules.

```rust
impl ValidatesRequest for StoreOrder {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        Ok(request.authenticated().await?)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let product: Product = request.model("product").await?;

        Ok(rules.field("quantity", [Rule::max_value(product.stock)]))
    }
}
```

Rules added in code name fields as the request sends them (e.g. `"phoneNumber"` under `camelCase`), unlike attribute rules which use Rust names.

## Manual validation in a handler

Take `Request` and call `request.validate::<T>()`. With `?`, failures behave exactly as with `Valid<T>`.

```rust
pub async fn store(request: Request) -> laravel::Result<Redirect> {
    let form: StorePost = request.validate().await?;

    // Store the post...

    Ok(Redirect::back())
}
```

To send a custom response, match `laravel::validation::ValidationError`. `Invalid(errors)` holds the field errors and can be attached to a view or redirect with `.with_errors(errors)` and `.with_input(&request)` (plus `.with_status(StatusCode::UNPROCESSABLE_ENTITY)`); `Failed(error)` is an error that stopped validation (e.g. a database outage in `unique`) and should be returned with `?` so your error handler reports it.

### `request.parse()` without rules

When no rules are needed, mark the struct `#[laravel::input]` and deserialize the body with `parse` (synchronous, returns `laravel::Result<T>`). Form text is converted to the struct's types (`age=42` to `u32`, `"on"` to `true`). Unchecked checkboxes are omitted by browsers, so mark `bool` checkboxes `#[serde(default)]`. Nested names like `address[city]` and `items[0][sku]` deserialize into nested structs and lists. A mismatch fails with `InvalidInput`, rendered like a validation failure (redirect back or `422`).

```rust
#[laravel::input]
pub struct NewUser {
    name: String,
    email: String,
    #[serde(default)]
    subscribe: bool,
}

pub async fn store(request: Request) -> laravel::Result<Redirect> {
    let user: NewUser = request.parse()?;

    // Store the user...

    Ok(redirect!(users::index))
}
```

A struct read only via `parse` does not carry a `#[validate(anyone)]` in the docs' example; the compile-time authorization requirement applies to types validated with `Valid<T>`/`request.validate()`.

### Top-level JSON arrays and the raw body

`Valid<T>` and `parse` read named fields only. For a body whose top level is an array or scalar, use `request.json()` (`400` if not JSON, `422` naming the field if the shape is wrong). For the exact bytes (webhook signatures), use `request.content()`; it returns `None` for `multipart/form-data`. Usage: `let items: Vec<Item> = request.json()?;` where `Item` is a `#[laravel::input]` struct.

### Adding errors after validation: `invalid!` and `InvalidInput`

For cross-field or database-dependent checks, validate with rules first, then reject in the handler. `invalid!` returns the same response as a failed validation.

```rust
use laravel::time::civil::Date;
use laravel::validation::invalid;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreBooking {
    #[validate(required, exists(Room::id))]
    room_id: i64,
    #[validate(required, label = "arrival date")]
    starts_on: Date,
    #[validate(required, after(starts_on), label = "departure date")]
    ends_on: Date,
}

pub async fn store(Valid(form): Valid<StoreBooking>) -> laravel::Result<Redirect> {
    let taken = Booking::query()
        .filter(Booking::room_id.eq(form.room_id))
        .filter(Booking::starts_on.lt(form.ends_on))
        .filter(Booking::ends_on.gt(form.starts_on))
        .exists()
        .await?;

    if taken {
        invalid!(starts_on => "The room is already booked for some of those dates.");
    }

    // Store the booking...

    Ok(redirect!(bookings::index))
}
```

Nested paths and several messages:

```rust
invalid!(
    password => ["The password is too common.", "The password appeared in a data breach."],
    "items.0.quantity" => "Only 3 are left in stock.",
    format!("members.{index}.user_id") => "This user is already a member.",
);
```

To accumulate errors, build an `InvalidInput`, call `add(field, message)`, and `return Err(errors.into())` when `!errors.is_empty()`. To redirect elsewhere: `redirect!(cart::show).with_errors(errors)`. Use `errors.for_form("register")` to target a different named form.

## Validating outside a request

Derive `Validate` (and optionally `Fill` with `#[fills(Post)]`) on a plain struct and call `.validate().await`. Inside a handler `?` converts `ValidationError::Invalid` into the usual redirect/`422`.

```rust
use laravel::model::{Fill, create};
use laravel::prelude::*;
use laravel::validation::Validate;

#[derive(Validate, Fill)]
#[fills(Post)]
struct ImportedPost {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(required)]
    body: String,
}

pub async fn import(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let input = ImportedPost {
        title: "Imported post".into(),
        body: "Post contents...".into(),
    };

    input.validate().await?;

    let post = create!(Post { user: &user, ..input }).await?;

    Ok(redirect!(posts::show, &post))
}
```

Outside a handler, match on `ValidationError::Invalid(errors)` and iterate `errors.errors()` for `(field, messages)`.

## Body vs query string: `#[laravel::query]` and `Query<T>`

The body and the query string are strictly separated. `Valid<T>`, `ValidRequest<T>`, `request.parse()`, `request.json()` read only the body. `Query<T>` and `request.query::<T>().await?` read only the query string. Because `Query<T>` does not consume the body, it may appear in any argument position, including before `Valid<T>` or `Request`.

`#[laravel::query]` is lenient for every field with a fallback (`Option<T>`, `#[default]`, `#[default = value]`): a parameter that is blank, does not decode, or fails its `#[validate(..)]` rules is dropped and the fallback used, so stale bookmarks still render the list. Fields without a fallback are required and respond `400 Bad Request` (HTML error page on `web`, JSON on `api`/JSON requests).

```rust
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

#[derive(Deserialize, Serialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Low,
    High,
}

#[laravel::query]
#[derive(Serialize)]
pub struct IssueFilters {
    priority: Option<Priority>,
    assignee: Option<i64>,
    #[default]
    #[validate(max_length(100))]
    q: String,
    #[default = 1]
    #[validate(min_value(1))]
    page: u32,
    #[default]
    labels: Vec<i64>,
}

pub async fn index(Query(filters): Query<IssueFilters>) -> Page {
    // Query the issues that match the filters...

    inertia::render("Issues/Index", props! { filters })
}
```

`/issues?priority=bogus&assignee=7&page=0` reaches the handler with `priority = None`, `assignee = Some(7)`, `page = 1`. Derive `Serialize` on the filters (and any enum) when passing them back to Inertia.

## Rule catalog

Rules are written inside `#[validate(...)]` with parenthesised arguments. Each has a `Rule::` constructor with the same name for use in `rules` hooks; multi-value rules take an array there (`Rule::one_of(["draft", "published"])`). Most rules skip missing fields and blank strings; add `required` when a value is mandatory. Lengths count characters, not bytes, and all limits are inclusive.

### Text and choices

| Attribute | Passes when the value is | PHP rule |
| --- | --- | --- |
| `string` | Text (already implied by `String`) | `string` |
| `min_length(3)` | At least 3 characters | `min:3` (string) |
| `max_length(255)` | At most 255 characters | `max:255` (string) |
| `one_of("draft", "published")` | One of the choices | `in:draft,published` |
| `not_one_of("admin", "root")` | None of the choices | `not_in:admin,root` |
| `confirmed` | Same as `<name>_confirmation` | `confirmed` |
| `same(email)` | Same as another field | `same:email` |
| `different(username)` | Different from another field | `different:username` |
| `alpha` | Letters only, any language | `alpha` |
| `alpha_num` | Letters and numbers | `alpha_num` |
| `alpha_dash` | Letters, numbers, dashes, underscores | `alpha_dash` |
| `ascii` | ASCII only | `ascii` |
| `lowercase` | Already lowercase | `lowercase` |
| `uppercase` | Already uppercase | `uppercase` |
| `starts_with("+1", "+44")` | Starts with a prefix | `starts_with:+1,+44` |
| `ends_with(".jpg", ".png")` | Ends with a suffix | `ends_with:.jpg,.png` |
| `doesnt_start_with("_")` | Starts with none | `doesnt_start_with:_` |
| `doesnt_end_with(".exe")` | Ends with none | `doesnt_end_with:.exe` |
| `digits(4)` | Exactly 4 digits | `digits:4` |
| `digits_between(4, 6)` | 4 to 6 digits | `digits_between:4,6` |
| `min_digits(4)` | At least 4 digits | `min_digits:4` |
| `max_digits(6)` | At most 6 digits | `max_digits:6` |

### Numbers

| Attribute | Passes when the value is | PHP rule |
| --- | --- | --- |
| `min_value(1)` | At least 1 | `min:1` (numeric) |
| `max_value(100)` | At most 100 | `max:100` (numeric) |
| `between(0.0, 5.0)` | 0 to 5 inclusive | `between:0,5` |
| `gt(minimum)` | Greater than another **field** | `gt:minimum` |
| `gte(minimum)` | Greater than or equal to another field | `gte:minimum` |
| `lt(price)` | Less than another field | `lt:price` |
| `lte(price)` | Less than or equal to another field | `lte:price` |
| `decimal(2)` | Exactly 2 decimal places | `decimal:2` |
| `decimal(2, 4)` | 2 to 4 decimal places | `decimal:2,4` |
| `multiple_of(12)` | A multiple of 12 | `multiple_of:12` |

`gt`/`gte`/`lt`/`lte` always name another field, never a literal; use `min_value`/`max_value`/`between` for fixed limits. A comparison fails when the other field is missing. `decimal(2)` counts written places: `"12.50"` passes, `"12"`, `"12.5"`, `"12.500"` fail.

```rust
use laravel::numeric::Decimal;

#[laravel::input]
pub struct StoreProduct {
    #[validate(required, decimal(2), min_value(0))]
    price: Decimal,
    #[validate(required, multiple_of(12))]
    quantity: u32,
}
```

For money and exact amounts use `laravel::numeric::Decimal`, never `f64`. `Valid<T>` decodes form text and JSON numbers into a `Decimal` without rounding; an `f64` field receives an approximation.

### Dates and times

| Attribute | Passes when the value is | PHP rule |
| --- | --- | --- |
| `date` | A real calendar date (`2024-02-29`) | `date` |
| `datetime` | RFC 3339 timestamp with UTC offset | (no direct equivalent; closest `date_format`) |
| `date_format("%d/%m/%Y")` | Text in a strftime format | `date_format:d/m/Y` |
| `timezone` | IANA zone name (`America/Chicago`) | `timezone` |
| `after(starts_on)` | After another field | `after:starts_on` |
| `after_or_equal(starts_on)` | On/after another field | `after_or_equal:starts_on` |
| `before(ends_on)` | Before another field | `before:ends_on` |
| `before_or_equal(ends_on)` | On/before another field | `before_or_equal:ends_on` |
| `date_equals(starts_on)` | Same as another field | `date_equals:starts_on` |
| `after_today` | After today | `after:today` |
| `today_or_after` | Today or later | `after_or_equal:today` |
| `before_today` | Before today | `before:today` |
| `today_or_before` | Today or earlier | `before_or_equal:today` |

Declare `<input type="date">` fields as `laravel::time::civil::Date` and timestamps as `laravel::time::Timestamp`; the types check the format themselves and the handler receives typed values. "Today" is UTC. `datetime-local` inputs send no offset, so validate them with `date_format("%Y-%m-%dT%H:%M")` as a `String` and choose the zone in the handler. Non-standard formats: declare `String`, validate with `date_format`, parse with `Date::strptime("%d/%m/%Y", &form.birthday)?` afterward; comparison rules only understand the standard formats. The `StoreBooking` struct in the `invalid!` section above shows typed `Date` fields with `after(starts_on)` and labels; `today_or_after` on `starts_on` would additionally reject past arrival dates.

### Formats

| Attribute | Passes when the value is | PHP rule |
| --- | --- | --- |
| `email` | An email address | `email` |
| `url` | `http`/`https` URL | `url` |
| `url("https", "wss")` | URL with one of the schemes | `url:https,wss` |
| `uuid` | Hyphenated UUID | `uuid` |
| `uuid(7)` | UUID version 7 | `uuid:7` |
| `ulid` | A ULID | `ulid` |
| `ip` / `ipv4` / `ipv6` | IP address | `ip` / `ipv4` / `ipv6` |
| `mac_address` | A MAC address | `mac_address` |
| `hex_color` | `#1e90ff` | `hex_color` |
| `json` | JSON text | `json` |
| `base64` | Padded Base64 | — |
| `regex(r"\A[A-Z]{3}\z")` | Matches the pattern | `regex:/^[A-Z]{3}$/` |
| `not_regex(r"(?i)admin")` | Does not match | `not_regex:/admin/i` |

Prefer typed fields over `ip`/`uuid`/`ulid` rules: `std::net::IpAddr`, `laravel::str::Uuid`, `laravel::str::Ulid`. Regex uses Rust syntax without `/` delimiters, matches anywhere unless anchored with `\A` and `\z`, and has no look-around or backreferences.

### Presence and acceptance

| Attribute | Passes when the field is | PHP rule |
| --- | --- | --- |
| `required` | Present and not empty (`0`, `false` pass) | `required` |
| `filled` | Not empty, if present | `filled` |
| `present` | Present, even if empty | `present` |
| `missing` | Absent (even `null` fails) | `missing` |
| `prohibited` | Absent or empty | `prohibited` |
| `accepted` | `"yes"`, `"on"`, `"1"`, `1`, `true`, `"true"` | `accepted` |
| `declined` | `"no"`, `"off"`, `"0"`, `0`, `false`, `"false"` | `declined` |

These rules do check missing/empty fields, and a failure skips the field's later rules (except `prohibited`). Use `accepted` on a `bool` for a mandatory checkbox such as terms of service. Give optional checkbox `bool` fields `#[serde(default)]`, because browsers omit unchecked boxes; without it an unticked `newsletter` box fails with "The newsletter field is required."

### Conditional rules

| Attribute | Meaning | PHP rule |
| --- | --- | --- |
| `required_if(delivery, "ship")` | Required when `delivery` is `ship` | `required_if:delivery,ship` |
| `required_unless(delivery, "pickup")` | Required unless | `required_unless` |
| `required_with(phone, email)` | Required when any is not empty | `required_with` |
| `required_with_all(phone, email)` | Required when none is empty | `required_with_all` |
| `required_without(phone, email)` | Required when any is empty | `required_without` |
| `required_without_all(phone, email)` | Required when all are empty | `required_without_all` |
| `required_if_accepted(terms)` | Required when field accepted | `required_if_accepted` |
| `required_if_declined(terms)` | Required when field declined | `required_if_declined` |
| `prohibited_if(delivery, "pickup")` | Must be empty when | `prohibited_if` |
| `prohibited_unless(delivery, "ship")` | Must be empty unless | `prohibited_unless` |
| `prohibited_if_accepted(terms)` / `prohibited_if_declined(terms)` | Must be empty when accepted/declined | `prohibited_if_accepted` / `prohibited_if_declined` |
| `prohibits(phone, email)` | Others must be empty when this is not | `prohibits` |
| `accepted_if(delivery, "ship")` / `declined_if(delivery, "ship")` | Must be accepted/declined when | `accepted_if` / `declined_if` |
| `present_if`, `present_unless`, `present_with`, `present_with_all` | Presence regardless of value | same names |
| `missing_if`, `missing_unless`, `missing_with`, `missing_with_all` | Absence regardless of value | same names |

Declare conditionally required fields as `Option`. The referenced field is in the same struct (each list item checks its own `country`); reach into nested structs with a path (`required_if(shipping.country, "US")`). Attribute rules name fields by **Rust** name even under `#[serde(rename_all = "camelCase")]`, and every path segment is checked at compile time. Values match exactly (`"US"` does not match `"us"`), but booleans and numbers are forgiving (`required_if(enabled, true)` matches a form's `"on"`). A typical shape is `delivery: String` with `one_of("ship", "pickup")`, `address: Option<String>` with `required_if(delivery, "ship")`, and `pickup_notes: Option<String>` with `prohibited_if(delivery, "ship")`.

### Database records

| Attribute | Meaning | PHP rule |
| --- | --- | --- |
| `unique(Post::slug)` | No row has this value | `unique:posts,slug` |
| `exists(Category::id)` | Some row has this value | `exists:categories,id` |
| `unique(User::email, ignore = user)` | Skip the logged-in user's row | `Rule::unique(...)->ignore($user)` |
| `unique(Team::name, ignore = route("team"))` | Skip the route-bound record | `->ignore($team)` |
| `exists(Category::id, filter = Category::archived_at.is_null())` | Restrict matching rows | `->where(...)` |
| `exists("categories", "id")` | Table without a model (default connection) | `exists:categories,id` |

```rust
use crate::models::{Category, Post, Tag};

#[laravel::input]
pub struct StorePost {
    #[validate(required, max_length(255), unique(Post::slug))]
    slug: String,
    #[validate(required, exists(Category::id))]
    category_id: i64,
    #[validate(bail, max_items(20), each(exists(Tag::id)))]
    tag_ids: Vec<i64>,
}
```

The field type must match the column type. `each(exists(..))` runs one query per item, so cap the list with `max_items` and `bail`. Comparison follows the column's collation (PostgreSQL compares exactly; MySQL's default collation ignores case), so pair `unique(User::email)` with `#[transform(lowercase)]` to keep stored emails consistent. Filters combine with `&`, `|`, `!`; with a table name use `laravel::db::col("archived_at").is_null()`. To compare against a route-bound model's key inside a filter, write `route::<Project>("project")`. In a `rules` hook, `Rule::unique(..)`/`Rule::exists(..)` return builders (`.ignore(id)`, `.filter(..)`); combine them with other rules in a tuple, not an array. `ignore = route("team")` resolves the record exactly as a `team: Team` handler argument would, so it also works with slug routes.

### Passwords

| Attribute | Meaning | PHP rule |
| --- | --- | --- |
| `password` | Meets the app's default password rules (8+ chars by default) | `Password::defaults()` |
| `password(min = 12, symbols)` | Per-field override | `Password::min(12)->symbols()` |
| `current_password` | Matches the logged-in user's password | `current_password` |

Declare password fields as `laravel::hash::Password`, never `String`: it stays out of logs and is never flashed as old input. Configure defaults once in `src/app.rs`:

```rust
use laravel::validation::PasswordRule;

Application::configure()
    .with_services(|app| {
        app.instance(PasswordRule::min(8).letters().mixed_case().numbers());
    })
```

`PasswordRule` methods: `min(8)`, `max(64)`, `letters()`, `mixed_case()`, `numbers()`, `symbols()`.

### Files

| Attribute | Passes when the field is | PHP rule |
| --- | --- | --- |
| `file` | An uploaded file | `file` |
| `image` | JPEG, PNG, GIF, BMP, or WebP (SVG fails) | `image` |
| `mimes("pdf", "video/*")` | By extension name or MIME type, checked from contents | `mimes` / `mimetypes` |
| `extensions("csv")` | File name ends with one of the extensions | `extensions` |
| `min_kilobytes(10)` | At least 10 KB | `min:10` (file) |
| `max_kilobytes(2048)` | At most 2048 KB | `max:2048` (file) |

```rust
use laravel::http::UploadedFile;
use laravel::prelude::*;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProfile {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, image, max_kilobytes(2048))]
    avatar: UploadedFile,
    #[validate(mimes("pdf"), max_kilobytes(10240))]
    resume: Option<UploadedFile>,
}

pub async fn update(Valid(form): Valid<UpdateProfile>) -> laravel::Result<Redirect> {
    let path = form.avatar.store("avatars").disk("public").await?;

    // Save the avatar's path...

    Ok(Redirect::back())
}
```

`Option<UploadedFile>` for optional, `Vec<UploadedFile>` for `photos[]` (`min_items`/`max_items` bound the count). `image` and `mimes` inspect contents, so a CSV (no signature) must be checked with `extensions("csv")`. `UploadedFile` exposes `client_name()`, `size()`, `content_type()`, `extension()` (sniffed), `bytes().await?`, `path()`, `store(dir)`, `store_as(dir, name)`. Never trust `client_*` values or use the client name as a path. Uploads default to 16 MB and 20 files; raise with the `LimitUploads` middleware (`LimitUploads::megabytes(100)`) and `SERVER_MAX_FILE_UPLOADS`, and keep the middleware limit above your largest `max_kilobytes`.

## Nested objects and lists

A nested object is its own `#[laravel::input]` struct used as a field type. Both JSON (`{"shipping": {"city": ...}}`) and bracketed form names (`shipping[city]`) decode to it, and errors are reported as `shipping.city`. Only the outer struct declares who may submit.

```rust
#[laravel::input]
pub struct StoreOrder {
    shipping: Address,
    billing: Option<Address>,
}

#[laravel::input]
pub struct Address {
    #[validate(required, max_length(255))]
    street: String,
    #[validate(required)]
    city: String,
    country: String,
    #[validate(required_if(country, "US"))]
    postal_code: Option<String>,
}
```

Maps (`HashMap`/`BTreeMap`) accept `allowed_keys("name", "email")` and `required_keys("email")` (PHP: `required_array_keys`), and `each(...)` applies per value; a map of `#[laravel::input]` structs validates each entry with that struct's rules. Errors are keyed by map key (`titles.fr`).

A `Vec` of `#[laravel::input]` structs validates every item; for lists of scalars put per-item rules in `each(...)`. Rules outside `each` apply to the list itself (`required` rejects an empty list). Errors use positions: `items.2.quantity`, `tags.3`.

```rust
#[laravel::input]
pub struct StoreOrder {
    #[validate(required, max_items(50))]
    items: Vec<OrderItem>,
    #[validate(max_items(10), distinct, each(required, max_length(50)))]
    tags: Vec<String>,
}

#[laravel::input]
pub struct OrderItem {
    #[validate(required, exists(Product::id))]
    product_id: i64,
    #[validate(required, min_value(1))]
    quantity: u32,
}
```

| Attribute | Passes when the list | PHP rule |
| --- | --- | --- |
| `min_items(1)` | Has at least 1 item | `min:1` (array) |
| `max_items(10)` | Has at most 10 items | `max:10` (array) |
| `distinct` | No duplicates | `distinct` |
| `contains("editor")` | Includes every listed value | `contains` |
| `doesnt_contain("admin")` | Includes none | `doesnt_contain` |
| `list` | Keys `0, 1, 2, ...` in order | `list` |

`Option<Vec<T>>` accepts a missing list; `Vec<Option<T>>` accepts `null` items. `contains`/`doesnt_contain`/`distinct` compare text case-sensitively, and on `Vec<u64>`/`Vec<bool>` compare decoded values so `"1"` and `1` match.

## Custom messages and labels

Set `label = "..."` to change how the field is named in messages (not its key in `errors`), and chain `.message("...")` on any rule to replace that rule's text. Labels propagate into messages that mention another field (`after(starts_on)` says "after arrival date").

```rust
#[laravel::input]
pub struct StoreUser {
    #[validate(
        required.message("Please enter your :attribute."),
        email,
        label = "email address",
    )]
    email: String,
}
```

For lists, whole-list rules (`max_items(10).message("Choose at most :max tags.")`, `distinct.message(...)`) sit on the field, per-item rules go inside `each(required.message("Tag #:position can't be blank."), ...)`, and `.label("tag")` chained onto `each(...)` names the items.

| Placeholder | Value |
| --- | --- |
| `:attribute` | The label, or the name in words (`last_name` reads "last name") |
| `:Attribute`, `:ATTRIBUTE` | Capitalised / upper-cased label |
| `:min`, `:max`, `:digits` | The rule's limits |
| `:other`, `:date` | Label of the compared field |
| `:value`, `:values` | Compared value(s) |
| `:format` | `date_format` formats |
| `:index`, `:position` | List index from 0 / position from 1 |

The field type's own check (a `u32` rejecting `"two"`, a `Uuid` rejecting junk) has its own message; replace it with `#[validate(invalid = "Enter a whole number of tickets.")]` on the field, or `.invalid(...)` on `each(...)`. `invalid` only replaces the type-mismatch message; declared rules keep their own.

## Custom rules

Implement `ValidationRule` and use the value as a rule expression; there is no registry. A rule can be any expression: `Slug`, `my_package::Slug`, `Slug::new().max_length(50)`. In a `rules` hook wrap it with `Rule::custom(Slug)`.

```rust
use laravel::validation::{Field, RuleError, ValidationRule};

pub struct Slug;

impl ValidationRule for Slug {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(value) if value.chars().all(|c| c.is_ascii_lowercase() || c == '-') => Ok(()),
            _ => Err(field.reject("The :attribute field must be a slug.")),
        }
    }
}

#[laravel::input]
pub struct StoreArticle {
    #[validate(required, max_length(100), Slug)]
    slug: String,
}
```

`Field` provides:

- `value`: the submitted `InputValue` or `None` when missing; `as_str()`, `as_file()`, and so on.
- `name`: the field's path (`items.7.slug`).
- `get("other")`: another field of the same object (dot notation for nesting), named as the request sends it.
- `input`: the whole request input, for fields outside the current object.

Return `Ok(())` or `Err(field.reject(message))`. Messages support `:attribute`, `:Attribute`, `:ATTRIBUTE`, `:index`, `:position`; add your own with `Message::new("...").with("country", country)`. Callers can override with `Slug.message("Choose a valid :attribute.")`. Like built-ins, a custom rule skips missing, blank, and nullable-`null` values unless its `implicit` method returns `true`.

Rules are async and may hit the database or the network; propagate infrastructure errors with `?` (they become `ValidationError::Failed`, not field errors). Put cheap rules first with `bail` so invalid input never reaches the query: `#[validate(bail, required, email, AllowedEmailDomain)]`.

## Testing

With `laravel::testing::prelude::*` in a `#[laravel::test]`, a JSON request chains `.assert_status(422)`, `.assert_invalid(&["title"])`, `.assert_invalid_messages(&[("title", "required")])`, and `.assert_valid(&["body"])` (`assert_valid(&[])` means no errors at all). For a browser form, send it `.from("/posts/create")` and use `.assert_redirect_back_with_errors(&["title"])` and `.assert_session_has_input("body", "Hello, world.")`. Named forms: `assert_invalid_in("login", &["email"])`.

## Where it lives in this project

| Thing | Location in this repository |
| --- | --- |
| `#[laravel::input]` structs | In the handler module that uses them, above the handler (`src/http/handlers/<resource>.rs`), e.g. `StorePost` next to `store` |
| `#[laravel::query]` filter structs | Same module as the `index` handler that reads them |
| One-off `ValidationRule` impls | Inline in the handler file that uses them |
| Reusable `ValidationRule` impls | `src/rules.rs`, or `src/rules/` once there are several (register the module in `src/lib.rs`) |
| Enums used by input fields that mirror a column | The owning model file (`src/models/<model>.rs`), next to the model, with `#[derive(Enum)]` |
| Shared value objects / `Newtype` IDs not tied to one model | `src/support/` |
| `PasswordRule` defaults | `with_services` in `src/app.rs` |
| Upload size limits (`LimitUploads`) | On the route in `src/routes/web.rs` / `api.rs` |
| Frontend error display | Inertia pages under `resources/js/`, reading the `errors` prop (`errorBag` for named forms) |

Currently the application has only `src/http/handlers/welcome.rs` and no `src/rules` module; the layout above is the convention to follow as handlers are added. Handlers use `use laravel::prelude::*;`, which already brings in `Valid`, `Query`, `Request`, `Redirect`, `Enum`, `Newtype`, `redirect!`, and `Rule::unique`/`Rule::exists`. Import the rest from their modules: `laravel::validation::{Sometimes, ValidRequest, ValidatesRequest, Rule, Rules, ValidationRule, Field, RuleError, Message, InvalidInput, ValidationError, Validate, invalid, PasswordRule}`, `laravel::http::UploadedFile`, `laravel::hash::Password`, `laravel::numeric::Decimal`, `laravel::time::civil::Date`, `laravel::time::Timestamp`, `laravel::str::{Uuid, Ulid}`, `laravel::model::{create, update, Fill}`.

## Footguns & gotchas

- **`Valid<T>` must be the last handler argument.** It consumes the body. If you also need `Request`, take `ValidRequest<T>` (last) and call `into_parts()`. `Query<T>` and route-bound models can go anywhere.
- **Never use Axum's `Form<T>`, `Json<T>`, or `Query<T>` extractors.** They bypass Laravel's error handling and respond with plain text. Use `Valid<T>`/`request.parse()` for bodies and Laravel's `Query<T>` (from `laravel::prelude`) for query strings.
- **Missing authorization is a compile error.** Every struct validated through `Valid<T>`/`request.validate()` needs `#[validate(anyone)]`, `#[validate(authenticated)]`, `#[validate(authorize(...))]`, or an `impl ValidatesRequest`. Nested structs and list-item structs do not. The docs' rule examples omit it for brevity; your types cannot.
- **Validation is not authorization.** `authenticated` only requires a login. Protect record-level actions with policies (`authorize(PostPolicy::update, route("post"))`) or in the handler.
- **Body and query are separate.** `Valid<T>` cannot see `?page=2`; `Query<T>` cannot see form fields. There is no `$request->all()`. Laravel's trim/empty-to-null middleware apply to both.
- **Don't write type rules.** `string`, `integer`, `boolean`, `array` are the Rust types. Writing `exists(Category::id)` on a `String` field fails to compile instead of failing at runtime.
- **`Option<T>` vs `Sometimes<T>`.** HTML forms send every field, so `Option` is enough. For JSON `PATCH` or partial Inertia forms where omitted means "keep", use `Sometimes<T>`; `Sometimes<String>` that is sent as `null` fails, use `Sometimes<Option<String>>` to allow clearing.
- **Checkboxes.** Browsers omit unchecked boxes; give optional `bool` fields `#[serde(default)]` or they fail as required. Use `accepted` for mandatory ones.
- **Money is `Decimal`, not `f64`.** `laravel::numeric::Decimal` decodes without rounding and stores exactly.
- **Passwords are `laravel::hash::Password`, not `String`.** Keeps them out of logs and old input.
- **`gt`/`gte`/`lt`/`lte` take field names only**, not literals. Use `min_value`/`max_value`/`between` for constants.
- **Rule argument syntax is parenthesised**: `max_length(255)`, `one_of("a", "b")`, `unique(Post::title, ignore = route("post"))`. Not `max:255` strings.
- **`one_of` on enums uses the Serde name** (`one_of("draft")`), and attribute conditional rules use the **Rust** field name even under `rename_all = "camelCase"`, while `rules` hooks and `Field::get` use the **request's** name.
- **`each(exists(..))` is N queries.** Always pair with `max_items(n)` and `bail`.
- **`unique` collation.** PostgreSQL compares exactly and MySQL's default collation ignores case. Either way, add `#[transform(lowercase)]` to email fields so stored values match.
- **`ignore = user` and `current_password` need a session or request guard.** On stateless routes, add the rule in a `rules` hook with `Rule::unique(..).ignore(id)` or check in the handler.
- **`image` rejects SVG and `mimes("csv")` rejects every CSV** (content sniffing). Use `extensions("csv")` for CSV and remember it only checks the name.
- **`datetime` needs an offset.** `datetime-local` inputs can't pass it; use `date_format("%Y-%m-%dT%H:%M")` on a `String`.
- **Regex is Rust syntax**, unanchored by default, no delimiters, no look-around.
- **`bail` is per field**, and presence rules already short-circuit their field. There is no documented struct-wide stop-on-first-failure.
- **`ValidationError::Failed` is not a field error.** A DB outage in `unique` or a custom rule's `?` becomes a 500-class error through your error handler; return it with `?`, do not swallow it.
- **Query filters fail silently by design.** `#[laravel::query]` fields with fallbacks drop bad values rather than redirecting; if a parameter must be present (an OAuth `code`), leave off the fallback to get a `400`.
- **`request.parse()` is synchronous** (`request.parse()?`), while `request.validate()`, `request.query()`, and `.validate()` on a `Validate` struct are async (`.await?`).

## Doc references

All paths are relative to `/home/felipe/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-0.2.0/docs/`.

- `validation.md`: `#validation-quickstart`, `#typed-input`, `#handling-the-request`, `#saving-the-input-to-a-model`, `#reading-the-request-with-the-input`, `#optional-fields`, `#fields-a-request-may-leave-out`, `#enum-and-id-fields`, `#transforming-input-fields`, `#bail`, `#validation-responses`, `#errors-and-old-input`, `#pages-with-several-forms`, `#request-hooks`, `#authorizing-the-request`, `#authorizing-with-a-policy`, `#adding-rules-from-the-request`, `#validating-in-a-handler`, `#adding-errors-after-validation`, `#validating-outside-a-request`, `#lenient-input`, `#rules`, `#text-and-choices`, `#numeric-bounds`, `#comparing-numeric-fields`, `#decimal-places-and-multiples`, `#calendar-dates`, `#date-times`, `#date-formats`, `#formats`, `#regular-expressions`, `#presence-and-acceptance`, `#database-records`, `#ignoring-a-row`, `#filtering-rows`, `#passwords`, `#current-password`, `#files`, `#conditional-rules`, `#nested-objects`, `#validating-lists`, `#contains-and-distinct`, `#custom-messages-and-labels`, `#custom-rules`, `#async-rules`, `#testing`.
- `requests.md`: `#input`, `#retrieving-input`, `#query-string-input`, `#the-raw-body-and-json`, `#old-input`, `#files`, `#retrieving-uploaded-files`, `#file-names-types-and-extensions`, `#keeping-uploaded-files`, `#typed-validated-input`, `#input-in-middleware`, `#transforming-input`.
- `prelude.md`: `#what-the-prelude-includes` (which validation types need explicit imports).
- `models.md`: `#fill-structs`, `#updating-only-the-fields-a-request-sends`, `#enum-columns`.
- Related, not expanded here: `errors.md` (`#invalid-input`, `#keeping-input-out-of-old-input`), `inertia.md` (`#validation-errors`), `middleware.md` (`#customizing-the-defaults`, `#body-size`), `hashing.md` (`#password-fields`), `authorization.md` (`#authorizing-a-form`), `templates.md` (`#validation-errors-and-old-input`), `testing.md` (`#redirecting-back`).
- Project conventions: `/var/www/felipe/.agents/skills/validation-and-input/SKILL.md`, `/var/www/felipe/.agents/skills/writing-laravel-rust-apps/SKILL.md`.
