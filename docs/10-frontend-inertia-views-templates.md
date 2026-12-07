# Frontend: Inertia v3 + React, Views, Templates (MiniJinja) & Head Metadata

This document explains how the frontend of this application is wired: how a Rust handler renders an Inertia page, how the React code in `resources/js` receives props, how the MiniJinja root view and other server-rendered templates work, and how `<head>` metadata is built on the server. It is written for someone fluent in Laravel PHP (Blade, Inertia, Vite) who is new to Rust and to the `laravel-rust` crate (0.2.0, imported as `laravel::`). Every API shown here comes from the framework's bundled guides (`inertia.md`, `views.md`, `templates.md`, `head.md` and a few cross-referenced sections); nothing is inferred from Laravel PHP.

---

## 1. Coming from Laravel PHP

### 1.1 Inertia server side

| Laravel PHP | Laravel for Rust (this project) | Notes |
| --- | --- | --- |
| `return Inertia::render('Posts/Index', ['posts' => $posts]);` | `inertia::render("Posts/Index", props! { posts })` returning `Page` | `props!` works like `data!`; a bare identifier is borrowed, `name => value` takes ownership. |
| `Inertia::render('Dashboard')` (no props) | `inertia::render("Dashboard", ())` | Shared props still arrive. |
| `Route::inertia('/about', 'About')` | `route.inertia("/about", "About")` | No handler; only shared props. |
| `HandleInertiaRequests::share()` | `impl inertia::Middleware for HandleInertiaRequests { async fn share(&self, request: &Request) -> laravel::Result<Props> }` | `share` is `async` and may use `?`. |
| `HandleInertiaRequests::$rootView` / `Inertia::setRootView()` | `fn root_view(&self, page: &RootPage<'_>) -> laravel::Result<Html>` on the same trait | Default root view is `resources/views/app.html`. |
| `HandleInertiaRequests::version()` | `fn version(&self) -> Option<String>` | Default: hash of the Vite manifest. |
| `Inertia::defer(fn () => ...)` | `inertia::defer(async move \|\| { ... })` | Chain `.group("name")` and `.rescue()`. |
| `Inertia::optional(...)` (formerly `Inertia::lazy`) | `inertia::optional(async move \|\| { ... })` | Sent only when a partial reload asks for it; pairs with `<WhenVisible>`. |
| Closure prop evaluated at render time | `inertia::lazy(async \|\| { ... })` | Evaluated only when the prop is included in the response. Note the name differs from PHP's old `lazy`. |
| `Inertia::always(...)` | `inertia::always(value)` | |
| `Inertia::merge(...)` | `inertia::merge(value)` | For "load more" lists. |
| Cached-once props | `inertia::once(async \|\| ..)` with `.until(7.days())` / `.fresh_if(cond)` | |
| `Inertia::scroll(...)` | `inertia::scroll_with(async \|\| { paginator })` / `inertia::scroll(paginator)` | For `<InfiniteScroll>`. |
| `Inertia::flash('toast', '...')` | `inertia::flash("toast", "User created!")?` then `Ok(Redirect::back())` | Delivered in the page's `flash` field, read with `usePage().flash`. |
| `redirect()->back()->with('status', '...')` (session flash) | `Redirect::back().with("status", "...")` | Lands in the session; the starter's `share()` copies it to `props.status`. |
| `inertia()->flash(...)->back()` style chaining | Take `inertia: Inertia` as a handler argument: `inertia.flash("toast", "...").back()` returning `HttpResponse` | |
| `Inertia::location($url)` | `inertia::location("https://...")` returning `laravel::Result<HttpResponse>` | External URLs or forced full reloads. |
| `Inertia::encryptHistory()` | `fn configure(&self, config: inertia::Config) -> inertia::Config { config.encrypt_history(true) }` or `.encrypt_history(true)` on `render` | |
| `Inertia::clearHistory()` | `inertia::clear_history()?` | Call on logout. |
| Custom error page via `Exceptions::respond` + `Inertia::render('Error')` | `fn error_page(&self) -> Option<&str> { Some("Error") }` | Component receives `error: { status, message }`. |
| `$response->assertInertia(fn (Assert $page) => $page->component(...)->has(...))` | `.assert_inertia().component("Users/Show").has("user").equals("user.name", "Taylor")` | Plus `scope`, `first`, `each`, `reload_only`, `load_deferred_props`. |
| `resources/js/Pages/` | `resources/js/pages/` (lowercase `p`) | `"Posts/Show"` → `resources/js/pages/Posts/Show.tsx`. |
| `php artisan serve` + `npm run dev` in two terminals | `npm run dev` (or `laravel dev`) runs **server, queue worker and Vite** together | See section 4. |
| SSR: `php artisan inertia:start-ssr`, `bootstrap/ssr/ssr.js` | `INERTIA_SSR=true`, `npm run build:ssr`, `node bootstrap/ssr/app.js` | SSR is off by default; Vite renders pages on demand in development. |
| `@csrf` for Inertia forms | Nothing to do | The `PreventRequestForgery` middleware sets an `XSRF-TOKEN` cookie; the Inertia client sends `X-XSRF-TOKEN` automatically. |

**New, with no direct PHP equivalent:**

- `laravel::head` — a server-side `<head>` builder (title template, Open Graph, Twitter, canonical, JSON-LD) that also feeds Inertia's `head` prop (`serverHead: true` in `app.tsx`).
- Live props — `.live(inertia::on(&event)?)` refreshes a prop when a broadcast event arrives.
- Vite Plus (`vp`) — `vite-plus` wraps Vite and adds `vp check` (lint + format) and `vp build --ssr`. `vite` itself is aliased to `@voidzero-dev/vite-plus-core` in `package.json`.
- `laravel:restarted` DOM event — the shipped `app.tsx` listens for it in dev mode and performs `router.reload()` instead of a full page reload when the Rust server restarts. The framework docs only describe the behaviour ("the browser reloads automatically when your Rust application restarts"); the event name appears only in the app code.
- The Welcome page draws a WebGPU terrain via `vgpu` and a `.wgsl` shader loaded by `@vgpu/wgsl/loader-vite`. It is demo content and can be removed with the `wgslVitePlugin()` entry.

### 1.2 Blade → MiniJinja (`.html` templates)

| Blade | MiniJinja (`resources/views/*.html`) | Notes |
| --- | --- | --- |
| `return view('greeting', ['name' => 'James']);` | `view("greeting", data! { name => "James" })` returning `View` | `view("about", ())` when there is no data. |
| `view('admin.profile')` | `view("admin.profile", ...)` | Same dot notation; `{% extends "layouts.app" %}` also uses dots. |
| `Route::view('/about', 'about')` | `route.view("/about", "about")` | |
| `View::share('key', $v)` | `views.share("key", v)` inside `.with_views(\|views, config\| ...)` in `src/app.rs` | Per-request: `laravel::view::share("user", user)` in a middleware. |
| `{{ $name }}` | `{{ name }}` | Escaped by default in both. |
| `{!! $html !!}` | `{{ html\|safe }}` or pass with `.with_html("body", Html::raw(...))` | |
| `{{-- comment --}}` | `{# comment #}` | |
| `@verbatim ... @endverbatim` | `{% raw %} ... {% endraw %}` | |
| `@json($x)` / `Js::from($x)` | `{{ x\|js }}` (attributes and `<script>`), `{{ x\|tojson }}` | Never `tojson` inside a double-quoted attribute. |
| `@if / @elseif / @else / @endif` | `{% if %} / {% elif %} / {% else %} / {% endif %}` | |
| `@isset($x)` / `@empty` | `{% if x is defined %}` / `{% if not x %}` | Referencing an undefined variable is an error, not an empty string. |
| `@foreach ... @endforeach`, `@forelse ... @empty` | `{% for u in users %} ... {% else %} ... {% endfor %}` | |
| `$loop->index`, `$loop->first` | `loop.index0`, `loop.first` | `loop.index` is 1-based. |
| `@extends('layouts.app')` + `@section`/`@yield` | `{% extends "layouts.app" %}` + `{% block content %}...{% endblock %}` | |
| `@parent` | `{{ super() }}` | |
| `@include('partials.nav', ['x' => 1])` | `{% include "partials.nav" %}` inside `{% with x = 1 %}` | `{% include "..." ignore missing %}` to skip silently. |
| `<x-button>` components, `$attributes->merge([...])` | `{% macro button(attrs={}) %}` + `{{ attributes(attrs).merge(type="button", class=[...]) }}` | Import with `{% import "components" as ui %}` or `{% from "components" import button %}`. |
| `{{ $slot }}` | `{{ caller() }}` inside a macro invoked with `{% call ui.card("Title") %} ... {% endcall %}` | |
| `@php ... @endphp` | **No equivalent.** Compute in the handler. | |
| `@push` / `@stack`, `@once` | **Not documented.** Use blocks + `{{ super() }}`. | |
| `@auth` / `@guest` / `@can` | **No directives.** Share the user or a boolean (`view::share`, `data!`) and use `{% if user %}`. | |
| `@env` / `@production` | **Not documented.** | |
| `@vite(['resources/js/app.tsx'])` | `{{ vite("resources/js/app.tsx") }}` (plus `{{ vite_react_refresh() }}` for React) | Every entry must be in `vite.config.ts` `input`. |
| `@inertiaHead` / `@inertia` | `{{ inertia_head }}` / `{{ inertia }}` | Only in the root view. |
| `@csrf` | `{{ csrf_field() }}` | `csrf_token()` for the raw string. |
| `@method('DELETE')` | `<input type="hidden" name="_method" value="DELETE">` | No helper. |
| `@error('email') ... @enderror`, `old('email')` | `{% if error("email") %}{{ error("email") }}{% endif %}`, `old("email", user.email)` | Also an `errors` map for summaries. |
| `session('status')` | `session("status")` | Requires the `web` group. |
| `route('posts.show', $post)` | `route("posts::show", post)` | Routes are named after the **handler path**, not a string name. |
| `url('/about')`, `asset('x.css')` | `url("/about")`; `vendor_asset("pkg", "x.css")` for package assets | No plain `asset()` helper is documented; app assets go through `vite(...)`. |
| `config('app.name')` | `app_name`, `app_url` are always available | |
| Blade compiled to `storage/framework/views` | Compiled on first render and cached in memory outside debug mode | Templates are read from disk at runtime, so deploy `resources/views/`. |

---

## 2. Concepts

### 2.1 The Inertia middleware

Everything Inertia-related is configured on one struct that implements `inertia::Middleware`. All trait methods have defaults, so you override only what you need. This is the project's current file:

```rust
// src/http/middleware/handle_inertia_requests.rs
use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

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

It is appended to the `web` middleware group in `src/app.rs`:

```rust
.with_middleware(|middleware, _| {
    middleware.web(|web| {
        web.append(inertia::middleware(HandleInertiaRequests))
            .append(example_middleware);
    });
})
```

Inertia works only on routes that run this middleware. Calling `inertia::render` on an `api` route returns a server error.

The trait's other methods:

| Method | Purpose |
| --- | --- |
| `async fn share(&self, request: &Request) -> laravel::Result<Props>` | Props every page receives. |
| `fn error_page(&self) -> Option<&str>` | Component rendered for errors (`"Error"` → `resources/js/pages/Error.tsx`). |
| `fn root_view(&self, page: &RootPage<'_>) -> laravel::Result<Html>` | Use another template: `page.view("layouts.inertia").render()`. |
| `fn version(&self) -> Option<String>` | Custom asset version (default: manifest hash). |
| `fn configure(&self, config: inertia::Config) -> inertia::Config` | e.g. `config.encrypt_history(true)`. |

### 2.2 The root view

The first visit receives a full HTML document; later visits receive JSON. The document is a normal MiniJinja view, `resources/views/app.html`:

```html
<!DOCTYPE html>
<html lang="en">
    <head>
        <meta charset="utf-8">
        <meta name="viewport" content="width=device-width, initial-scale=1">
        <link rel="preconnect" href="https://fonts.bunny.net">
        <link rel="stylesheet" href="https://fonts.bunny.net/css?family=instrument-sans:400,500,600|instrument-serif:400,400i">

        {{ vite_react_refresh() }}
        {{ vite("resources/js/app.tsx", "resources/js/pages/" ~ page.component ~ ".tsx") }}
        {{ inertia_head }}
    </head>
    <body class="antialiased">
        {{ inertia }}
    </body>
</html>
```

| In the root view | Renders |
| --- | --- |
| `{{ inertia }}` | The root element Inertia mounts into. |
| `{{ inertia_head }}` | The page's head metadata (see 2.13). |
| `{{ page }}` | The page object: `component`, `props`, `url`, `version`. The template above uses `page.component` to preload the page module. |
| `{{ vite(...) }}` | Script/stylesheet tags for Vite entries. |
| `{{ vite_react_refresh() }}` | React Fast Refresh while the dev server runs. |

The root view has access to data shared with every view and may `{% extends %}` a layout. To pass a value only to the root template (not as a prop):

```rust
inertia::render("Dashboard", ()).with_view_data("theme", "dark")
```

Outside debug mode the root view and Vite manifest are cached at startup, so restart the binary after `npm run build`.

### 2.3 Rendering pages and props

```rust
use laravel::inertia::{self, Page, props};

use crate::models::User;

pub async fn show(user: User) -> Page {
    inertia::render("Users/Show", props! { user })
}
```

`"Users/Show"` renders `resources/js/pages/Users/Show.tsx`. The project's only handler today:

```rust
// src/http/handlers/welcome.rs
use laravel::inertia::{self, Page, props};

pub async fn show() -> Page {
    inertia::render("Welcome", props! { laravelVersion => laravel::VERSION })
}
```

**`props!` rules**

- A bare identifier (`user`) is borrowed; `name => value` takes ownership unless you write `&value`.
- Keys keep the exact casing you type: `can_edit` stays `can_edit`. For camelCase write `canEdit => can_edit` (as `welcome.rs` does with `laravelVersion`).
- Quote keys that are not Rust identifiers: `"auth.permissions" => ["edit"]`.
- Conditionals are allowed inside the macro; a prop in a false branch is **omitted**, not sent as `null`:

```rust
inertia::render("Users/Show", props! {
    user,
    if user.is_admin {
        can_edit => true,
    }
    if let Some(team) = &user.team {
        team,
    }
})
```

- When one branch returns a prop helper and the other nothing, use `inertia::null()` so both branches have type `Prop`:

```rust
user => if let Some(user) = user {
    inertia::once(async move || user)
} else {
    inertia::null()
},
```

**Typed props** — any `Serialize` struct works instead of the macro. serde does the serialization, so `#[serde(rename_all = "camelCase")]` and `#[serde(skip)]` apply:

```rust
#[derive(Serialize)]
struct ShowProps {
    user: User,
    can_edit: bool,
}

inertia::render("Users/Show", ShowProps { user, can_edit: true })
```

Every prop is visible in the browser. Send only what the page needs and mark private model fields `#[serde(skip)]`. `PasswordHash` and `RememberToken` do not implement `Serialize`, so they can never leak by accident.

On the React side, type the props to match:

```tsx
// resources/js/pages/Posts/Show.tsx
type Post = { id: number; title: string; body: string };

export default function Show({ post }: { post: Post }) {
    return (
        <article>
            <h1>{post.title}</h1>
            <p>{post.body}</p>
        </article>
    );
}
```

### 2.4 Shared data

Return it from `share`. It runs on **every** request before the handler, so keep it lean. Logged-in user example from the guide:

```rust
use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::User;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;

        Ok(props! {
            auth => json!({ "user": user }),
        })
    }
}
```

If a shared prop is expensive or the handler may change it (cart count in the session), wrap it in `inertia::lazy` so it evaluates after the handler. A lazy closure cannot borrow `request`; clone the `Session` handle:

```rust
async fn share(&self, request: &Request) -> laravel::Result<Props> {
    let session = request.session()?.clone();

    Ok(props! {
        cartCount => inertia::lazy(async move || {
            session.get::<Vec<String>>("cart").unwrap_or_default().len()
        }),
    })
}
```

Because `share` reads the user before the handler runs, always redirect after login/logout so the next page gets fresh shared data.

### 2.5 Deferred, optional, lazy and other props

**Deferred** (`inertia::defer`): omitted from the first response and fetched automatically right after mount. Callbacks run after the handler returns, so they must be `async move` and own what they capture:

```rust
pub async fn show(user: User) -> Page {
    let user_id = user.id;

    inertia::render("Users/Show", props! {
        user,
        posts => inertia::defer(async move || {
            Post::query().filter(Post::user_id.eq(user_id)).get().await
        })
        .group("posts")
        .rescue(),
    })
}
```

```tsx
import { Deferred } from "@inertiajs/react";

export default function Show({ user, posts }: { user: User; posts?: Post[] }) {
    return (
        <Deferred data="posts" fallback={<div>Loading posts...</div>}>
            <ul>{posts?.map((post) => <li key={post.id}>{post.title}</li>)}</ul>
        </Deferred>
    );
}
```

Note the `posts?: Post[]` — deferred props are `undefined` on first render. `.group()` splits slow props into a parallel request; `.rescue()` keeps one failing prop from sinking the others.

**Load when visible** (`inertia::optional` + `<WhenVisible data="comments" fallback={...} buffer={500}>`): sent only when a partial reload requests it; `<WhenVisible>` requests it when the element scrolls into view.

**The full helper table**

| Prop | Behaviour |
| --- | --- |
| `inertia::lazy(async \|\| { .. })` | Evaluated only when included in the response. |
| `inertia::optional(..)` | Sent only when a partial reload explicitly requests it. |
| `inertia::always(value)` | Included in every response, even partial reloads that did not ask. |
| `inertia::merge(value)` | Appended to the existing client value ("load more"). |
| `inertia::once(..)` | Resolved once and cached client-side; `.until(7.days())`, `.fresh_if(cond)`. |
| `inertia::scroll_with(async \|\| { .. })` / `inertia::scroll(paginator)` | Paginator for `<InfiniteScroll>`. |

Chain `.when(condition, |prop| ..)` on any prop. Callbacks may return `laravel::Result` and use `?`; `or_abort` works inside them too.

**Partial reloads** are driven by the client: `router.reload({ only: ['posts'] })`. Only the requested props' closures run, which is why `scroll_with`/`lazy` are preferred over eagerly fetched values when a page has several props. A partial reload also omits the `head` prop so the current `<head>` stays as is.

### 2.6 Links and prefetching

```tsx
import { Link } from "@inertiajs/react";

<Link href="/dashboard" prefetch>Dashboard</Link>
<Link href="/dashboard" prefetch="mount" cacheFor="1m">Dashboard</Link>
<Link href="/logout" method="post" as="button">Log out</Link>
```

Use `<Link>` instead of `<a>` for internal navigation. Non-GET links need `as="button"`. Prefetch fires after a 75 ms hover by default; in a handler `request.prefetch()` tells you the visit is a prefetch so you can skip side effects such as view counters.

### 2.7 Forms, validation errors, flash and redirects

Prefer `<Form>`; reach for `useForm` only when you need programmatic control; never submit a raw `<form>` without Inertia (project skill rule).

```tsx
import { Form } from "@inertiajs/react";

export default function CreatePost() {
    return (
        <Form action="/posts" method="post">
            {({ errors, processing }) => (
                <>
                    <input type="text" name="title" placeholder="Title" />
                    {errors.title && <p>{errors.title}</p>}

                    <textarea name="body" placeholder="Write your post..." />
                    {errors.body && <p>{errors.body}</p>}

                    <button type="submit" disabled={processing}>
                        {processing ? "Publishing..." : "Publish"}
                    </button>
                </>
            )}
        </Form>
    );
}
```

```tsx
import { useForm } from "@inertiajs/react";

const { data, setData, post, processing, errors } = useForm({ title: "", body: "" });

function submit(event: React.FormEvent) {
    event.preventDefault();
    post("/posts");
}
```

Server side, validate with `Valid<T>` and return a redirect:

```rust
use laravel::model::create;
use laravel::prelude::*;

use crate::models::{Post, User};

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

**Validation errors**: when `Valid<T>` fails, the framework redirects back and populates the page's `errors` prop; `<Form>`/`useForm` show them and keep the input. For an error validation rules did not catch:

```rust
use laravel::validation::invalid;

invalid!(name => "This name is already in use.");
```

**Flash** (one-off message that does not reappear on back navigation):

```rust
pub async fn store() -> laravel::Result<Redirect> {
    inertia::flash("toast", "User created!")?;

    Ok(Redirect::back())
}

// or on a rendered page:
inertia::render("Users/Index", props! { users }).flash("toast", "Welcome back!")

// or chained, with `Inertia` as a handler argument:
use laravel::inertia::{HttpResponse, Inertia};

pub async fn update(inertia: Inertia) -> HttpResponse {
    inertia.flash("toast", "User updated!").back()
}
```

Read it in a layout; flash values are typed `unknown`, so narrow first:

```tsx
import { usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

export default function Layout({ children }: { children: ReactNode }) {
    const { toast } = usePage().flash;

    return (
        <main>
            {typeof toast === 'string' && <div role="status">{toast}</div>}
            {children}
        </main>
    );
}
```

**Session flash vs Inertia flash.** `Redirect::back().with("status", "...")` writes to the **session**. The starter's `share()` reads `session.get::<String>("status")` and exposes it as `props.status` (not in `flash`). That path exists mainly for responders that run before `HandleInertiaRequests` (see 2.9).

**Redirects**: use `Redirect` as usual. After `PUT`/`PATCH`/`DELETE`, `302` is converted to `303` automatically. For an external URL or forced full reload:

```rust
use laravel::inertia::{self, HttpResponse};

pub async fn billing() -> laravel::Result<HttpResponse> {
    inertia::location("https://billing.stripe.com/p/session/test_123")
}
```

### 2.8 Polling and live props

```tsx
import { usePoll } from "@inertiajs/react";

usePoll(5000);
const { start, stop } = usePoll(5000, { only: ["notifications"] }, { autoStart: false });
```

Live props refresh when a broadcast event arrives:

```rust
#[derive(Event)]
#[event(broadcast(private = "orders.{order_id}"))]
pub struct OrderUpdated {
    pub order_id: i64,
}

pub async fn show(Params(order_id): Params<i64>) -> laravel::Result<Page> {
    Ok(inertia::render("Orders/Show", props! {
        order => inertia::lazy(async move || Order::find(order_id).await)
            .live(inertia::on(&OrderUpdated { order_id })?),
    }))
}
```

Variants: `inertia::on_channel::<OrderUpdated>(Channel::private("orders")?)` to listen on one channel, `.throttle(5.seconds())`, and `broadcast_props` on a custom `Broadcast` impl to push values without a round trip. The client needs `@inertiajs/react` 3.11+ and `live: echo()` in `createInertiaApp`; this project does not configure that yet. `merge` props cannot be live.

### 2.9 Error pages and expired pages

`error_page()` returning `Some("Error")` makes every error on a `web` route render `resources/js/pages/Error.tsx` with an `error: { status, message }` prop plus shared props (treat shared props as optional there — any that fail to resolve are omitted). The project's component:

```tsx
interface Props {
    error: { status: number; message: string };
}

export default function Error({ error }: Props) {
    return (
        <div className="flex min-h-screen items-center justify-center bg-white px-6 text-[#1b1b18]">
            <main className="flex items-center gap-4 text-[#706f6c]">
                <span className="border-r border-[#1b1b18]/10 pr-4 text-lg font-medium text-[#1b1b18]">
                    {error.status}
                </span>
                <p className="text-sm">{error.message}</p>
            </main>
        </div>
    );
}
```

Unmatched URLs do not run route middleware, so `src/routes/web.rs` ends with a fallback that raises 404 inside the `web` group:

```rust
route
    .fallback(async || laravel::abort(404))
    .without_middleware::<PreventRequestForgery>();
```

(The guide shows the fallback without `.without_middleware::<PreventRequestForgery>()`; the project adds it so unknown POSTs produce a 404 rather than a 419.)

Rendering a specific error type as a dedicated page uses `request.inertia()?.render(...)` inside `.with_errors(|errors, _| errors.status::<CardDeclined>(402).render(...))`; `request.inertia()` is `None` off the `web` group, so `?` falls back to default rendering.

**419 Page Expired**: CSRF runs before `HandleInertiaRequests`, so a failed token shows the built-in 419 page in a modal. To redirect back with a notice instead, register a responder:

```rust
Application::configure()
    .with_errors(|errors, _| {
        errors.respond(|response, _error, request| {
            if response.status() == 419 && request.header("X-Inertia").is_some() {
                return Redirect::back()
                    .status(303)
                    .with("status", "The page expired. Please try again.")
                    .into_response();
            }

            response
        });
    })
```

Keep both the `X-Inertia` check and the explicit `303`. This is why the starter's `share()` exposes `status` from the session.

### 2.10 History encryption

```rust
impl inertia::Middleware for HandleInertiaRequests {
    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}
```

Then call `inertia::clear_history()?` on logout. Per page: `inertia::render("Billing/Invoices", props! { invoices }).encrypt_history(true)`. Requires HTTPS or `localhost`.

### 2.11 Asset versioning

By default the version is a hash of the Vite manifest, so a deploy with new assets triggers a full reload on the next visit. Override if needed:

```rust
fn version(&self) -> Option<String> {
    Some(env!("CARGO_PKG_VERSION").to_owned())
}
```

### 2.12 Server-side rendering

- Off by default. Enable with `INERTIA_SSR=true` in `.env`.
- In development, Vite renders pages on demand.
- In production: `npm run build:ssr` (runs `vp build && vp build --ssr`), then run `node bootstrap/ssr/app.js` (`npm run ssr`) next to the Rust binary. Outside debug mode the bundle's presence is checked once at startup.
- If the SSR server is unreachable or a page fails, the framework falls back to client-side rendering.
- Deploy `bootstrap/ssr/` alongside `public/`, `resources/views/` and `storage/`.

The project has no separate SSR entry file; the `@inertiajs/vite` plugin and `vp build --ssr` handle the SSR bundle from `resources/js/app.tsx`.

### 2.13 Head metadata

`laravel::head` builds `<head>` tags on the server for both views and Inertia pages. In Inertia the root view renders `{{ inertia_head }}`, and the same tags travel in a `head` prop so the client updates `<head>` on navigation. `app.tsx` enables this:

```tsx
void createInertiaApp({
    serverHead: true,
    progress: { color: '#F53003' },
});
```

Do not add Inertia's client-side `title` callback; the server applies the title template. Reserve Inertia's `<Head>` component for tags the server does not render — if both set `<title>`, the client overwrites it after hydration while crawlers see the server's.

**Per-page metadata** — call `head::merge` in a handler (or middleware) before returning; later calls override earlier ones:

```rust
use laravel::head::{self, Head, OgImage, OgType};
use laravel::prelude::*;
use laravel::view::View;

pub async fn show(product: Product) -> laravel::Result<View> {
    head::merge(
        Head::new()
            .title(&product.name)
            .og_type(OgType::Website)
            .og_image(OgImage::new(&product.image_url).alt(&product.image_alt).size(1200, 630)),
    );

    if product.published_at.is_none() {
        head::merge(Head::new().hidden_from_robots());
    }

    Ok(view("products.show", data! { product }))
}
```

`head::merge` accepts `Into<Head>`, so `impl From<&Product> for Head` lets you write `head::merge(&product)`. The same call works before `inertia::render(...)`.

**Defaults** in `src/app.rs` (this project does not configure `with_head` yet):

```rust
use laravel::head::{Head, OgType, Robots, TwitterCard};

Application::configure()
    .with_head(|head, config| {
        head.defaults(
            Head::new()
                .description("Build something great.")
                .canonical()
                .og_type(OgType::Website)
                .og_site_name(&config.app.name)
                .twitter_card(TwitterCard::SummaryLargeImage),
        );

        head.errors(Head::new().robots([Robots::NoIndex, Robots::Follow]));
        head.error(404, Head::new().description("The page you are looking for could not be found."));
    })
```

**Titles**: template is `%s · {app name}` by default. `title_template("%s | Name")` changes it; `exact_title("...")` bypasses it; pages without a title render the app name alone.

**Routes**: `route.view("/contact", "contact").with_head(Head::new().title("Contact Us"))`, also on groups.

**Layer order** (lowest → highest): app name fallback → `head.defaults` → group then route `with_head` → each `head::merge` in call order → on errors, the status reason then `head.errors`/`head.error`. Single-value tags take the highest layer; OG images/videos/audio from a page replace the defaults' ones.

**Other helpers**: `canonical_with_query(["page"])`, `canonical_url(..)`, `theme_color`, `theme_color_for(Media::Dark, ..)`, `icon(Icon::new(..).mime(ImageType::Svg))`, `apple_touch_icon`, `manifest`, `preconnect`, `preload(.., Preload::Font)`, `alternate`, `feed(Feed::atom(..))`, `meta(name, content)`, `link(Link::new(rel, href).attr(..))`, `paginated(&paginator)` (prev/next links), and `.schema(Product::new()...)` / `Breadcrumbs` / `Thing::new("Recipe")` for JSON-LD.

Once a page has any OG tag, `og:title`/`og:description` fall back to title/description; Twitter tags fall back to OG. Relative image paths become absolute URLs.

### 2.14 Testing Inertia pages and the head

```rust
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_user_page_shows_the_user(app: Application) {
    app.get("/users/1")
        .await
        .assert_inertia()
        .component("Users/Show")
        .has("user")
        .equals("user.name", "Taylor")
        .missing("user.password");
}
```

`component(...)` also verifies that the page file exists in `resources/js/pages`. Other assertions: `url`, `version`, `has_any(&[..])`, `satisfies(path, |v: T| ..)`, `contains`, `has_count`, `has_count_in(path, 1..=3)`, `deferred(group, &[..])`, `flash`/`has_flash`/`missing_flash`, and scoping:

```rust
app.get("/posts")
    .await
    .assert_inertia()
    .has_count("posts", 2)
    .first("posts", |post| {
        post.equals("title", "Hello")
            .satisfies("views", |views: u64| views > 10)
            .scope("author", |author| author.equals("name", "Taylor").etc())
    })
    .each("posts", |post| post.has("id").missing("author.email").etc());
```

A scope fails if a prop goes unasserted unless you end with `.etc()`. Partial reloads and deferred loading:

```rust
let page = app.get("/posts/1").await.assert_inertia();
page.missing("reviews");
page.reload_only(&["reviews"]).await.has_count("reviews", 3);
page.reload_except(&["reviews"]).await.has("post").missing("reviews");

let page = app.get("/dashboard").await.assert_inertia();
page.missing("stats").deferred("default", &["stats"]);
page.load_deferred_props().await.has("stats.visits");
page.load_deferred_groups(&["sidebar"]).await.has("teams");
```

Head assertions work on views and Inertia pages alike:

```rust
app.get("/products/1")
    .await
    .assert_head()
    .title("Trail Running Shoes · Laravel")
    .meta("og:title", "Trail Running Shoes · Laravel")
    .link("canonical", "http://localhost/products/1")
    .schema("Product")
    .missing("robots");
```

The project's existing test is minimal (`tests/welcome.rs`: `app.get("/").await.assert_ok()`); a stronger version would be `.assert_inertia().component("Welcome").has("laravelVersion")`.

### 2.15 Views (server-rendered templates)

Views are `.html` files under `resources/views`, rendered by MiniJinja, with automatic HTML escaping.

```rust
use laravel::prelude::*;
use laravel::view::View;

pub async fn show() -> View {
    view("greeting", data! { name => "James" })
}

pub async fn index() -> laravel::Result<View> {
    let users = User::all().await?;
    Ok(view("users.index", data! { users, title => "Users" }))
}
```

- `data!` mirrors `props!`: bare identifiers or `name => value`. A `Serialize` struct also works and lets the compiler check that every handler supplies all fields.
- Nested directories use dots: `resources/views/admin/profile.html` → `view("admin.profile", ...)`.
- A missing view **or a missing variable** is a 500; in debug mode the error page points at the template line.
- `laravel::view::exists("admin.profile")` checks existence.
- `.render()?` gives an `Html`; `.into_string()` gives a `String` (e.g. to store a report).
- `.with_html("body", Html::raw(markdown::to_html(&post.body)))` passes trusted markup; never wrap untrusted input in `Html::raw`.
- `.fragment("results")` / `.fragment_if(cond, "results")` render one named `{% block %}` — useful for HTMX-style partial updates.

**Sharing with all views**:

```rust
.with_views(|views, config| {
    views.share("support_email", config.mail.from.email());
})
```

Per request, inside a middleware: `laravel::view::share("user", user);`. Precedence: data passed to `view()` → request-shared → globally shared.

**Package/embedded views**: a package (or your own crate) embeds templates in the binary and registers a namespace:

```rust
impl ServiceProvider for BillingServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.views().namespace("billing", laravel::embed!("resources/views"));
    }
}
```

Referenced as `billing::invoice`; override by placing `resources/views/vendor/billing/invoice.html`. `namespace` also accepts a plain directory (`views.namespace("mail", "resources/mail")`). Other extensions can be served by implementing `laravel::view::Engine` and registering `app.views().engine("md", Markdown)`.

**Reloading/deploying**: debug mode re-reads templates per render; otherwise they compile on first render and are cached until restart. `resources/views/` must ship next to the binary.

**Testing views**: `.assert_view_is("users.index").assert_view_has("users.0.name", "Taylor").assert_view_where("users", |users: Vec<User>| users.len() == 1)`; `assert_see` for rendered HTML.

### 2.16 Template syntax essentials

```html
{# resources/views/layouts/app.html #}
<!DOCTYPE html>
<html lang="en">
    <head>
        <meta charset="utf-8">
        <meta name="viewport" content="width=device-width, initial-scale=1">
        {{ head() }}
        {{ vite("resources/css/app.css") }}
    </head>
    <body>
        {% block sidebar %}
            <nav><a href="{{ url("/users") }}">Users</a></nav>
        {% endblock %}

        {% block content %}{% endblock %}
    </body>
</html>
```

```html
{# resources/views/users/index.html #}
{% extends "layouts.app" %}

{% block sidebar %}
    {{ super() }}
    <p>Filter users by role.</p>
{% endblock %}

{% block content %}
    {% if session("status") %}<div class="alert">{{ session("status") }}</div>{% endif %}

    <ul>
        {% for user in users if user.active %}
            <li class="{{ loop.cycle('odd', 'even') }}">{{ user.name|title }}</li>
        {% else %}
            <li>No users.</li>
        {% endfor %}
    </ul>

    <form method="POST" action="{{ route("users::store") }}">
        {{ csrf_field() }}
        <input name="email" value="{{ old("email") }}" class="{{ "invalid" if error("email") }}">
        {% if error("email") %}<p class="error">{{ error("email") }}</p>{% endif %}
        <button type="submit">Save</button>
    </form>
{% endblock %}
```

Key points for Blade users:

- Undefined variables throw; use `{% if x is defined %}` or `{{ x|default(app_name) }}`.
- `is defined` is true for `None`; combine: `{% if user is defined and user is not none %}`.
- Lists/maps print as debug (`["a", "b"]`); use `|join(", ")`, and `|items` to iterate maps.
- `{% set %}`, `{% set x %}...{% endset %}`, `{% with a = 1 %}`, `namespace(paid=0)` for accumulating in loops.
- Whitespace control with `{%-` / `-%}`.
- `{{ debug() }}` dumps the whole context.
- `{{ vite(...) }}` entry points must appear in `vite.config.ts` `input`; if you load `resources/css/app.css` directly from a server-rendered layout, add it to `input` (currently only `resources/js/app.tsx` is listed and it imports the CSS).

**Framework-added template functions and filters** (beyond stock MiniJinja):

| Function | Purpose |
| --- | --- |
| `vite(..)`, `vite_react_refresh()`, `vendor_asset(ns, path)` | Asset tags. |
| `url(path)`, `route("handler::path", args.., key=value)` | URLs; route names are handler paths as `route:list` prints them (`posts::show`). Ambiguity is a render error. |
| `head()` | Head metadata (views only; Inertia uses `inertia_head`). |
| `csrf_field()`, `csrf_token()` | CSRF (web group only). |
| `error(field, form=..)`, `old(field, fallback)`, `errors` map | Validation state after redirect back. |
| `session(key)` | Session read (web group only). |
| `csp_nonce()` | Per-request nonce after `view::use_csp_nonce(&nonce)` in a middleware. |
| `feature(..)` | Feature flags. |
| `attributes(attrs).merge(..)`, `.only`, `.except`, `.has`, `.get` | Component attribute bags for macros. |

| Filter | Purpose |
| --- | --- |
| `js` | Safe serialization for `<script>` and quoted attributes. |
| `date(format, tz=..)`, `for_humans`, `compact_for_humans` | Date formatting from ISO strings serialized by models. |
| `safe`, `escape`/`e`, `tojson`, `pprint`, `default`/`d` | Output control. |

Custom filters/functions are registered in `with_views`:

```rust
.with_views(|views, _| {
    views.minijinja(|environment| {
        environment.add_filter("money", |cents: i64| format!("${}.{:02}", cents / 100, cents % 100));
        environment.add_function("year", || laravel::now().year());
    });
})
```

MiniJinja is re-exported at `laravel::view::minijinja`.

---

## 3. Where it lives in this project

### 3.1 The `resources/` tree

```
resources/
├── css/
│   └── app.css                 Tailwind v4 entry: @import 'tailwindcss'; @source; @theme fonts
├── images/
│   ├── laravel.svg             imported by Welcome.tsx (Vite bundles it)
│   └── sky.webp                fallback background when WebGPU is unavailable
├── js/
│   ├── app.tsx                 createInertiaApp({ serverHead: true, progress }) + laravel:restarted listener
│   ├── pages/
│   │   ├── Error.tsx           error_page() component: { error: { status, message } }
│   │   └── Welcome.tsx         inertia::render("Welcome", props! { laravelVersion })
│   └── welcome/
│       ├── terrain.ts          vgpu WebGPU terrain (demo)
│       └── terrain.wgsl        shader, loaded via @vgpu/wgsl/loader-vite
└── views/
    └── app.html                Inertia root view (vite_react_refresh, vite, inertia_head, inertia)
```

Directories the project skill expects you to create as the app grows (none exist yet):

- `resources/js/components/` — reusable components.
- `resources/js/layouts/` — persistent layouts (where `usePage().flash` toasts belong).
- `resources/js/types/` — shared TypeScript types. Types used by one page stay in that page file.
- `resources/views/layouts/`, `resources/views/errors/` — only if you add server-rendered views or HTML error views for non-Inertia routes.

`tsconfig.json` maps `@/*` → `./resources/js/*`, includes `vite/client`, `node` and `@vgpu/wgsl/wgsl-types` type packages, and uses `jsx: react-jsx` with `strict: true`.

### 3.2 `vite.config.ts`

```ts
import { defineConfig, lazyPlugins } from 'vite-plus';

export default defineConfig({
    lint: { ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**'],
            options: { denyWarnings: true, typeAware: true, typeCheck: true } },
    fmt:  { printWidth: 120, tabWidth: 4, singleQuote: true, ignorePatterns: ['**/*.md', 'resources/views/**'] },
    plugins: lazyPlugins(() => [
        laravel({ input: 'resources/js/app.tsx', refresh: ['resources/views/**'], detectTls: false }),
        inertia(),
        react(),
        tailwindcss(),
        wgslVitePlugin(),
    ]),
    server: { host: 'localhost', watch: { ignored: ['**/storage/**', '**/target/**'] } },
});
```

| Plugin | Role |
| --- | --- |
| `laravel-vite-plugin` | Writes the manifest `vite(...)` reads, serves dev assets, full-reloads on `resources/views/**` changes. `detectTls: false` because the Rust server speaks HTTP locally. Add entries to `input` if a template loads them directly. |
| `@inertiajs/vite` | Inertia v3 integration (page resolution/SSR build support for `createInertiaApp` without a hand-written `resolve`). |
| `@vitejs/plugin-react` | React Fast Refresh (`{{ vite_react_refresh() }}`). |
| `@tailwindcss/vite` | Tailwind v4 — configuration lives in `app.css`, not a JS config. |
| `@vgpu/wgsl/loader-vite` | Imports `.wgsl` shaders as modules (Welcome demo only). |

The `lint`/`fmt` blocks configure Vite Plus's `vp check`.

### 3.3 npm scripts

| Script | What it runs |
| --- | --- |
| `npm run dev` | `concurrently` with three named processes: `dev:server` (`nodemon` watching `src`, `database/migrations`, `database/schema`, `Cargo.*`, `.env` → `cargo run`), `dev:queue` (same watch → `cargo run -- queue:work`), `dev:vite` (`vp dev`). Equivalent to `laravel dev`. |
| `npm run build` | `vp build` → `public/build/` + manifest. |
| `npm run build:ssr` | `vp build && vp build --ssr` → also `bootstrap/ssr/`. |
| `npm run ssr` | `node bootstrap/ssr/app.js`. |
| `npm run types:check` | `tsc --noEmit`. |
| `npm run check` / `check:fix` | `vp check` lint + format (type-aware, warnings denied). |

Save a `.rs` file while `npm run dev` runs → nodemon restarts the server → the Vite dev server tells the browser → `app.tsx` catches `laravel:restarted`, calls `event.preventDefault()` and `router.reload()` so the page refreshes its props without a full reload. Template edits in `resources/views/` trigger a full reload through the `refresh` option.

### 3.4 Backend files

| File | Role |
| --- | --- |
| `src/app.rs` | Registers `inertia::middleware(HandleInertiaRequests)` on the `web` group. No `with_views` or `with_head` yet. |
| `src/http/middleware/handle_inertia_requests.rs` | Shared props (`name`, `status`), `error_page()`. |
| `src/http/handlers/welcome.rs` | The only page handler. |
| `src/routes/web.rs` | `route.get("/", welcome::show)` and the 404 fallback. |
| `tests/welcome.rs` | HTTP test for `/`. |

---

## 4. Footguns & gotchas for a PHP developer

1. **Page name → file path, case sensitive.** `inertia::render("Posts/Index", ..)` must match `resources/js/pages/Posts/Index.tsx` exactly. The directory is lowercase `pages`, unlike Laravel PHP's `Pages`. `assert_inertia().component(..)` checks the file exists — use it.
2. **Props are public.** Everything in `props!` or a `Serialize` struct goes to the browser. Mark sensitive fields `#[serde(skip)]`; pass summaries, not whole models.
3. **No automatic camelCase.** `props! { can_edit }` sends `can_edit`. Either write `canEdit => can_edit` or use a struct with `#[serde(rename_all = "camelCase")]`.
4. **Deferred/lazy closures own their data.** They run after the handler returns, so write `async move ||` and copy/clone (`let user_id = user.id;`) anything you also need in the handler. Shared lazy props must `clone()` the `Session` instead of borrowing `request`.
5. **A false `if` in `props!` omits the key; `Option::None` sends `null`.** TypeScript types should reflect which one you chose (`foo?: T` vs `foo: T | null`).
6. **Deferred props start `undefined`.** Always type them optional and render a fallback (skeleton) — `<Deferred fallback>` handles it.
7. **`inertia::render` outside the `web` group is a server error.** API routes do not run `HandleInertiaRequests`.
8. **Two kinds of flash.** `inertia::flash` → `usePage().flash` (not replayed on back). `Redirect::with("status", ..)` → session → whatever `share()` exposes (here `props.status`). Don't look for one where the other lands.
9. **Redirect after mutations and after login/logout.** `share()` runs before the handler, so the current response carries stale shared data; the next GET after a redirect is correct. `PUT/PATCH/DELETE` 302s become 303 automatically, but a responder that runs before the Inertia middleware must set `.status(303)` itself.
10. **External redirects need `inertia::location`.** An XHR visit cannot follow a cross-domain redirect.
11. **Missing Vite manifest → error.** Run `npm run build` (or have `npm run dev` running). Outside debug mode the manifest and root view are cached at startup, so restart the binary after a rebuild.
12. **SSR hydration mismatches.** With `INERTIA_SSR=true`, initial server and client renders must be identical: pass timestamps/locale/random values as props, and put browser-only work (like the WebGPU `Terrain` component does) inside `useEffect`.
13. **`serverHead: true` means no client `title` callback.** Set titles with `head::merge`; use Inertia's `<Head>` only for tags the server doesn't emit.
14. **Templates fail loudly.** An undefined variable or a bad `route("...")` name is a 500, not an empty string. Route names in templates are handler paths (`posts::show`) and are not compiler-checked — cover views with HTTP tests.
15. **`{{ }}` collisions.** Frontend libraries that use mustache syntax inside a MiniJinja template need `{% raw %}...{% endraw %}`.
16. **`tojson` in a double-quoted attribute is an XSS hole.** Use `|js`.
17. **Tailwind v4 has no `tailwind.config.js`.** Theme tokens are `@theme { --font-sans: ... }` in `resources/css/app.css`; content scanning is `@source '../js'`. Avoid v3-era utilities (`bg-opacity-*`, `flex-shrink-*`, `flex-grow-*`).
18. **Use `<Link>`, not `<a>`,** for internal navigation; `as="button"` for non-GET links. Use `<Form>`/`useForm`, never a bare `<form>`.
19. **`vite` is Vite Plus.** `package.json` overrides `vite` to `@voidzero-dev/vite-plus-core`; use `vp` commands via the npm scripts rather than installing stock Vite tooling alongside.
20. **Casing in `app.html`'s `vite()` call.** `"resources/js/pages/" ~ page.component ~ ".tsx"` preloads the page module; a renamed page directory must keep the same casing or the preload entry will not resolve.

---

## 5. Doc references

All paths are relative to `/home/felipe/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-0.2.0/docs/`.

- `inertia.md` — `#the-inertia-middleware`, `#the-root-view`, `#using-another-root-view`, `#rendering-pages`, `#props`, `#deferred-props`, `#load-when-visible`, `#lazy-deferred-and-other-props`, `#shared-data`, `#links-and-prefetching`, `#prefetching`, `#forms`, `#validation-errors`, `#flash-data`, `#redirects`, `#polling`, `#live-props`, `#set-up-the-client`, `#listen-on-one-channel`, `#throttle-refreshes`, `#broadcast-new-values`, `#error-pages`, `#rendering-an-error-as-a-page`, `#expired-pages`, `#history-encryption`, `#asset-versioning`, `#server-side-rendering`, `#testing-pages`, `#scoping-assertions`, `#testing-partial-reloads`.
- `views.md` — `#creating-and-rendering-views`, `#nested-view-directories`, `#determining-if-a-view-exists`, `#rendering-a-view-to-a-string`, `#passing-data-to-views`, `#sharing-data-with-all-views`, `#passing-markup`, `#rendering-fragments`, `#reloading-views`, `#views-from-packages`, `#other-template-engines`, `#testing-views`.
- `templates.md` — `#displaying-data`, `#escaping`, `#missing-data`, `#passing-data-to-scripts`, `#raw-blocks`, `#comments`, `#expressions`, `#operators`, `#control-structures`, `#loops`, `#the-loop-variable`, `#setting-variables`, `#layouts`, `#including-views`, `#components-with-macros`, `#component-attributes`, `#laravels-helpers`, `#assets-with-vite`, `#content-security-policy-nonces`, `#subresource-integrity`, `#urls`, `#head-metadata`, `#forms-and-csrf`, `#validation-errors-and-old-input`, `#session-data`, `#filters`, `#available-filters`, `#custom-filters-and-functions`, `#functions`, `#whitespace-control`, `#debugging-templates`.
- `head.md` — `#rendering-the-head`, `#in-views`, `#in-inertia-pages`, `#setting-defaults`, `#titles`, `#error-pages`, `#metadata-for-routes`, `#metadata-for-a-page`, `#how-layers-combine`, `#open-graph-and-twitter`, `#icons-hints-and-other-tags`, `#structured-data`, `#testing-the-head`.
- Cross-referenced: `csrf.md#javascript-and-inertia`, `routing.md#view-and-inertia-routes`, `session.md#flash-data`, `responses.md#redirecting-with-flashed-session-data`, `errors.md#error-pages`, `pagination.md#infinite-scroll`, `feature-flags.md#sharing-features-with-pages`, `structure.md#the-resources-directory`, `development.md#running-your-application-locally`, `deployment.md#what-goes-on-the-server`, `packages.md` (`laravel::embed!`).
- Project files: `resources/views/app.html`, `resources/js/app.tsx`, `resources/js/pages/Welcome.tsx`, `resources/js/pages/Error.tsx`, `resources/css/app.css`, `vite.config.ts`, `package.json`, `tsconfig.json`, `src/app.rs`, `src/http/middleware/handle_inertia_requests.rs`, `src/http/handlers/welcome.rs`, `src/routes/web.rs`, `.agents/skills/inertia-frontend/SKILL.md`.
