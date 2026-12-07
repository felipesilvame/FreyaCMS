# Authentication, Authorization & Security (hashing, encryption, verification, password reset, social login)

This document explains how Laravel for Rust (`laravel-rust` 0.2.0, imported as `laravel::`) identifies users, decides what they may do, and protects secrets, and how each piece maps onto the Laravel PHP features you already use. Every API below is taken from the framework's version-matched guides bundled in the crate (`authentication.md`, `authorization.md`, `verification.md`, `passwords.md`, `hashing.md`, `encryption.md`, `social-login.md`) and from this project's source. The last section lists exactly which guide sections each part draws from.

---

## 1. Coming from Laravel PHP

The mental model is the same: a **guard** identifies the user on each request, a **provider** loads that user from storage, **policies** decide abilities, and `hash`/`crypt` protect secrets. What changes is that most of it is expressed through Rust types, derives and extractors instead of config arrays and facades, so misspelled abilities or leaked password hashes become compile errors.

| Laravel PHP | Laravel for Rust (0.2.0) | Notes |
| --- | --- | --- |
| `config/auth.php` guards + providers | `auth.session::<model::Users<User>>()` inside `.with_auth(..)` in `src/app.rs` | One session guard per application, for one user type. No config file. |
| `Authenticatable` contract / `use Authenticatable` trait on `User` | `#[derive(Authenticatable)]` on the `#[model] struct User` | Reads `id`, `password`, `remember_token` fields. `#[auth(username)]` changes the login column. |
| `$hidden = ['password', 'remember_token']` | `#[serde(skip)]` on `password: PasswordHash` and `remember_token: Option<RememberToken>` | Not optional: neither type implements `Serialize`, so the model doesn't compile without it. |
| `Auth::user()` / `$request->user()` | `Authenticated<User>` extractor (required user) or `Auth<User>` + `auth.user().await?` (`Option<User>`); `request.user::<User>()` on a `&Request` | `Authenticated<User>` derefs to `User`. |
| `Auth::check()` / `Auth::id()` | `auth.check().await?` / `auth.id().await?`; `request.authenticated().await?` | Resolved user is cached per request. |
| `auth` middleware | `Authenticate` middleware (`route.middleware(Authenticate)`) | Redirects guests to the `login` page, or `401` for JSON. |
| `guest` middleware (`RedirectIfAuthenticated`) | `RedirectIfAuthenticated` middleware | Sends logged-in users to the `home` page, else `/`. |
| `verified` middleware | `RequireVerifiedEmail` middleware (after `Authenticate`) | No-op unless `User` derives `MustVerifyEmail`. |
| `Auth::attempt($credentials, $remember)` | `auth.attempt(&email, &password).remember(bool).await?` | Returns a validation error on failure (422 / redirect back with error on `email`). |
| `Auth::validate($credentials)` | `auth.validate(&email, &password).await?` → `Option<User>` | Checks without logging in. |
| `Auth::login($user, $remember)` / `Auth::logout()` | `auth.login(&user).remember(true).await?` / `auth.logout().await?` | `logout` also invalidates remember cookies on all devices. |
| `Auth::logoutOtherDevices($password)` | `auth.update_password(&password).await?` | Same call as changing the password; the hash fingerprint changes. |
| `redirect()->intended()` | `Redirect::intended(dashboard::show, ())` | Falls back to the route you pass. |
| Breeze / Fortify / Jetstream pages | `#[laravel::auth::page(login)]`, `page(home)`, `page(reset_password)`, `page(verification_notice)`, `page(verify_email)` on your own handlers | **New.** The framework ships no pages or routes; you mark yours so it can redirect and build links. |
| `RateLimiter::for('login', ...)` / `ThrottleRequests` | `rate_limit::check` / `hit` / `clear` with `Limit::per_minute(5)`; `Throttle::per_minute(6).bucket("..")` route middleware | |
| Policy classes in `app/Policies` + `AuthServiceProvider` registration | `pub struct PostPolicy;` + `#[policy] impl PostPolicy { .. }` beside the model (or in `src/policies/`) | No registration step; you pass the method itself. |
| `Gate::allows('update', $post)` / `$user->can(..)` | `user.can(PostPolicy::update, &post).await?` → `bool` | Typo in ability name is a compile error. |
| `$this->authorize('update', $post)` | `user.authorize(PostPolicy::update, &post).await?` | Denied → error with the policy's status/message. |
| `Response::deny('msg')` / `denyAsNotFound()` | `Access::deny("msg")` / `Access::deny_as_not_found()` / `Access::deny_with_status(401)` | Return `Access` instead of `bool`. |
| Policy `before()` | `fn before(user: &User) -> Option<bool>` (optionally `(user, ability: &str)`) | Skipped for guests. |
| `Gate::define('view-dashboard', fn)` (closure abilities) | A policy with user-only methods, e.g. `AdminPolicy::view_dashboard(user: &User)` | No closure-based gates. |
| `FormRequest::authorize()` | `#[validate(authorize(PostPolicy::update, route("post")))]` on a `#[laravel::input]` struct; or `impl ValidatesRequest` with `async fn authorize(request)` | Also `#[validate(anyone)]` / `#[validate(authenticated)]`. |
| `Hash::make` / `Hash::check` / `Hash::needsRehash` | `hash::make(&password).await?` / `hash::check(&plain, &hash).await` / `hash::needs_rehash(&hash)` | `create!`/`update!` hash `PasswordHash` columns automatically. |
| `config('hashing.bcrypt.rounds')` | `BCRYPT_ROUNDS` env var (default 12) | Only bcrypt is documented. |
| `Crypt::encryptString` / `decryptString` / `encrypt` / `decrypt` | `crypt::encrypt_string` / `crypt::decrypt_string` / `crypt::encrypt` / `crypt::decrypt` | AES-256-CBC default; `APP_CIPHER` selects others. |
| `$casts = ['token' => 'encrypted']` | Field type `Encrypted<String>` / `Encrypted<Vec<T>>` / `Encrypted<MyJsonStruct>` with `#[serde(skip)]` | Not queryable by value. |
| `php artisan key:generate` / `APP_PREVIOUS_KEYS` | `laravel key:generate` (`--force` to replace) / `APP_PREVIOUS_KEYS` | Same semantics. |
| `MustVerifyEmail` interface | `#[derive(MustVerifyEmail)]` on `User`; `EmailVerification<User>` extractor; `user.has_verified_email()` | |
| `$user->sendEmailVerificationNotification()` | `verification.send_link(&user).await?` | Queued `VerificationEmail`, 60-minute signed link. |
| `Password::sendResetLink` / `Password::reset` | `passwords.send_reset_link(&email).await?` / `passwords.reset(&email, &token, &password).await?` on `Passwords<User>` | Tokens live in the default cache store, 60 minutes, single-use. |
| `password_reset_tokens` table | **No equivalent.** Tokens are stored in the cache store (`CACHE_STORE`). | Use a shared store (`database`/`redis`) on multiple servers. |
| Socialite (`Socialite::driver('github')->redirect()` / `->user()`) | `laravel::auth::social`: `social::redirect(provider)`, `social::user(provider).await?`, `social::provider(..).scopes([..]).redirect()` | Google, GitHub, Microsoft built in; `social::Driver` trait for others. |
| Sanctum / Passport API tokens | `RequestGuard` trait on a `#[singleton]` service + `Authenticate::via::<ApiTokens>()` | **Partial.** Only the guard side exists; token issuance, `api_token` column, and hashing are yours to write. No `createToken`, no abilities on tokens. |
| Multiple guards (`admin`, `web`, `api` with different user models) | **No equivalent.** One session guard, one user type. Roles live on `User` and are checked in policies. | |
| `Auth::viaRequest` | `impl RequestGuard for MyGuard` | Same idea, as a trait. |
| `Auth::onceUsingId`, `Auth::setUser` | Not documented. | |
| `laravel::hash::Password` form field type | **New.** Debug output is `Password([redacted])`; fails validation when longer than bcrypt's 72 bytes. | Use instead of `String` on every password field. |
| `assert_authenticated_as`, `acting_as` | Same names in `laravel::testing::prelude` | |

---

## 2. Guards

### 2.1 The session guard (web routes)

The session guard stores the logged-in user's ID in the session and asks a **provider** for the user on every request. When users are a model, the provider is `model::Users<User>`, which finds them with the model's queries. This project already registers it in `src/app.rs`:

```rust
use laravel::model;

use crate::models::User;

Application::configure()
    .with_auth(|auth, _| {
        auth.session::<model::Users<User>>();
    })
```

`model::Users` looks users up by email, or by whichever field is marked `#[auth(username)]`. There is exactly one session guard for one user type per application. The docs are explicit: for roles such as administrators, store the role on `User` and check it in a policy; do not expect a second guard. Suspended accounts are rejected either in a middleware or inside your login handler (section 4.5).

### 2.2 Request guards (stateless / API routes)

For bearer tokens or API keys, implement `RequestGuard` on a container service. Its `user` method receives the `Request` and returns `Some(user)` or `None`. The docs store a SHA-256 hash of the token (via the `sha2` and `hex` crates) in an `api_token` column and compare against it:

```rust
use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use crate::models::User;

#[singleton]
pub struct ApiTokens;

impl RequestGuard for ApiTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(token) = request.bearer_token() else {
            return Ok(None);
        };

        let hash = hex::encode(Sha256::digest(token));

        User::first_where(User::api_token.eq(hash)).await
    }
}
```

Protect routes with `Authenticate::via`:

```rust
use laravel::auth::Authenticate;

route.middleware(Authenticate::via::<ApiTokens>()).group(|route| {
    route.get("/me", users::me);
});
```

Inside those routes `Authenticated<User>`, `Auth<User>` and `request.user()` resolve to the guard's user. Because the `api` group has no session, `login`, `attempt`, `logout` and `update_password` return a server error there. `acting_as` in tests bypasses the guard.

---

## 3. The `User` model: `Authenticatable`, `PasswordHash`, `RememberToken`

`#[derive(Authenticatable)]` reads the user's ID, password hash and remember token from fields named `id`, `password` and `remember_token`. This project's `src/models/user.rs`:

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
```

(The docs' sample uses `id: i64`; this starter uses `u64`. Keep whichever the migration's `table.id()` produces for your database; the derive only cares that the field is named `id`.)

### Why `#[serde(skip)]` is mandatory

In PHP you remember to add `password` and `remember_token` to `$hidden`. Here `PasswordHash` and `RememberToken` deliberately do **not** implement `Serialize`. `#[model]` derives `Serialize` for the struct, so the model will not compile until both fields are skipped. The result: a password hash can never end up in an Inertia prop or JSON response by accident. Both types also redact their `Debug` output (`PasswordHash([redacted])`), so they stay out of logs.

### The `users` table

The migration in `database/migrations/0001_01_01_000000_create_users_table.rs` already creates everything the guard needs: `table.string("password")`, a nullable remember token via `table.remember_token()`, and `table.timestamp("email_verified_at").nullable()` for verification. It also creates the `sessions` table the `database` session driver uses.

### Logging in by another column

Mark the field with `#[auth(username)]`. `attempt` then matches on it, and failed-login errors attach to a form field of the same name.

---

## 4. Logging users in and out

### 4.1 The `Password` field type

Declare password fields in `#[laravel::input]` structs as `laravel::hash::Password`, not `String`. Its `Debug` output is `Password([redacted])`, and it fails validation (with a field error, not a 422 from `hash::make`) when the input exceeds bcrypt's 72-byte limit.

### 4.2 `attempt`

```rust
use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

pub async fn login(auth: Auth<User>, form: Valid<Login>) -> laravel::Result<Redirect> {
    auth.attempt(&form.email, &form.password).remember(form.remember).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}
```

What `attempt` does:

- Finds the user, checks the password, regenerates the session ID, stores the user in the session, and returns the user.
- On failure returns a **validation** error: the browser goes back to the form with "These credentials do not match our records." on `email` (or the `#[auth(username)]` field); JSON clients get `422`.
- Takes as long to fail whether or not the account exists.
- Rehashes the password automatically when `BCRYPT_ROUNDS` changed since it was stored.

`#[transform(lowercase)]` matters on PostgreSQL and SQLite, where text comparison is case-sensitive. MySQL's default collation compares case-insensitively, but the transform still keeps stored addresses consistent.

### 4.3 Remember me

Pass the checkbox value to `.remember(bool)`. A remembered user receives an encrypted cookie that lasts 400 days and signs them back in after the session expires.

### 4.4 Logging in a user you already have (registration)

```rust
use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::model::create;
use laravel::prelude::*;

#[laravel::input]
#[validate(anyone)]
pub struct SignUp {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn sign_up(
    auth: Auth<User>,
    Valid(form): Valid<SignUp>,
) -> laravel::Result<Redirect> {
    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
    })
    .await?;

    auth.login(&user).await?;

    Ok(redirect!(dashboard::show))
}
```

`create!` hashes the password because the target column is a `PasswordHash`. `login` also accepts `.remember(true)`.

### 4.5 Handling a failed login yourself (`validate` + `login`)

`attempt` is `validate` followed by `login`. Call them separately to log failures or block suspended accounts:

```rust
use laravel::validation::invalid;

let Some(user) = auth.validate(&form.email, &form.password).await? else {
    tracing::info!(email = form.email, "failed login");
    invalid!(email => "These credentials do not match our records.");
};

if user.suspended_at.is_some() {
    invalid!(email => "This account has been suspended.");
}

auth.login(&user).remember(form.remember).await?;
```

### 4.6 Throttling login attempts

Count only failures and clear on success. Use `ValidRequest<Login>` instead of `Valid<Login>` to reach the client IP:

```rust
use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

pub async fn login(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);

    let key = format!("login:{}|{}", login.email.to_lowercase(), login.request().ip());

    rate_limit::check(&key, limit).await??;

    if let Err(error) = auth.attempt(&login.email, &login.password).remember(login.remember).await {
        rate_limit::hit(&key, limit).await?;
        return Err(error);
    }

    rate_limit::clear(&key).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}
```

Note the double `??` on `check`: the outer `?` propagates an infrastructure error, the inner one propagates `TooManyAttempts` as the HTTP response.

### 4.7 Logging out

```rust
use laravel::auth::Auth;
use laravel::inertia::Inertia;
use laravel::prelude::*;

pub async fn logout(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;

    inertia.clear_history();

    Ok(Redirect::to("/"))
}
```

`logout` clears the session, regenerates the session ID and CSRF token, and invalidates the remember cookies on **all** devices. With Inertia, enable `config.encrypt_history(true)` in `HandleInertiaRequests::configure` and call `clear_history()` so the back button can't show authenticated pages.

### 4.8 Changing a password / logging out other devices

Both use `update_password`. Laravel stores a signed fingerprint of the password hash in each session and remember cookie; because bcrypt salts every hash, a new hash changes the fingerprint, and every *other* device fails the check on its next request. The current device is refreshed and stays signed in.

```rust
#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn update(auth: Auth<User>, Valid(form): Valid<UpdatePassword>) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;

    Ok(Redirect::back().with("status", "Password updated."))
}
```

The `current_password` rule is the same one Laravel PHP has. The "log out other devices" form is identical except it validates only `current_password` and passes that same password to `update_password`. Any change to the stored hash (even from a console command) has the same other-device-logout effect.

---

## 5. Protecting routes and retrieving the user

### 5.1 `Authenticate` and `RedirectIfAuthenticated`

```rust
use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;

pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard", dashboard::show);
        route.get("/settings", settings::show);
    });

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
    });
}
```

`Authenticate` sends a guest to the handler marked `#[laravel::auth::page(login)]`; for a `GET` it stores the URL so `Redirect::intended` can return there. JSON requests, or an application with no marked login page, get `401`. `RedirectIfAuthenticated` sends logged-in users to the `home` page, else `/`.

### 5.2 Extractors in handlers

| You need | Extract | Behaviour |
| --- | --- | --- |
| A user, or redirect/401 | `user: Authenticated<User>` | Derefs to `User`; `Authenticated(user)` pattern gives the owned value. Guests never reach the handler (same response as `Authenticate`). |
| Maybe a user | `auth: Auth<User>` then `auth.user().await?` → `Option<User>` | Also `auth.check().await?` (`bool`) and `auth.id().await?` (`Option<Id>`). |
| Inside middleware / `&Request` | `request.user::<User>().await?` or `let user: Option<User> = request.user().await?` | `request.authenticated().await?` checks without loading the model. |

```rust
use laravel::auth::{Auth, Authenticated};
use laravel::inertia::{self, Page, props};

pub async fn show(user: Authenticated<User>) -> Page {
    inertia::render("Dashboard", props! { "name" => &user.name })
}

pub async fn home(auth: Auth<User>) -> laravel::Result<Page> {
    let name = auth.user().await?.map(|user| user.name);

    Ok(inertia::render("Home", props! { "name" => name }))
}
```

The resolved user is cached for the request, so `Auth`, `Authenticated`, `request.user()` and `request.authenticated()` share one lookup. In this project the natural place to share the user with every Inertia page is `HandleInertiaRequests::share` in `src/http/middleware/handle_inertia_requests.rs`, which currently shares only `name` and `status`:

```rust
async fn share(&self, request: &Request) -> laravel::Result<Props> {
    let user: Option<User> = request.user().await?;

    Ok(props! { user => user })
}
```

Because `password` and `remember_token` are `#[serde(skip)]`, serializing `user` here is safe.

---

## 6. The auth pages mechanism (`#[laravel::auth::page(..)]`)

The framework ships no login, register, reset or verify pages and no routes for them. Instead, you write the handlers and **mark** the ones it needs to find, so `Authenticate` can redirect guests and the mail system can build reset and verification links. The attribute does not change the handler; route it and link to it normally.

```rust
use laravel::inertia::{self, Page, props};

#[laravel::auth::page(login)]
pub async fn show_login() -> Page {
    inertia::render("auth/Login", props! {})
}
```

| Attribute | Page | Who sends users there |
| --- | --- | --- |
| `#[laravel::auth::page(login)]` | Login page | `Authenticate`, for guests |
| `#[laravel::auth::page(home)]` | Logged-in home (dashboard) | `RedirectIfAuthenticated`, for logged-in users |
| `#[laravel::auth::page(reset_password)]` | Form that sets a new password | The link in password reset emails |
| `#[laravel::auth::page(verification_notice)]` | "Check your inbox" page | `RequireVerifiedEmail`, for unverified users |
| `#[laravel::auth::page(verify_email)]` | Handler that verifies the email | The link in verification emails |

Mark only the pages you actually use. If you don't require verification, don't mark `verification_notice`/`verify_email`.

---

## 7. Authorization: policies and abilities

### 7.1 Writing a policy

A policy is a unit struct with an `impl` block annotated `#[policy]`. Each method takes the user first, then the record (if any), and returns whether the action is allowed. The docs allow either `src/policies/post.rs` or next to the model in `src/models/post.rs`; this project's skill file standardizes on **beside the model**, ordered model → policy → factory, re-exported from `src/models/mod.rs`.

```rust
use laravel::auth::policy;

use crate::models::{Post, User};

pub struct PostPolicy;

#[policy]
impl PostPolicy {
    pub fn update(user: &User, post: &Post) -> bool {
        user.id == post.user_id
    }

    pub fn delete(user: &User, post: &Post) -> bool {
        user.id == post.user_id
    }
}
```

```rust
// src/models/mod.rs
mod post;
mod user;

pub use post::{Post, PostFactory, PostPolicy};
pub use user::{User, UserFactory};
```

Conventional ability names are `view_any`, `view`, `create`, `update`, `delete`, `restore`, `force_delete`, but any name works. **Every function inside a `#[policy]` block is an ability.** Shared helpers such as `fn owns(user: &User, post: &Post) -> bool` go in a second, plain `impl PostPolicy { .. }` block without the attribute, and the abilities call `Self::owns(user, post)`.

### 7.2 `bool` vs `Access`

Returning `false` denies with `403` and "This action is unauthorized." To control the message or status, return `Access`:

```rust
use laravel::auth::{Access, policy};

#[policy]
impl PostPolicy {
    pub fn update(user: &User, post: &Post) -> Access {
        if user.id == post.user_id {
            Access::allow()
        } else {
            Access::deny("You do not own this post.")
        }
    }
}
```

| Return | HTTP result |
| --- | --- |
| `false` | `403`, default message |
| `Access::deny("msg")` | `403`, your message |
| `Access::deny_as_not_found()` | `404` (hide that the record exists; the recommended choice for cross-tenant data) |
| `Access::deny_with_status(401)` | That status with its standard reason phrase |

```rust
#[policy]
impl ProjectPolicy {
    pub fn view(user: &User, project: &Project) -> Access {
        if user.team_id == project.team_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}
```

### 7.3 Abilities without a record, and non-model policies

A method that takes only the user is an ability without a record, such as `pub fn create(user: &User) -> bool { user.email_verified_at.is_some() }`. Abilities unrelated to any model get their own policy:

```rust
use laravel::auth::policy;

use crate::models::User;

pub struct AdminPolicy;

#[policy]
impl AdminPolicy {
    pub fn view_dashboard(user: &User) -> bool {
        user.is_admin
    }
}
```

This is how roles work: an `is_admin` (or `role`) column on `User`, checked in a policy. There is no second guard for admins.

### 7.4 Guests

A method taking `&User` automatically denies guests without running. To evaluate guests, take `Option<&User>`:

```rust
#[policy]
impl PostPolicy {
    pub fn view(user: Option<&User>, post: &Post) -> bool {
        post.published || user.is_some_and(|user| user.id == post.user_id)
    }
}
```

### 7.5 `before` (super-admin)

```rust
#[policy]
impl PostPolicy {
    fn before(user: &User) -> Option<bool> {
        user.is_admin.then_some(true)
    }
}
```

`Some(true)` grants, `Some(false)` denies, `None` falls through to the ability method. `before` takes `&User`, so it is skipped for guests. To exempt one ability, accept the ability name:

```rust
fn before(user: &User, ability: &str) -> Option<bool> {
    if ability == "force_delete" {
        return None;
    }

    user.is_admin.then_some(true)
}
```

### 7.6 Async policy methods

When the check needs the database, make the method `async` and return `laravel::Result<bool>` or `laravel::Result<Access>`, for example `pub async fn delete(user: &User, post: &Post) -> laravel::Result<Access>` that runs `Comment::query().filter(Comment::post_id.eq(post.id)).exists().await?` before returning `Ok(Access::allow())`. An `Err` from the method becomes a `500`, not a denial.

### 7.7 Checking abilities in handlers

`authorize` (error on deny, use `?`) and `can` (returns `bool`) come from the `Authorizable` trait, imported by `laravel::prelude::*` and implemented for every `Authenticatable` model:

```rust
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{Post, User};
use crate::policies::post::PostPolicy;

pub async fn edit(
    user: Authenticated<User>,
    post: Post,
) -> laravel::Result<Page> {
    user.authorize(PostPolicy::update, &post).await?;

    Ok(inertia::render("Posts/Edit", props! { "post" => &post }))
}

pub async fn show(
    user: Authenticated<User>,
    post: Post,
) -> laravel::Result<Page> {
    let can_delete = user.can(PostPolicy::delete, &post).await?;

    Ok(inertia::render("Posts/Show", props! { "post" => &post, "canDelete" => can_delete }))
}
```

Argument shapes:

| Policy method signature | Call |
| --- | --- |
| `fn create(user: &User)` | `user.authorize(PostPolicy::create, ())` |
| `fn update(user: &User, post: &Post)` | `user.authorize(PostPolicy::update, &post)` |
| `fn move_to(user: &User, post: &Post, category: &Category)` (up to three extra args) | `user.authorize(PostPolicy::move_to, (&post, &category))` |

On routes open to guests, call the same methods on `Auth<User>` (`auth.authorize(PostPolicy::view, &post).await?`) or on `Request` (`request.authorize(PostPolicy::create, ()).await?`) instead of on `Authenticated<User>`. Guests get `403` from `authorize` and `false` from `can` unless the policy method takes `Option<&User>`.

### 7.8 Authorizing in input structs (`FormRequest::authorize`)

A `#[laravel::input]` struct must say who may submit it: `#[validate(anyone)]`, `#[validate(authenticated)]`, or a policy via `#[validate(authorize(..))]`. `route("post")` resolves the route parameter to the model and passes it to the policy. Authorization runs **before** validation, so a denied user gets the policy's response, not field errors:

```rust
use laravel::prelude::*;

use crate::models::Post;
use crate::policies::post::PostPolicy;

#[laravel::input]
#[validate(authorize(PostPolicy::update, route("post")))]
pub struct UpdatePost {
    #[validate(required, max_length(255))]
    title: String,
}
```

The handler then simply takes `post: Post, Valid(input): Valid<UpdatePost>`; only users who may update the post reach it.

Without a record: `#[validate(authorize(PostPolicy::create))]`. Several records: `authorize(PostPolicy::move_to, route("post"), route("category"))`. When you also need request-dependent rules, implement `ValidatesRequest` by hand with `async fn authorize(request: &Request) -> laravel::Result<bool>`.

### 7.9 Authorizing non-user types

A team (or any model) can be the subject of a policy: `impl Authorizable for Team {}` with an empty body, write the policy with `team: &Team` first, then `team.authorize(ProjectPolicy::create, ()).await?`. Every method in one policy takes the same first type.

### 7.10 Sharing abilities with the frontend

Evaluate on the server and pass booleans as Inertia props or view data. For app-wide abilities, compute them in `HandleInertiaRequests::share` with `request.can(PostPolicy::create, ()).await?`. A hidden button is not protection; the handler still calls `authorize`.

---

## 8. Hashing (`laravel::hash`)

- Algorithm: bcrypt, cost `12` by default, tuned with `BCRYPT_ROUNDS` in `.env` (already present in this project's `.env.example`). Each increment doubles hashing time. Tests under `for_testing` use fewer rounds.
- `create!`/`update!` hash plain text assigned to a `PasswordHash` column, so `password: &form.password` is enough.
- `hash::make(&password).await?` → `PasswordHash`, for hashes outside a model write.
- `hash::check(&plain, &user.password).await` → `bool` (false on mismatch or malformed hash). For login, prefer `Auth::attempt`, which is timing-safe about account existence.
- `hash::needs_rehash(&user.password)` → `bool` when the cost differs from config. `attempt` already does this; raising rounds therefore rehashes on each user's next login and (because the hash changes) logs them out of other devices once.

```rust
use laravel::hash;

if hash::check(&form.password, &user.password).await {
    if hash::needs_rehash(&user.password) {
        let password = hash::make(&form.password).await?;
        // Store the new hash...
    }

    // Log the user in...
}
```

---

## 9. Encryption (`laravel::crypt`) and `APP_KEY`

The encrypter uses AES-256-CBC by default (`APP_CIPHER` selects `AES-128-CBC`, `AES-128-GCM`, `AES-256-GCM`; set it before generating the key) with a MAC, so altered ciphertext fails to decrypt. Cookies, including the session cookie, depend on it even if you never call it.

### 9.1 `APP_KEY` and rotation

`.env.example` ships `APP_KEY=` empty. Generate it with:

```shell
laravel key:generate
```

It creates `.env` from `.env.example` if needed and refuses to overwrite an existing key unless you pass `--force`. Anyone holding the key can read encrypted values, forge cookies and create trusted signed URLs.

Rotate without logging everyone out by moving the old key into `APP_PREVIOUS_KEYS` (comma-separated), then `laravel key:generate --force`:

```ini
APP_KEY="base64:J63qRTDLub5NuZvP+kb8YIorGS6qFYHKVo6u7179stY="
APP_PREVIOUS_KEYS="base64:2nLsGFGzyoae2ax3EF2Lyq/hH6QghBGLIq5uL+Gp8/w="
```

Encryption always uses the current key; decryption tries current then previous keys. Database rows stay encrypted under the old key until rewritten (see 9.4).

### 9.2 Encrypting values directly

```rust
use laravel::crypt;

let github_token = crypt::encrypt_string(&form.token)?;
update!(user { github_token: Some(github_token) }).await?;

// Later:
let Ok(token) = crypt::decrypt_string(encrypted) else {
    return Ok(Redirect::to("/settings").with("status", "Please connect your GitHub account again."));
};
```

`crypt::decrypt_string(&encrypted)` returns `Err` when the value was tampered with or encrypted with a key you no longer hold; `?` turns that into a server error. `crypt::encrypt(value)` / `let token: social::Token = crypt::decrypt(encrypted)?` handle any `Serialize`/`Deserialize` type as JSON.

### 9.3 Encrypted model columns (`$casts = 'encrypted'`)

Declare the field as `Encrypted<T>` (from `laravel::crypt`) and give the column a `text` type (`table.text("github_token").nullable()`), since ciphertext is longer than the plaintext and varies in length. Like `PasswordHash`, `Encrypted<T>` does not implement `Serialize` and redacts `Debug`, so the field must be `#[serde(skip)] pub github_token: Option<Encrypted<String>>`.

`create!`/`update!` accept the plain value (`update!(user { github_token: &form.token })`), and a loaded model holds the decrypted value; `Encrypted<String>` derefs to `String`/`&str`. `Encrypted<Vec<T>>`, `Encrypted<HashMap<K, V>>`, `Encrypted<serde_json::Value>` and `Encrypted<YourStruct>` (deriving `db::Json`) store JSON. The social `Token` type fits `Encrypted<Token>`.

Encrypted columns cannot be filtered by value (`User::github_token.eq(..)` does not compile; `is_null()` works). To look up by a secret, store a one-way hash in a separate indexed column.

### 9.4 Re-encrypting after rotation

`token.uses_previous_key()` identifies rows still under an old key; assigning the column in `update!` re-encrypts with the current key. The docs show a `#[command("users:reencrypt-tokens")]` console command iterating `User::query().filter(!User::github_token.is_null()).lazy_by_id(100)`.

---

## 10. Email verification flow

1. Derive `MustVerifyEmail` next to `Authenticatable`. It reads `email` and `email_verified_at` (both already on this project's `User`).
2. Implement `From<&User> for Address` so `mail::to(&user)` works:

```rust
use laravel::mail::Address;

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}
```

3. Three routes behind `Authenticate`, with separate throttle buckets:

```rust
use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;

route.middleware(Authenticate).group(|route| {
    route.get("/verify-email", verification::notice);

    route
        .post("/verify-email", verification::resend)
        .middleware(Throttle::per_minute(6).bucket("verification-resend"));

    route
        .get("/verify-email/{id}/{hash}", verification::verify)
        .middleware(Throttle::per_minute(6).bucket("verification-verify"));
});
```

4. Send the first link at sign-up with the `EmailVerification<User>` extractor: `verification.send_link(&user).await?` queues a `VerificationEmail` with a signed link valid 60 minutes, and does nothing if already verified.

5. Notice and resend handlers. Both take `Authenticated<User>`, check `user.has_verified_email()` (from the `MustVerifyEmail` trait, which must be imported) first, and send an already-verified user on with `Redirect::intended(dashboard::show, ())`. `notice`, marked `#[laravel::auth::page(verification_notice)]`, returns `Response` so one branch can redirect (`.into_response()`) and the other render `inertia::render("auth/VerifyEmail", props! { "email" => &user.email })`. `resend` takes `EmailVerification<User>`, calls `verification.send_link(&user).await?`, and returns `Redirect::back().with("status", "We've sent you a new verification link.")`.

6. Verify handler:

```rust
use laravel::auth::EmailVerification;
use laravel::prelude::*;

#[laravel::auth::page(verify_email)]
pub async fn verify(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    verification.verify().await?;

    Ok(Redirect::intended(dashboard::show, ()).with("status", "Your email is verified."))
}
```

`verify` checks signature and expiry, that the link belongs to the logged-in user at their current email, sets `email_verified_at`, and is idempotent. Guests are sent to login and then back to the link. Expired/tampered → `403` with `laravel::url::InvalidSignature`; another user's or an outdated address → `403` with `laravel::auth::InvalidVerificationLink`. The docs recommend catching both inside the handler (`error.is::<InvalidSignature>() || error.is::<InvalidVerificationLink>()`) and redirecting to `notice` with a status message instead of showing a 403 page; other errors are returned with `Err(error)`.

7. Gate pages with `RequireVerifiedEmail` after `Authenticate`. Unverified browser users go to the notice page; JSON gets `403`. If `User` doesn't derive `MustVerifyEmail`, everyone passes.

8. When a user changes email, set `email_verified_at: None` in the same `update!` and `send_link` again; old links die because they hash the current address.

Customize the email by copying `resources/views/auth/verify-email.html` to `resources/views/vendor/laravel/auth/verify-email.html` (receives `url` and `minutes`), or build your own mailable with `verification.url(&user)?`. Tests use `mail::fake()` and read `mail.queued::<VerificationEmail>()[0].mailable().url`; the project's `UserFactory` already has `.unverified()`.

---

## 11. Password reset flow

Prerequisites: `From<&User> for Address` (as above), a running queue worker (reset mail is queued; `QUEUE_CONNECTION=database` here), and a cache store shared between servers (`CACHE_STORE=database` here) because tokens live in the default cache, not a `password_reset_tokens` table. Reset links use the request host; in production only `APP_URL` and its subdomains are trusted.

Four routes behind `RedirectIfAuthenticated`:

```rust
use laravel::auth::RedirectIfAuthenticated;

route.middleware(RedirectIfAuthenticated).group(|route| {
    route.get("/forgot-password", passwords::show_forgot_password);
    route.post("/forgot-password", passwords::send_reset_link);
    route.get("/reset-password/{token}", passwords::show_reset_password);
    route.post("/reset-password", passwords::reset_password);
});
```

Sending the link with the `Passwords<User>` extractor:

```rust
use laravel::auth::Passwords;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[validate(required, email)]
    email: String,
}

pub async fn send_reset_link(
    passwords: Passwords<User>,
    Valid(form): Valid<ForgotPassword>,
) -> laravel::Result<Redirect> {
    passwords.send_reset_link(&form.email).await?;

    Ok(
        Redirect::back()
            .with("status", "If that email has an account, we've sent it a reset link."),
    )
}
```

Unknown emails return the same outcome (no enumeration); keep the message identical. A second request within 60 seconds is skipped; otherwise the new token replaces the old.

The link opens the `reset_password` page with `{token}` in the path and `email` in the query string (`/reset-password/4Fq…?email=taylor%40laravel.com`). The docs' `show_reset_password` takes `Params(token): Params<String>` and `Query(ResetLink { email }): Query<ResetLink>` (a `#[laravel::query]` struct with a `#[default] email: String`) and renders the form with `token` and `email` as props. The form then posts token, email, password and confirmation:

```rust
use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::prelude::*;

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[validate(required, email)]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn reset_password(
    passwords: Passwords<User>,
    Valid(form): Valid<ResetPassword>,
) -> laravel::Result<Redirect> {
    passwords.reset(&form.email, &form.token, &form.password).await?;

    Ok(redirect!(auth::show_login).with("status", "Your password has been reset."))
}
```

`reset` verifies the single-use, 60-minute token, stores the new hash, returns the user, and logs the user out everywhere else. An invalid token is a validation error on `email` ("This password reset token is invalid."). It does **not** log the user in; to do that, pass the returned user to `auth.login(&user).await?`. `passwords.validate(&email, &token).await?` checks a link without consuming it, so you can show an "expired" page before the form. Custom mail: `send_reset_link_with(&email, async |user, token| { .. })`, queued via `mail::to(&user).queue(..)` so the token is encrypted in the queue.

---

## 12. Social login (`laravel::auth::social`)

Built-in providers: Google, GitHub (including GitHub Enterprise via `GITHUB_URL`), Microsoft (`MICROSOFT_TENANT`: `common` default, `organizations`, `consumers`, or a tenant ID; add the `xms_edov` claim so work accounts count as verified). Credentials come from `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET` and the GitHub/Microsoft equivalents; this project's `.env.example` does not include them yet. The default callback is `/auth/{provider}/callback` on `APP_URL`; override with `*_REDIRECT_URI`. OAuth state is kept in the session, so routes belong in the `web` group.

Schema and model changes: `provider` and `provider_id` nullable columns with a unique index on the pair, and `password` made nullable (`table.string("password").nullable().change()`), so `User.password` becomes `Option<PasswordHash>` and `provider: Option<Provider>`, `provider_id: Option<String>`.

Two routes in a `RedirectIfAuthenticated` group serve every provider through a `{provider}` parameter, and the redirect handler is one line:

```rust
route.middleware(RedirectIfAuthenticated).group(|route| {
    route.get("/auth/{provider}/redirect", social::redirect);
    route.get("/auth/{provider}/callback", social::callback);
});

// src/http/handlers/social.rs
pub async fn redirect(Params(provider): Params<Provider>) -> laravel::Result<Redirect> {
    social::redirect(provider)
}
```

Unknown or unconfigured providers return `404` (the latter logs a warning naming the missing variables). Callback:

```rust
use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::http::handlers::{dashboard, login};
use crate::models::User;

pub async fn callback(
    Params(provider): Params<Provider>,
    auth: Auth<User>,
) -> laravel::Result<Redirect> {
    let profile = social::user(provider).await?;

    let Some(user) = find_or_create_user(&profile).await? else {
        return Ok(
            redirect!(login::show)
                .with("status", "We couldn't confirm your email address."),
        );
    };

    auth.login(&user).remember(true).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

async fn find_or_create_user(profile: &social::User) -> laravel::Result<Option<User>> {
    let linked = User::first_where(
        User::provider.eq(&profile.provider) & User::provider_id.eq(&profile.id),
    )
    .await?;

    if linked.is_some() {
        return Ok(linked);
    }

    let Some(email) = profile.verified_email() else {
        return Ok(None);
    };

    if let Some(mut user) = User::first_where(User::email.eq(email)).await? {
        if user.email_verified_at.is_none() {
            update!(user { password: None, email_verified_at: laravel::now() }).await?;
        }

        if user.provider.is_none() {
            update!(user { provider: &profile.provider, provider_id: &profile.id }).await?;
        }

        return Ok(Some(user));
    }

    // Otherwise create!(User { name, email, email_verified_at: laravel::now(),
    // provider: &profile.provider, provider_id: &profile.id }) and return it.
}
```

Rules the docs stress:

- Look up returning users by `provider` + `provider_id` first, never by email alone.
- Link existing accounts only via `profile.verified_email()`. When linking an account whose email was never verified, clear its password first (an attacker could have pre-registered that email with a chosen password).
- `profile.email` (`Option<Email>` with `.address` and `.verified`) is for display/contact, not linking.
- Cancelled consent → `social::Error::Denied` (`403` if propagated); match on it to redirect to login. `Error::InvalidState` → `403`; `Error::Provider` → `502`.
- Extra scopes/params: `social::provider(Provider::GITHUB).scopes(["repo"]).redirect()`, `social::provider(Provider::GOOGLE).with([("prompt", "select_account")]).redirect()`. `with` panics on reserved params like `state` or `scope`.
- `social::User` fields: `provider`, `id`, `name`, `nickname`, `email`, `avatar`, `token` (`Token { access, refresh, expires_at, scopes }`), `raw`. Store `Token` in `Option<Encrypted<Token>>` if you need the provider's API later.
- Restrict Google to a Workspace domain: `laravel::abort_if(profile.provider == Provider::GOOGLE && profile.raw["hd"] != "example.com", 403)?;`.
- Custom providers: implement `social::Driver` (`authorize_url`, `token_url`, `scopes`, `async fn user(&self, tokens: &Tokens<'_>)`), register with `app.social().extend("gitlab", |config| GitLab { .. })` in `.with_services(..)`; env vars are `GITLAB_CLIENT_ID`/`GITLAB_CLIENT_SECRET` derived from the name. `tokens.user_info(url)` handles OpenID Connect userinfo endpoints.
- Tests: `social::fake().with(Provider::GOOGLE, social::User::fake("google-123").verified_email(..))`, `.unverified_email(..)`, `.denied(Provider::MICROSOFT)`, `social.assert_redirected(Provider::GOOGLE)`.

---

## 13. Where it lives in this project

| Piece | Status in the starter | Where to add / change |
| --- | --- | --- |
| Session guard | **Wired**: `auth.session::<model::Users<User>>()` in `src/app.rs` | Leave as is. |
| `User` model | **Present** with `Authenticatable`, `PasswordHash`, `RememberToken`, `#[serde(skip)]`, `email_verified_at`, `UserFactory` (+ `.unverified()`) | `src/models/user.rs`. Add `#[derive(MustVerifyEmail)]`, `impl From<&User> for Address`, social columns here. |
| `users` + `sessions` tables | **Present** | `database/migrations/0001_01_01_000000_create_users_table.rs`. New columns (`is_admin`, `provider`, `api_token`, `Encrypted` fields) need a new migration in `database/migrations/`. |
| Login / register / logout handlers and pages | **Absent.** `src/routes/web.rs` has only `/` → `welcome::show` and a 404 fallback. No handler carries `#[laravel::auth::page(..)]`. | Add modules under `src/http/handlers/` (e.g. `auth.rs`, `dashboard.rs`, `passwords.rs`, `verification.rs`, `social.rs`), declare them in `src/http/handlers/mod.rs`, route them in `src/routes/web.rs` in `Authenticate` / `RedirectIfAuthenticated` groups. Inertia pages go under `resources/js/pages/auth/`. |
| Password reset / verification | **Absent**, but infrastructure is ready (`MAIL_MAILER=log`, `QUEUE_CONNECTION=database`, `CACHE_STORE=database` in `.env.example`). | Handlers as in sections 10 and 11; run a queue worker to deliver mail. |
| Policies | **None.** No `src/policies/` module. | Beside each model in `src/models/<model>.rs` (model → policy → factory), re-export from `src/models/mod.rs`. A `src/policies/` module is also acceptable per the docs but requires `pub mod policies;` in `src/lib.rs`. |
| Request guard / API tokens | **Absent.** `src/routes/api.rs` exposes only `/version`. | `src/http/guards.rs` with `impl RequestGuard`, protect with `Authenticate::via::<..>()`. Add `sha2`/`hex` to `Cargo.toml`. |
| Inertia shared user | **Not shared.** `HandleInertiaRequests::share` only shares `name` and `status`. | `src/http/middleware/handle_inertia_requests.rs`: add `request.user::<User>()` to the props. |
| `APP_KEY` | Empty in `.env.example` | `laravel key:generate` once per environment. |
| `BCRYPT_ROUNDS` | `12` in `.env.example` | Raise in production if you can afford the latency. |
| Social login env vars | Not present | Add `GOOGLE_CLIENT_ID`/`_SECRET` etc. to `.env.example` and `.env`. |
| Middleware folder | `example_middleware` placeholder + `HandleInertiaRequests` | Suspended-account checks or custom guards go in `src/http/middleware/`. |

---

## 14. Footguns & gotchas for a PHP developer

1. **One guard, one user type.** There is no `auth:admin`. Put `is_admin`/`role` on `User` and check it in a policy (`AdminPolicy`, `before`). Trying to model a second user type for a second guard has no supported path.
2. **Authentication is not authorization, and validation is not authorization.** `Authenticated<User>` only proves someone is logged in. `Valid<T>` with `#[validate(authenticated)]` only proves the same. Every mutating handler on a record needs `authorize` or a `#[validate(authorize(..))]` attribute.
3. **`#[policy]` turns every function into an ability.** A private `fn owns(..)` inside the block becomes `PostPolicy::owns`, callable as an ability. Keep helpers in a separate `impl` block.
4. **Prefer `Access::deny_as_not_found()` across tenants.** A `403` tells an attacker the record exists. Return `404` for other teams' data.
5. **`#[serde(skip)]` is a compile requirement, not hygiene.** `PasswordHash`, `RememberToken` and `Encrypted<T>` have no `Serialize`. If you add `#[model] struct` with such a field and forget the skip, the error is about a missing trait impl on the type, not about security.
6. **Use `Password`, not `String`, for password fields.** Otherwise plain text ends up in `Debug` logs and over-long input produces a 422 from `hash::make` rather than a field error.
7. **`attempt` failures are validation errors, not `false`.** Don't write `if !auth.attempt(..)`. Use `?`, or use `validate()` when you want a branch.
8. **Routes with sessions only.** `login`, `attempt`, `logout`, `update_password` error on `api` routes; use a `RequestGuard` there.
9. **Changing any password hash logs out other devices.** That includes raising `BCRYPT_ROUNDS` (rehash on next login), `passwords.reset`, clearing the password when linking a social account, and updates from console commands.
10. **`Authenticate` without a marked `login` page returns 401** to browsers as well. Mark `#[laravel::auth::page(login)]` as soon as you add the page; mark `home` so `RedirectIfAuthenticated` doesn't fall back to `/`.
11. **Reset tokens live in the cache store, not a table.** `CACHE_STORE=memory` on more than one server breaks resets. This project uses `database`.
12. **Mail is queued.** Verification and reset emails need a running queue worker, even with `MAIL_MAILER=log`.
13. **Email case.** PostgreSQL and SQLite compare text case-sensitively, so `Taylor@` and `taylor@` are different users there. MySQL's default collation treats them as the same. Either way, always `#[transform(lowercase)]` on `email` in login and sign-up forms so stored values match.
14. **`before` is skipped for guests**, so an `Option<&User>` ability still runs for guests even if `before` would deny them.
15. **Async policy `Err` is a 500, not a denial.** Return `Ok(Access::deny(..))` for business rules; reserve `Err` for real failures.
16. **Encrypted columns are opaque to SQL.** `.eq()` doesn't compile on them. Store a hash in a second indexed column for lookups.
17. **Social login: never link by unverified email.** Use `profile.verified_email()`, look up by provider ID first, and clear the password of an unverified pre-existing account before linking.
18. **Changing `APP_CIPHER` after the fact is unrecoverable** even with `APP_PREVIOUS_KEYS`; decide before `key:generate`.
19. **Two Rust-specific compile surprises.** `rate_limit::check(..).await??` needs both question marks (one leaves `TooManyAttempts` as a value), and `can`/`authorize` come from the prelude's `Authorizable` trait, so a "method not found on `User`" error usually means a missing `use laravel::prelude::*;`.
20. **A hidden button is not an authorization check.** Props like `canDelete` are UX; the handler still authorizes.

---

## 15. Doc references

All paths relative to `/home/felipe/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-0.2.0/docs/`.

| Guide | Sections used |
| --- | --- |
| `authentication.md` | `#introduction`, `#your-user-type`, `#registering-a-guard`, `#marking-pages`, `#attempting-a-login`, `#throttling-login-attempts`, `#remembering-users`, `#logging-in-a-user-you-already-have`, `#handling-a-failed-login-yourself`, `#retrieving-the-logged-in-user`, `#protecting-routes`, `#redirecting-guests`, `#pages-for-guests-only`, `#logging-out`, `#logging-out-other-devices`, `#changing-a-password`, `#request-guards`, `#testing` |
| `authorization.md` | `#introduction`, `#writing-policies`, `#denying-with-a-message`, `#abilities-without-a-record`, `#guests`, `#before`, `#asynchronous-checks`, `#checking-abilities`, `#checking-the-current-user`, `#passing-more-arguments`, `#authorizing-a-form`, `#checking-types-other-than-users`, `#sharing-abilities-with-inertia`, `#testing` |
| `verification.md` | `#setting-up-verification`, `#sending-verification-links`, `#verifying-the-email`, `#requiring-a-verified-email`, `#changing-the-email`, `#customizing-the-verification-email`, `#testing` |
| `passwords.md` | `#preparing-your-application`, `#routing`, `#sending-reset-links`, `#resetting-the-password`, `#logging-in-after-a-reset`, `#checking-a-link`, `#customizing-the-reset-email`, `#testing` |
| `hashing.md` | `#configuration`, `#hashing-passwords`, `#password-fields`, `#storing-hashes`, `#verifying-that-a-password-matches-a-hash`, `#determining-if-a-password-needs-to-be-rehashed` |
| `encryption.md` | `#configuration`, `#gracefully-rotating-encryption-keys`, `#encrypting-a-value`, `#decrypting-a-value`, `#encrypting-other-types`, `#encrypting-model-columns`, `#encrypted-lists-and-structs`, `#querying-encrypted-columns`, `#re-encrypting-columns` |
| `social-login.md` | `#configuration`, `#google`, `#github`, `#microsoft`, `#preparing-your-users-table`, `#routing`, `#logging-the-user-in`, `#linking-existing-accounts`, `#when-the-user-cancels`, `#access-scopes-and-optional-parameters`, `#retrieving-user-details`, `#restricting-logins-to-your-organization`, `#adding-providers`, `#reading-profiles-from-the-providers-api`, `#testing` |
| `validation.md` | `#authorizing-the-request`, `#authorizing-with-a-policy` (for `#[validate(anyone/authenticated/authorize(..))]`) |
| `rate-limiting.md` | `#counting-only-some-attempts`, `Throttle::per_minute(..).bucket(..)` |
| `prelude.md` | `#what-the-prelude-includes` (`Authenticated`, `can`/`authorize`) |
| `structure.md` | `#adding-your-own-modules` (`src/policies/`) |

Project files read: `src/app.rs`, `src/models/user.rs`, `src/http/middleware/mod.rs`, `src/http/middleware/handle_inertia_requests.rs`, `src/routes/web.rs`, `src/routes/api.rs`, `src/http/handlers/mod.rs`, `database/migrations/0001_01_01_000000_create_users_table.rs`, `.env.example`, `.agents/skills/auth-and-authorization/SKILL.md`.
