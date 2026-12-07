# Communication & Realtime: Mail, Notifications, SMS, Slack, Broadcasting, WebSockets; plus Package Development

This document explains how this application (crate `portfolio`, library name `app`, built on `laravel-rust` 0.2.0 and imported as `laravel::`) sends email, text messages, Slack messages, and multi-channel notifications, how it pushes events to browsers over WebSockets through Reverb, and how reusable functionality is packaged as a crate with a service provider. Every API shown here comes from the framework's own version-matched guides in the Cargo registry (`laravel-rust-0.2.0/docs/`); nothing is inferred from Laravel PHP. The project currently contains no mailables, notifications, or broadcast events of its own, so this is a map of what the framework offers and where it plugs into `src/app.rs`, `src/routes/channels.rs`, and `.env`.

---

## 1. Coming from Laravel PHP

| Laravel PHP concept | Rust equivalent in `laravel-rust` 0.2.0 | Notes |
| --- | --- | --- |
| `Mailable` class (`php artisan make:mail`) | `#[derive(Mailable)]` struct in `src/mail.rs`, or `impl Mailable for T { fn build(&self) -> laravel::Result<Message> }` | Struct fields are exposed directly to the view. No generator command is documented; you write the file by hand. |
| `Illuminate\Mail\Mailables\Envelope` / `Content` | `#[mail(subject = "...", view = "...", text = "...")]` attribute options, plus `#[mail(to)]`, `#[mail(cc)]`, `#[mail(bcc)]`, `#[mail(reply_to)]`, `#[mail(attach)]` on fields | Subject may interpolate fields with `{field}`. |
| Markdown mailables (`x-mail::message`, `x-mail::button`) | MiniJinja templates in `resources/views/mail/*.html` that `{% extends "laravel::mail.message" %}` and `{% import "laravel::mail.components" as mail %}` | Components are MiniJinja macros: `mail.button(...)`, `{% call mail.panel() %}`, `mail.table`, `mail.subcopy`. No Markdown syntax; HTML only, with an auto-generated plain-text twin. |
| `Mail::to($user)->send(new X)` / `->queue(new X)` / `->later()` | `mail::to(&user).send(X).await?` / `.queue(X).await?` / `.queue(X).delay(10.minutes()).await?` | Also `send_background` (in-process task, no retries), `mail::mailer("name").to(..)`, and `mail::queue(mailable)` when the mailable carries `#[mail(to)]`. |
| `MAIL_MAILER=smtp` | **No equivalent.** Transports are `log`, `resend`, `ses` (behind the `ses` Cargo feature), `failover`, or a custom `Transport` | The guide is explicit: "Laravel does not bundle an SMTP transport out of the box." |
| `Mail::fake()` + `assertSent` / `assertQueued` | `let mail = mail::fake();` then `mail.assert_sent::<T>()`, `assert_queued_where::<T>(..)`, etc. | The fake still renders the email, so template errors fail the test. |
| `Notification` class with `via()`, `toMail()`, `toArray()` | Plain struct + `#[notification] impl X { fn mail(&self, u: &User) -> impl Mailable; fn sms(..) -> String; fn slack(..) -> slack::Message; fn channels(..) }` | Channel set is implied by which methods exist; `channels` optionally filters per notifiable. |
| `Notifiable` trait, `routeNotificationForMail()` etc. | `impl ReceivesMail for User { fn mail_address(&self) -> Option<Address> }`, `ReceivesSms`, `ReceivesSlack`, `Receives<C>` for package channels | Returning `None` silently skips that channel for that notifiable. |
| `$user->notify(..)` / `Notification::send($users, ..)` | `notification::to(&user).queue(X).await?` or `.send(X).await?` | `to` accepts a reference, a slice, a `Vec`, a `Vec` of references, `Authenticated<User>`, or a loaded relationship. |
| `database` notification channel (`notifications` table, `toDatabase`) | **No equivalent documented.** | The notifications guide lists mail, SMS, Slack, and custom package channels only. |
| `broadcast` notification channel (`toBroadcast`) | **No equivalent documented.** Use a broadcast event (`#[event(broadcast(..))]`) or a one-off `broadcast::private(..).send(..)` instead. | |
| `vonage` / Nexmo SMS channel | `laravel::sms` with the `telnyx` sender (`SMS_SENDER=telnyx`, `SMS_FROM`, `TELNYX_KEY`) or `log` | Direct sends: `sms::to("+1...").send("text").await?`. **New:** sender is Telnyx, not Vonage. |
| `slack` channel via `laravel/slack-notification-channel` | Built-in `laravel::slack` with `Message`, `Section`, `Button`, `Select`, `#[slack::action]` | **New:** interactive Block Kit buttons that dispatch queued actions back into your Rust code via `POST /slack/interactions`. |
| Custom notification channel class | `#[notification::channel(name = "...")] impl C { async fn send(route, message) }` and `#[via(C)]` on the notification method | Channel route and message types must be `Serialize + Deserialize`. |
| `Notification::fake()` | `let n = notification::fake();` then `n.assert_sent_to::<T>(&user)` etc. | |
| `ShouldBroadcast` interface, `broadcastOn()`, `broadcastWith()`, `broadcastAs()`, `broadcastWhen()` | `#[derive(Event)] #[event(broadcast(private = "orders.{order_id}"))]`, or `#[event(broadcast)]` + `impl Broadcast { fn broadcast_on, broadcast_with, broadcast_as, broadcast_when }` | Payload is every `pub` field; `#[event(skip)]` and `#[event(rename = "...")]` adjust it. |
| `ShouldBroadcastNow` | `#[event(broadcast(public = "orders", immediately))]` | |
| `broadcast(new X)->toOthers()` | `broadcast::event(X).to_others().await?` | Also `except_socket(id)`, `via(name)`, `on_connection`, `on_queue`. |
| `Broadcast::on('channel')->...` (anonymous broadcast) | `broadcast::private("exports.42").send("export.progress", json!({..})).await?` | Also `broadcast::public`, `broadcast::presence`, and `send_now`. |
| `routes/channels.php` `Broadcast::channel('orders.{id}', fn ($user, $id) => ...)` | `src/routes/channels.rs` `channel.private("orders.{order}", callback)` / `channel.presence("teams.{team}", callback)` | Callbacks are handlers: they take `Authenticated<User>`, `Params`, `Inject<T>`, bound models. Private returns `bool`; presence returns `laravel::Result<Option<Member>>`. |
| `BroadcastServiceProvider` / `Broadcast::routes()` | `routing.channels(routes::channels::routes)` in `src/app.rs` | Serves `POST /broadcasting/auth` via `laravel::channels::Channels` (visible in `route:list`). |
| Laravel Reverb (`composer require laravel/reverb`, `php artisan reverb:start`) | `reverb` Cargo feature on `laravel-rust`, then `laravel reverb:start` | **Not enabled in this project's `Cargo.toml` yet.** Feature only adds the local server command; publishing to managed Reverb works without it. |
| Pusher / Ably drivers | **No equivalent.** `BROADCAST_CONNECTION` is `reverb`, `log`, or `discard` | Reverb speaks the Pusher protocol, so `pusher-js` is still the browser transport. |
| Laravel Echo (`window.Echo`) | `@laravel/echo-react` hooks: `useEcho`, `useEchoPublic`, `useEchoPresence`, `useConnectionStatus` | Configure with `configureEcho({ broadcaster: 'reverb', namespace: false })`. |
| Raw WebSocket route handlers in your app | **No equivalent documented.** The WebSockets guide covers only the Reverb server; your app never terminates sockets itself. | |
| `Broadcast::fake()` / `Event::fake()` for broadcasts | `let b = broadcast::fake();` then `b.assert_broadcasted_where::<T>(..)`, `b.broadcast_named("..")` | An event fake records without broadcasting; use the broadcast fake on its own. |
| `ServiceProvider` (`register()`, `boot()`), `config/app.php` providers array | `impl ServiceProvider for X { fn config(&self, &mut Config, &Env); fn register(&self, &mut Registrar); async fn boot(&self, &Container) }`, registered in `src/app.rs` with `.with_providers(\|p\| p.add(X))` | **New:** a separate `config` phase runs before the app's `with_config`. No package auto-discovery; you register every provider explicitly. |
| `publishes()` views / assets / config | Views: `app.views().namespace("ns", laravel::embed!("resources/views"))`, overridable at `resources/views/vendor/ns/`. Assets: `app.routing().assets("ns", laravel::embed!("public"))`, served at `/vendor/ns/..`. Config: `#[derive(Section)]` + `config.discover(env!("CARGO_CRATE_NAME"), env)` | No publish step; files are embedded in the binary and overridden by placing a file at the conventional path. |
| `loadMigrationsFrom()` | `laravel::db::migrations!(fn migrations = "database/migrations")` + `app.migrations().add(migrations())` | Needs a `build.rs` with `cargo::rerun-if-changed=database/migrations`. |

---

## 2. Mail (`laravel::mail`)

### 2.1 Configuration

Mail is configured through environment variables. This project's `.env.example` already sets the defaults the guide describes:

| Variable | Sets | Default / this project |
| --- | --- | --- |
| `MAIL_MAILER` | The default mailer | `log` |
| `MAIL_FROM_ADDRESS`, `MAIL_FROM_NAME` | Sender for every email that doesn't set its own | `hello@example.com`, `"${APP_NAME}"` |
| `MAIL_QUEUE_CONNECTION`, `MAIL_QUEUE` | Where queued email jobs go | Default queue connection and queue (`QUEUE_CONNECTION=database`) |
| `MAIL_LOGO_URL` | Image in the email header | Unset, so header shows `APP_NAME` |
| `RESEND_API_KEY` | Resend API key for the `resend` mailer | Empty |

Transports available out of the box:

| Transport | Description |
| --- | --- |
| `resend` | Sends through Resend's API. Needs only `RESEND_API_KEY`, no Cargo feature. |
| `ses` | Sends through Amazon SES. Requires the `ses` Cargo feature (not enabled in this project). Reads `AWS_DEFAULT_REGION`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN`, optional `SES_CONFIGURATION_SET`. |
| `log` | Writes sender, recipients, subject, and plain-text body at `info`, HTML body at `debug`. Default. |
| `failover` | Tries `resend`, then `ses`, logging a warning on each failure. |

There is no SMTP transport. If you need one, implement `laravel::mail::Transport` (section 2.7).

To send a single email through a non-default mailer:

```rust
mail::mailer("ses").to(&customer).send(OrderShipped::new(order)?).await?;
```

To define extra mailers (for example a second Resend account), create `src/config/mail.rs` with a `#[config::section] fn mail(env: &Env) -> Mail` that starts from `Mail::from_env(env)` and calls `mail.add_mailer("marketing", Resend::new(env.require::<String>("RESEND_MARKETING_KEY")))`, then declare `mod mail;` in `src/config/mod.rs`. A custom failover order is `mail.add_mailer("failover", MailerConfig::failover(["ses", "resend"]))`.

### 2.2 Writing mailables

A mailable is a struct representing one kind of email, typically in `src/mail.rs`. Deriving `Mailable` exposes its fields to the view. The view name is the struct name in kebab case under `resources/views/mail/`, so `OrderShipped` renders `resources/views/mail/order-shipped.html`. Every field must implement `Serialize`.

```rust
use laravel::mail::Mailable;

#[derive(Mailable)]
#[mail(subject = "Your order has shipped")]
pub struct OrderShipped {
    pub order: Order,
    pub url: String,
}
```

`#[mail(..)]` options:

- `subject = "..."`: may interpolate fields with `{field}`. Omitted, the struct name becomes words (`"Order Shipped"`).
- `view = "mail.shipped"`: overrides the default template path.
- `text = "mail.shipped-text"`: a dedicated plain-text template; alone, it sends a text-only email.

Give the mailable a constructor for computed values. It runs in your handler or job, so `route!`, `laravel::config()`, and request context are available:

```rust
use laravel::prelude::*;

impl OrderShipped {
    pub fn new(order: Order) -> laravel::Result<Self> {
        let url = route!(orders::show, &order)?;

        Ok(Self { order, url })
    }
}
```

Field attributes set recipients and attachments on the struct itself: `#[mail(to)] pub user: User` (also `cc`, `bcc`, `reply_to`) keeps the field available to the template, while `#[mail(attach)] pub pdf: Attachment` attaches it without passing it to the template. A mailable with `#[mail(to)]` can be passed straight to `mail::queue(..)`, `mail::send(..)`, or `mail::send_background(..)` without `mail::to`.

### 2.3 Building the message yourself

For tags, headers, or conditional content, implement `Mailable` manually. `build` borrows `&self` so the fake can keep the mailable:

```rust
use laravel::mail::{Mailable, Message};
use laravel::view::{data, view};

impl Mailable for OrderShipped {
    fn build(&self) -> laravel::Result<Message> {
        let url = route!(orders::show, &self.order)?;

        Ok(Message::new()
            .subject(format!("Order #{} has shipped", self.order.id))
            .view(view("mail.order-shipped", data! { order => self.order, url }))
            .tag("category", "shipping"))
    }
}
```

`Message` builder methods: `from`, `reply_to`, `to`/`cc`/`bcc`, `subject`, `view` (HTML plus generated text), `html`/`text` (one body on its own, from a `View` or string), `attach`, `embed`, `header`, `tag`, `with` (a provider-specific option such as `resend::Template` or `resend::Topic`).

`Message` itself implements `Mailable`, so one-off emails need no struct:

```rust
use laravel::mail::{self, Message};

mail::to("ops@example.com")
    .send(Message::new().subject("Import finished").text("The nightly import finished."))
    .await?;
```

### 2.4 Mail views (MiniJinja)

Mail views live in `resources/views` and are ordinary MiniJinja views. Extend `laravel::mail.message` for the responsive layout with header (logo or `APP_NAME` linked to `APP_URL`) and footer; put the body in the `content` block:

```html
<!-- resources/views/mail/order-shipped.html -->
{% extends "laravel::mail.message" %}
{% import "laravel::mail.components" as mail %}

{% block content %}
    <h1>Your order shipped</h1>
    <p>We've packed up order #{{ order.id }} and handed it to the carrier.</p>

    {% call mail.panel() %}
        <strong>Estimated delivery</strong><br>
        {{ order.eta }}
    {% endcall %}

    {{ mail.button("Track your order", url) }}
{% endblock %}
```

Components (`laravel::mail.components`): `mail.button(label, url, color="primary", align="left")`, `{% call mail.panel() %}`, `{% call mail.table() %}`, `{% call mail.subcopy() %}` (in the `subcopy` block), `mail.header(name, url, logo=none)`, `{% call mail.footer() %}`.

Blocks of `laravel::mail.message`: `content`, `subcopy`, `header`, `footer`, `head`. Every mail view can read `app_name`, `app_url`, and `mail_logo`.

Mail views render without the current request: no session, no validation errors, no `laravel::view::share` data.

Plain text: `view` renders the template a second time with `mail_text` set to true and converts the result to text. Use `{% if not mail_text %}...{% endif %}` to drop markup that has no text form.

Customizing the layout: write `resources/views/mail/base.html` that extends `laravel::mail.message` and overrides `footer` or `head`, then extend `mail.base` from your emails. To change the components themselves, copy the framework's files to `resources/views/vendor/laravel/mail/{components,message,layout}.html`; your copy replaces the framework's.

Previewing: derived mailables (and `Message`, `Email`) implement `IntoResponse`, so a development route can return one directly (`pub async fn preview(order: Order) -> laravel::Result<OrderShipped>`). For a manual `Mailable`, return `mail::render(mailable)?`, which is an `Email`.

### 2.5 Sending mail

```rust
use laravel::mail;
use laravel::prelude::*;

use crate::mail::OrderShipped;
use crate::models::Order;

pub async fn ship(Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let order = Order::query().with(Order::user).find_or_fail(id).await?;

    // Ship the order...

    mail::to(&order.user).queue(OrderShipped::new(order)?).await?;

    Ok(Redirect::back())
}
```

Three delivery methods. All render and validate the email immediately, so template errors surface at the call site:

- `queue`: pushes the rendered, encrypted email onto the queue; workers deliver with retries. Chain `.delay(..)`, `.on_connection(..)`, `.on_queue(..)` before awaiting. Waits for the current DB transaction to commit; a rollback discards it. Content is fixed at queue time.
- `send`: synchronous, waits for the provider.
- `send_background`: synchronous call (no `.await`), spawns an in-process task. No retries, does not survive restarts.

```rust
mail::to(&order.user).queue(OrderShipped::new(order)?).delay(10.minutes()).on_queue("mail").await?;
```

Sending takes ownership of the mailable; clone if you still need the data.

Recipients: `to`/`cc`/`bcc` accept `&str`, `String`, `(email, name)`, `Address`, or arrays/`Vec`/slices of them. To pass `&User`, implement `From<&User> for Address` once in `src/models/user.rs`:

```rust
use laravel::mail::Address;

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}
```

This also covers `Authenticated<User>` and loaded relationships like `&order.user` or `&team.members`.

### 2.6 Attachments and inline images

`Attachment` constructors: `from_bytes(bytes, name)`, `from_path("resources/terms.pdf")` (relative to base path), `from_url("https://...")`, `from_upload(&form.field).await?`, `from_storage(path)`, `from_storage_disk("s3", path)`. Chain `.name(..)` and `.content_type(..)`. Total limit 25 MiB.

`from_bytes` and `from_upload` serialize the full bytes into the queued job; storage attachments store only the path and read at send time. For large queued attachments, store the upload on a shared disk first (`form.contract.store("mail-attachments").disk("s3").await?`) and attach with `Attachment::from_storage_disk("s3", path).name("Contract.pdf")`. Keep the file on disk until the email and retries complete.

Inline images use `embed` and a `cid:` URL:

```rust
Message::new()
    .subject("Welcome to Acme")
    .embed("logo", Attachment::from_path("resources/images/logo.png"))
    .html(r#"<img src="cid:logo" alt="Acme"><p>Thanks for signing up.</p>"#)
```

### 2.7 Writing a transport

Implement `laravel::mail::Transport`:

```rust
use laravel::http::client;
use laravel::mail::{Email, SentMessage, Transport};

pub struct PostmarkTransport {
    pub token: String,
}

impl Transport for PostmarkTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let accepted: Accepted = client::post("https://api.postmarkapp.com/email")
            .header("X-Postmark-Server-Token", &self.token)
            .json(json!({ "From": email.from().to_string(), "Subject": email.subject(), /* ... */ }))
            .ensure_successful()
            .await?
            .json()?;

        Ok(SentMessage::new(accepted.id))
    }
}
```

The transport receives an already rendered and validated `Email` (`to()`, `from()`, `subject()`, `html()`, `text()`). Return provider errors so workers retry; a `4xx` other than `408`/`409`/`429` fails without retry.

Register it in `src/app.rs` (or in a service provider when shipping it as a crate): in `with_config`, `config.mail.add_mailer("postmark", MailerConfig::custom("postmark"))`; in `with_services`, `app.mail().extend("postmark", async |app, _mailer| Ok(PostmarkTransport { token }))`. The factory runs lazily on the mailer's first send. Then set `MAIL_MAILER=postmark`.

Provider-specific options implement `TransportOption` (`const NAME: &'static str`), are attached with `Message::with(..)`, and read in `send` via `email.option::<T>()?`.

### 2.8 Testing mail

```rust
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn shipping_an_order_emails_the_customer(app: Application) -> laravel::Result<()> {
    let user = create!(User { name: "Taylor", email: "taylor@laravel.com", password: "password" }).await?;
    let order = create!(Order { user_id: user.id, total: 2500 }).await?;
    let mail = mail::fake();

    app.post(format!("/orders/{}/ship", order.id)).await.assert_redirect();

    mail.assert_queued_where::<OrderShipped>(|queued| {
        queued.mailable().order.id == order.id && queued.has_to("taylor@laravel.com")
    });

    Ok(())
}
```

| Method | Asserts or returns |
| --- | --- |
| `assert_sent::<T>()`, `assert_queued::<T>()` | A mailable of type `T` was sent, or queued, at least once |
| `assert_sent_where::<T>(pred)`, `assert_queued_where::<T>(pred)` | A sent/queued email of type `T` matches the predicate |
| `assert_sent_times::<T>(n)`, `assert_queued_times::<T>(n)` | Exactly `n` times |
| `assert_not_sent::<T>()` | None of type `T` sent or queued |
| `assert_nothing_sent()` | Nothing sent or queued |
| `sent::<T>()`, `queued::<T>()` | Each recorded email with its mailable, in order |

The recorded email exposes `subject()`, `html()`, `text()`, `has_to`, `has_cc`, `has_bcc`, `mailable()`; a queued one also `connection()`, `queue()`, `delay()`. `send` and `send_background` count as sent. The fake reads `from_path`/`from_storage` attachments, so a missing file fails the test.

---

## 3. SMS (`laravel::sms`)

### 3.1 Configuration

| Variable | Sets | Default / this project |
| --- | --- | --- |
| `SMS_SENDER` | Default sender | `log` |
| `SMS_FROM` | Number, short code, or sender ID messages come from | Empty |
| `SMS_QUEUE_CONNECTION`, `SMS_QUEUE` | Where queued messages go | Default queue connection and queue |
| `TELNYX_KEY` | Telnyx API key | Empty |
| `TELNYX_MESSAGING_PROFILE_ID` | Telnyx messaging profile | Empty |

The `log` sender logs the recipient at `info` and the body at `debug`. To read codes locally: `LOG_LEVEL=info,laravel::sms=debug`.

To go live:

```ini
SMS_SENDER=telnyx
SMS_FROM=+15555550100
TELNYX_KEY=KEY0123
```

Telnyx needs `SMS_FROM`, `TELNYX_MESSAGING_PROFILE_ID`, or both. Extra named senders are registered in `src/app.rs` inside `with_config` with `config.sms.add_sender("alerts", Telnyx::new(key).messaging_profile_id("..").from("+1..."))` (`laravel::config::sms::Telnyx`), then used with `sms::to("+15555550123").sender("alerts").send("The deploy finished.").await?`.

### 3.2 Sending

```rust
use laravel::sms;

if let Some(phone) = &customer.phone {
    sms::to(phone).send(format!("Order #{} has shipped.", order.id)).await?;
}
```

Override the sender number per message with `sms::Message::new("...").from("+15555550199")`. Phone numbers must be E.164 (`+15555550123`); formatting characters are stripped, but numbers without a country code fail validation. Messages are not truncated; Telnyx splits and bills per segment.

Queueing: `.queue(text).delay(5.minutes()).on_queue("sms").await?`. The job is encrypted with the app key, waits for the transaction to commit, and reuses an idempotency key on retry so a customer is never texted twice.

### 3.3 Testing SMS

```rust
let sms = sms::fake();
app.post(format!("/orders/{}/ship", order.id)).await.assert_redirect();
sms.assert_sent_where(|message| message.to() == "+15555550123" && message.text().contains("has shipped"));
```

Assertions: `assert_sent_where`, `assert_queued_where`, `assert_sent_times`, `assert_queued_times`, `assert_nothing_sent`, `sent()`, `queued()`. The message exposes `to()`, `from()`, `text()`; queued ones also `connection()`, `queue()`, `delay()`. The fake still validates numbers.

---

## 4. Slack (`laravel::slack`)

### 4.1 Setup and env

| Variable | Purpose |
| --- | --- |
| `SLACK_BOT_TOKEN` | Bot User OAuth Token (`xoxb-...`) with `chat:write` scope. Invite the app to each channel (`/invite @YourApp`), or add `chat:write.public`. |
| `SLACK_SIGNING_SECRET` | Required only when messages contain `Button::action` or menus, so `slack::interactions` can verify Slack's requests. |
| `SLACK_CLIENT_ID`, `SLACK_CLIENT_SECRET` | Only for distributing your app to customers' workspaces via OAuth (`slack::authorize_url`, `slack::install`). |

This project's `.env.example` declares `SLACK_BOT_TOKEN` and `SLACK_SIGNING_SECRET`, both empty.

### 4.2 Routing

Notifiables implement `ReceivesSlack`:

```rust
use laravel::notification::ReceivesSlack;
use laravel::slack::Route;

impl ReceivesSlack for Team {
    fn slack_route(&self) -> Option<Route> {
        self.slack_channel_id.as_deref().map(Route::channel)
    }
}
```

`Route::channel` takes a channel ID (`C0123ABCDEF`), a name (`#ops`), or a user ID for DMs. `Route::webhook(url)` posts to an incoming webhook without a bot token. `Route::channel(id).token(team_token)` authenticates with a per-workspace token for multi-tenant apps.

### 4.3 Writing messages

```rust
use laravel::notification;
use laravel::slack::{self, Button, Message, Section};

pub struct Deployed {
    pub site: String,
    pub commit: String,
    pub url: String,
}

#[notification]
impl Deployed {
    fn slack(&self, _team: &Team) -> Message {
        Message::new(format!("{} was deployed", self.site))
            .header("Deployment finished")
            .section(Section::new(slack::markdown!(
                "Deployed `{}` to *{}*.",
                self.commit,
                self.site,
            )))
            .actions([Button::link("View deployment", &self.url).primary()])
    }
}
```

`Message::new(fallback_text)` then chain blocks: `header`, `section`, `divider`, `image(url, alt)`, `actions([..])`, `context([..])`, `block(value)`. A `Section` holds markdown text, up to ten `.field(name, value)` pairs, and one `.accessory(..)`. Options: `thread(ts)`, `reply_broadcast()`, `unfurl_links(false)`, `unfurl_media(false)`, `username`, `icon_emoji`, `icon_url` (need `chat:write.customize`; webhooks ignore them). `message.builder_url()` opens Block Kit Builder with your blocks.

Escaping: every plain string is escaped (`&`, `<`, `>`), so user-supplied text cannot inject `<!channel>`. To emit markup deliberately use `slack::markdown!(..)`, `slack::mention(user_id)`, `slack::link(url, label)`, `slack::date(ts)`, or `Markdown::raw(..)` (never with user input).

Laravel checks Block Kit limits (50 blocks, 3,000 characters per section, 75 per button label) before sending, so an oversized message fails in tests.

### 4.4 Buttons, menus, and actions

Interactive actions need a route in `routes::api` (CSRF-exempt), Interactivity enabled in the Slack app with Request URL pointing at it, and `SLACK_SIGNING_SECRET`:

```rust
use laravel::slack;

pub fn routes(route: &mut Router) {
    route.post("/slack/interactions", slack::interactions);
}
```

`slack::interactions` queues each action and responds within Slack's three-second limit, so run a queue worker (or `QUEUE_CONNECTION=sync` locally). An action is a serializable struct with `#[slack::action]` on its impl; it is discovered automatically as long as its module is declared in `src/lib.rs`:

```rust
use laravel::slack::{self, Interaction};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct Refund {
    pub invoice_id: i64,
}

#[slack::action]
impl Refund {
    async fn handle(self, interaction: &Interaction) -> laravel::Result<()> {
        let user = User::first_where(User::slack_id.eq(interaction.user_id())).await?;

        if !user.is_some_and(|user| user.is_admin) {
            return interaction.reply("Only admins can refund invoices.").await;
        }

        // Refund the invoice...

        interaction.update(slack::markdown!("Invoice #{} refunded", self.invoice_id)).await
    }
}
```

`handle` takes `self`, and optionally `&Interaction`, `Inject<T>`, and `Section<T>`; it returns `()` or `laravel::Result<()>`.

Attach with `Button::action("Refund", Refund { invoice_id: 42 }).danger().confirm("Refund $1,200?")`. `#[slack::action(name = "refund", queue = "slack", tries = 3)]` accepts the same options as `#[job]`. Menus: `Select::new("..").option(label, action)`, `Overflow::new().option(..)`, `UsersSelect::new(label, action)` + `interaction.selected_user()`, `ConversationsSelect` + `interaction.selected_conversation()`. Replies: `interaction.reply(..)` (ephemeral), `interaction.update(..)`, `interaction.delete()`; up to five per interaction within 30 minutes.

Anyone who can see the message can click the button, so authorize inside `handle`.

### 4.5 Testing Slack

Slack messages are recorded by the notification fake; inspect with `message::<Slack>()`:

```rust
use laravel::notification::{self, Slack};

let notifications = notification::fake();

app.post(format!("/teams/{}/deployments", team.id)).await.assert_ok();

notifications.assert_sent_to_where::<Deployed>(&team, |sent| {
    sent.message::<Slack>().is_some_and(|message| message.text().contains("was deployed"))
});
```

To check the exact JSON Slack receives, fake the HTTP client and read the body posted to `slack.com/api/chat.postMessage`.

---

## 5. Notifications (`laravel::notification`)

### 5.1 Writing a notification

A notification is a struct holding its data plus an `impl` annotated `#[notification]`, typically in `src/notifications.rs`. Define `mail`, `sms`, and/or `slack`; the second argument is the notifiable, and every method in one impl takes the same notifiable type:

```rust
use laravel::mail::Mailable;
use laravel::notification;

use crate::mail::InvoicePaidEmail;

pub struct InvoicePaid {
    pub invoice: Invoice,
}

#[notification]
impl InvoicePaid {
    fn mail(&self, user: &User) -> impl Mailable {
        InvoicePaidEmail { name: user.name.clone(), invoice_id: self.invoice.id }
    }

    fn sms(&self, _user: &User) -> String {
        format!("Invoice #{} is paid. Thanks!", self.invoice.id)
    }
}
```

- `mail` returns a derived mailable, a manual `Mailable`, or a `Message`. The notifiable's address is attached automatically; the mailable does not set `to`.
- `sms` returns `String`/`&str` (from `SMS_FROM`) or an `sms::Message` to pick another sender number.
- `slack` returns a `slack::Message`; usually implemented in a second `#[notification] impl` taking `&Team`.
- Any method may return `laravel::Result<T>`; an error aborts the send before any message goes out.
- Channel methods are synchronous: load related models before sending.

### 5.2 Notifiables

```rust
use laravel::mail::Address;
use laravel::notification::{ReceivesMail, ReceivesSms};
use laravel::sms::PhoneNumber;

impl ReceivesMail for User {
    fn mail_address(&self) -> Option<Address> {
        Some(Address::new(&self.email).with_name(&self.name))
    }
}

impl ReceivesSms for User {
    fn sms_number(&self) -> Option<PhoneNumber> {
        self.phone.as_deref().map(PhoneNumber::new)
    }
}
```

`ReceivesSlack::slack_route` works the same way (section 4.2). `None` skips that channel without error. A notifiable must implement a `Receives*` trait for every channel the notification defines, or the send does not compile.

### 5.3 Sending

```rust
use laravel::notification;

notification::to(&invoice.user)
    .queue(InvoicePaid { invoice: invoice.clone() })
    .await?;
```

`to` accepts a single reference, a slice, a `Vec`, a `Vec` of references, `Authenticated<User>`, or a loaded relationship. When one notification has `#[notification]` impls for several notifiable types, pass a slice (`teams.as_slice()`) so Rust can infer the type.

Queueing: `.queue(X).delay(5.minutes()).on_queue("notifications").await?`. One job per notifiable per channel; a failed SMS retries only the SMS. Email jobs default to `MAIL_QUEUE_CONNECTION`/`MAIL_QUEUE`, SMS jobs to `SMS_QUEUE_CONNECTION`/`SMS_QUEUE`, Slack and package channels to the default queue. Inside a transaction, dispatch waits for commit.

### 5.4 Choosing channels per notifiable

```rust
use laravel::notification;
use laravel::notification::{Mail, Selected, Sms};

#[notification]
impl InvoicePaid {
    // `mail` and `sms` as before...

    fn channels(&self, user: &User, channels: &mut Selected<Self, User>) {
        channels.add(Mail);

        if user.sms_alerts && self.invoice.total >= 10_000 {
            channels.add(Sms);
        }
    }
}
```

`channels` runs once per notifiable before any message is built; it cannot await or fail, so load what it needs beforehand.

### 5.5 Package channels

Consume one with `#[via(Discord)]` on the notification method (returning the package's message type) and `impl Receives<Discord> for User { fn route(&self) -> Option<String> }`. Include it in a `channels` method with `channels.add(Discord)`, which only compiles when both pieces exist.

Write one as a `#[derive(Clone, Copy)]` unit struct with `#[notification::channel(name = "discord")]` on its impl:

```rust
#[notification::channel(name = "discord")]
impl Discord {
    async fn send(webhook_url: String, message: DiscordMessage) -> laravel::Result<()> {
        client::post(webhook_url).json(&message).ensure_successful().await?;

        Ok(())
    }
}
```

`send`'s argument types become the route and message types (both `Serialize + Deserialize`, since queued jobs store them). An optional `fn check(message: &DiscordMessage) -> laravel::Result<()>` runs as the message is built so provider limits fail at the call site. Give the channel an explicit `name` so queued jobs survive module moves.

### 5.6 Testing notifications

```rust
let notifications = notification::fake();

app.post(format!("/invoices/{}/pay", invoice.id)).await.assert_redirect();

notifications.assert_sent_to_where::<InvoicePaid>(&user, |sent| {
    sent.notification().invoice.id == invoice.id && sent.sms().is_none()
});
```

| Method | Asserts or returns |
| --- | --- |
| `assert_sent::<T>()` | Sent or queued at least once |
| `assert_sent_to::<T>(&notifiable)` | Sent or queued to this notifiable |
| `assert_sent_to_where::<T>(&notifiable, pred)` | A notification to this notifiable matches |
| `assert_not_sent_to::<T>(&notifiable)` | None to this notifiable |
| `assert_sent_where::<T>(pred)` | One for any notifiable matches |
| `assert_sent_times::<T>(n)` | Reached exactly `n` notifiables |
| `assert_not_sent::<T>()`, `assert_nothing_sent()` | Nothing of type `T` / nothing at all |
| `sent::<T>()` | Each `SentNotification`, in order |

`SentNotification` exposes `notification()`, `queued()`, `mail()` (rendered email), `mailable::<M>()`, `sms()`, and `message::<C>()` for Slack or package channels. Each returns `None` when the channel was skipped. While the notification fake is active, notifications do not reach the mail or SMS fakes.

---

## 6. Broadcasting (`laravel::broadcast`)

### 6.1 Configuration

| `BROADCAST_CONNECTION` | Behavior |
| --- | --- |
| `reverb` | Publishes to a Reverb server. |
| `log` | Logs event name, channels, and payload. This project's `.env.example` default. |
| `discard` | Drops broadcasts silently. Selected when unset or empty; `src/testing.rs` sets this for tests. |

To publish for real locally, add `"reverb"` to the `laravel-rust` features in `Cargo.toml` and set credentials:

```ini
BROADCAST_CONNECTION=reverb
REVERB_APP_ID=my-app
REVERB_APP_KEY=my-key
REVERB_APP_SECRET=my-secret
REVERB_HOST=localhost
REVERB_PORT=8080
REVERB_SCHEME=http
```

Then `laravel reverb:start` in a separate terminal alongside `laravel dev` (which starts the web server, queue worker, and Vite). Broadcasts go through the queue, so the worker must be running. `BROADCAST_QUEUE_CONNECTION` and `BROADCAST_QUEUE` override the queue used.

### 6.2 Broadcasting events

Any `#[derive(Event)]` struct becomes a broadcast by listing channels:

```rust
use laravel::event::Event;

#[derive(Event)]
#[event(broadcast(private = "orders.{order_id}"))]
pub struct OrderShipped {
    pub order_id: i64,
    pub tracking_number: String,
    pub(crate) internal_note: String,
}
```

`.dispatch().await?` publishes `OrderShipped` to `private-orders.42` and still runs listeners. Channel options: `public`, `private`, `presence` (repeatable, e.g. `private = "orders.{order}", private = "users.{user_id}", public = "shipping"`), `name = "order.shipped"`, `immediately`. `{field}` placeholders read event fields, including private ones; a model field formats as its route key.

Payload is every `pub` field (must be `Serialize`); `pub(crate)` and private fields are omitted. `#[event(rename = "trackingNumber")]` and `#[event(skip)]` adjust individual fields.

Custom broadcasts: mark the event `#[event(broadcast)]` (no channel list) and `impl Broadcast for OrderUpdated` from `laravel::broadcast::{Broadcast, Channel}`:

```rust
impl Broadcast for OrderUpdated {
    fn broadcast_on(&self) -> laravel::Result<Vec<Channel>> {
        Ok(vec![Channel::private(format!("orders.{}", self.order_id))?])
    }

    fn broadcast_with(&self) -> laravel::Result<Value> {
        Ok(json!({ "id": self.order_id, "status": self.status }))
    }

    fn broadcast_when(&self) -> bool {
        self.notify
    }
}
```

Only `broadcast_on` is required. `broadcast_as` sets the name, `broadcast_with` must return a JSON object, `broadcast_when` returning `false` skips the broadcast but still runs listeners, and `broadcast_props` pushes Inertia live props.

### 6.3 Authorizing subscriptions (`src/routes/channels.rs`)

Echo POSTs to `/broadcasting/auth`, served by `laravel::channels::Channels` because `src/app.rs` passes `routes::channels::routes` to `routing.channels(..)`. Each channel pairs a pattern (without `private-`/`presence-` prefix) with a handler-style callback:

```rust
use laravel::broadcast::{Channels, Member};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Order, User};

pub fn routes(channel: &mut Channels) {
    channel.private("orders.{order}", order);
    channel.presence("teams.{team}", team);
}

async fn order(order: Order, user: Authenticated<User>) -> bool {
    order.user_id == user.id
}

async fn team(Params(team): Params<i64>, user: Authenticated<User>) -> laravel::Result<Option<Member>> {
    if user.team_id != team {
        return Ok(None);
    }

    Ok(Some(Member::new(
        user.id.to_string(),
        json!({ "id": user.id, "name": user.name }),
    )?))
}
```

- Private callbacks return `bool`; presence callbacks return `laravel::Result<Option<Member>>`.
- `Authenticated<User>` denies guests with `403` without calling the callback. `Auth<User>` gives optional auth state.
- Models bind by parameter name like route handlers; `teams.{team}.orders.{order}` scopes the order to the team. A missing row or unparsable parameter yields `403`.
- Browsers cannot subscribe to any private/presence channel that is not registered.

### 6.4 Receiving in the browser

```shell
npm install @laravel/echo-react laravel-echo pusher-js
```

`.env.example` already exposes `VITE_REVERB_APP_KEY`, `VITE_REVERB_HOST`, `VITE_REVERB_PORT`, `VITE_REVERB_SCHEME`. Configure once in `resources/js/app.tsx`:

```js
import { configureEcho } from '@laravel/echo-react';

configureEcho({
    broadcaster: 'reverb',
    namespace: false,
});
```

`namespace: false` disables the `App.Events` prefix so events are listened to by their exact Rust name. Hooks: `useEcho(channel, event | [events], cb)` (private), `useEchoPublic`, `useEchoPresence` (then `channel()?.here(..).joining(..).leaving(..)`), `whisper`/`listenForWhisper` for client events, `useConnectionStatus`. Event names containing dots must be prefixed with a leading dot (`'.order.shipped'`).

### 6.5 Dispatch options and one-off broadcasts

```rust
broadcast::event(OrderShipped { order_id: 42, tracking_number: "TRACK-123".into(), internal_note: "...".into() })
    .to_others()
    .await?;
```

`broadcast::event` dispatches the event and runs its listeners like `dispatch`, with these extra options:

| Method | Effect |
| --- | --- |
| `to_others()` | Excludes the tab that sent the current request (reads `X-Socket-ID`). |
| `except_socket(id)` | Excludes a given socket. |
| `via(name)` | Publishes through a named connection. |
| `on_connection(name)`, `on_queue(name)` | Queue routing. |

One-off broadcasts without an event struct:

```rust
use laravel::broadcast;
use serde_json::json;

broadcast::private(format!("exports.{export_id}"))
    .send("export.progress", json!({ "percent": 75 }))
    .await?;
```

`broadcast::public`, `broadcast::private`, `broadcast::presence`; `send` goes through the queue, `send_now` publishes immediately. No application event is dispatched, so no listeners run.

### 6.6 Queues and transactions

Dispatching prepares channels and payload, then queues a publish job. Reverb unreachable: the job retries. Reverb rejects (bad secret): the job fails immediately. Inside a DB transaction the broadcast waits for commit and is discarded on rollback. `#[event(broadcast(public = "orders", immediately))]` bypasses the queue; in a transaction, a publish failure surfaces as `AfterCommitError` from `db::transaction`.

### 6.7 Testing broadcasts

```rust
let broadcasts = broadcast::fake();

OrderShipped { order_id: 42, tracking_number: "TRACK-123".into(), internal_note: "...".into() }
    .dispatch()
    .await?;

broadcasts.assert_broadcasted_where::<OrderShipped>(|event| {
    event.channels == ["private-orders.42"]
        && event.payload["tracking_number"] == "TRACK-123"
        && event.payload.get("internal_note").is_none()
});
```

Also `assert_broadcasted`, `assert_broadcasted_times`, `assert_not_broadcasted`, `assert_nothing_broadcasted`, and `broadcast_named("export.progress")` returning records with `channels` and `payload`. Listeners still run under the broadcast fake. An event fake suppresses broadcasting, so use `broadcast::fake()` alone for broadcast tests.

---

## 7. WebSockets: the local Reverb server

The WebSockets guide documents only the Reverb server that ships behind the `reverb` Cargo feature. Your application does not accept WebSocket connections itself; it publishes to Reverb over signed HTTP and authorizes subscriptions at `POST /broadcasting/auth`. Reverb needs no database or session access.

Reverb implements the Pusher protocol: public channels, `private-*`, `presence-*`, `cache-*`/`private-cache-*`/`presence-cache-*` (replay the last event to new subscribers), and `client-*` events (whispers relayed browser-to-browser).

Enabling the feature registers `laravel reverb:start`. Credentials (`REVERB_APP_ID`, `REVERB_APP_KEY`, `REVERB_APP_SECRET`) are shared between the server and the `reverb` broadcast connection; all three must be set or `reverb:start` exits.

Server-side variables (distinct from the client-facing `REVERB_HOST`/`REVERB_PORT`):

| Variable | Default | Purpose |
| --- | --- | --- |
| `REVERB_SERVER_HOST`, `REVERB_SERVER_PORT`, `REVERB_SERVER_PATH` | `0.0.0.0`, `8080`, empty | Bind address and optional path prefix for `reverb:start`. |
| `REVERB_SERVER_TLS_CERT`, `REVERB_SERVER_TLS_KEY` | Unset | PEM files for `wss://`; pair with `REVERB_SCHEME=https`. |
| `REVERB_APP_ALLOWED_ORIGINS` | `*` | Comma-separated hostnames with `*` wildcards. |
| `REVERB_APP_PING_INTERVAL`, `REVERB_APP_ACTIVITY_TIMEOUT` | `60`, `30` | Keepalive timing in seconds. |
| `REVERB_APP_MAX_MESSAGE_SIZE`, `REVERB_MAX_REQUEST_SIZE`, `REVERB_APP_MAX_CONNECTIONS`, `REVERB_APP_MAX_CHANNELS_PER_CONNECTION` | `10000`, `10000`, unlimited, `1000` | Size and count limits. |
| `REVERB_APP_ACCEPT_CLIENT_EVENTS_FROM` | `members` | `members`, `all`, or `none`. |
| `REVERB_APP_RATE_LIMITING_ENABLED` (+ `_MAX_ATTEMPTS`, `_DECAY_SECONDS`, `_TERMINATE`) | off, `60`, `60`, `false` | Per-connection message rate limit. |

Run: `laravel reverb:start`, with `--host`, `--port`, `--path`, and `--debug` (prints connections, subscriptions, whispers, published events). Multiple applications can share one server by building a `src/config/reverb.rs` section from `Reverb::from_env(env)` and pushing `App::new(id, key, secret)` entries onto `reverb.apps`.

Production: `reverb:start` is single-process and in-memory. Point `REVERB_*` at a managed Reverb cluster on Laravel Cloud instead.

---

## 8. Package development and service providers

### 8.1 Creating a package

A Laravel package is a library crate depending on `laravel-rust` with default features off, so it does not force Inertia and MiniJinja on every consumer:

```shell
cargo add laravel-rust --no-default-features
```

Enable `inertia`, `minijinja`, or `database` (for shipped migrations) only when the package itself needs them, e.g. `laravel-rust = { version = "0.1", default-features = false, features = ["database"] }`.

### 8.2 The service provider

```rust
use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

pub struct InspireServiceProvider;

impl ServiceProvider for InspireServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        // Register your package's default configuration...
    }

    fn register(&self, app: &mut Registrar) {
        // Register services, routes, views, commands, and more...
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        // Validate configuration or run startup checks...

        Ok(())
    }
}
```

Order: `config` on every provider, then the application's `with_config`; `register` on every provider (configuration is final here); `boot` once at startup. `register` cannot resolve services (they are lazy); resolve dependencies inside the service factory.

`Registrar` builders and their `src/app.rs` counterparts:

| Builder | Registers | App counterpart |
| --- | --- | --- |
| `routing()` | Routes and embedded assets | `with_routing` |
| `middleware()` | Global, `web`, `api` middleware | `with_middleware` |
| `views()` | View namespaces, engines, shared data | `with_views` |
| `events()` | Event listeners | `with_events` |
| `commands()` | Console commands | `with_commands` |
| `schedule()` | Scheduled tasks | `with_schedule` |
| `ticks()` | Ticks in server and workers | `with_ticks` |
| `errors()` | Error statuses and renderers | `with_errors` |
| `logging()` | `tracing` layers | `with_logging` |
| `head()` | Default `<head>` tags | `with_head` |
| `migrations()` | Package migrations | `with_migrations` |
| `sessions()`, `cache()`, `mail()`, `queue()`, `features()` | Custom drivers (e.g. a mail transport) | `with_services` |

Packages cannot register authentication guards.

### 8.3 Installing into this application

```shell
cargo add example-package            # or: cargo add --path ../example-package
```

Then register the provider in `src/app.rs`. Providers run in the order added; the application's own `with_*` callbacks always run after all providers:

```rust
use laravel::Application;

Application::configure()
    .with_providers(|providers| {
        providers.add(example_package::InspireServiceProvider);
    })
```

### 8.4 Configuration, services, routes, middleware

Config sections derive `Section` with `#[env("INSPIRE_HEADER", default = true)]`-style fields (exactly as `src/config/services.rs` does in this app) and are loaded in the provider's `config` via `config.discover(env!("CARGO_CRATE_NAME"), env)`. Consumers override with `config.section_mut::<InspireConfig>().header = false` in `with_config`.

Services: `app.singleton(async |app| { ... })` in `register`, or `#[singleton]`/`#[bind]` functions plus `app.discover(env!("CARGO_CRATE_NAME"))`. Routes: `app.routing().web(|route| route.get("/inspire", inspire))` with `pub` handlers so consumers can `route!(example_package::inspire)`. Middleware: `app.middleware().web(|web| web.append(AddInspiration))`; consumers can `web.remove::<AddInspiration>()`.

### 8.5 Views, assets, migrations, commands

```rust
fn register(&self, app: &mut Registrar) {
    app.views().namespace("inspire", laravel::embed!("resources/views"));
    app.routing().assets("inspire", laravel::embed!("public"));
}
```

Render with `view("inspire::quote", data! { quote })`; override at `resources/views/vendor/inspire/quote.html`. Assets serve at `/vendor/inspire/<path>` with a content-hash query string, referenced via `vendor_asset("inspire", "inspire.css")`; override by placing files in `public/vendor/inspire/`. In debug builds embedded files are read from disk so edits show without recompiling. Vite-built assets: set `base: '/vendor/<ns>/'`, output deterministic names into `dist/`, embed `dist`, and add `dist/**` to `[package] include`.

Migrations: declare `laravel::db::migrations!(fn migrations = "database/migrations");` (the same macro `src/app.rs` uses here) and call `app.migrations().add(migrations())` in `register`, with a `build.rs` printing `cargo::rerun-if-changed=database/migrations`. Commands: `#[command("inspire:list")] pub async fn list_quotes(console: &mut Console, quotes: Inject<Quotes>)` discovered via `app.discover(..)`; scheduled tasks via `app.schedule().command("billing:sync-invoices").daily_at("08:00")`. Errors: `#[derive(Status)] #[status(402)]` on error types, plus `app.errors().dont_report::<E>()` / `.render(..)`. Logging: `app.logging().layer(..)`.

### 8.6 Boot checks and testing packages

Returning `Err` from `boot` stops the application at startup and names the provider. Package tests live in `tests/` and build a minimal application from `Application::configure().for_testing(env!("CARGO_MANIFEST_DIR")).with_providers(..)`, exposing a `create()` helper passed to `#[laravel::test(app = create)]` so every test boots an isolated app:

```rust
fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(InspireServiceProvider);
        })
}

fn create() -> Application {
    configure().create()
}
```

Per-test overrides use `configure().with_envs([..]).create()`; boot checks are tested with `.create().boot().await.expect_err(..)`. Features needed only for tests (e.g. `minijinja`) go in `[dev-dependencies]`.

---

## 9. Where it lives in this project

| Concern | Location today | Status |
| --- | --- | --- |
| Channel authorization | `/var/www/felipe/src/routes/channels.rs` | Contains only the starter `channel.private("example-channel", async \|\| true);`. Wired in `src/app.rs` via `routing.channels(routes::channels::routes)`; `route:list` shows `POST /broadcasting/auth → laravel::channels::Channels`. |
| Broadcast connection | `.env.example`: `BROADCAST_CONNECTION=log`; `REVERB_APP_ID/KEY/SECRET` empty; `REVERB_HOST=localhost`, `REVERB_PORT=8080`, `REVERB_SCHEME=http`; `VITE_REVERB_*` mirror them | Logs broadcasts; nothing reaches a browser until `reverb` is enabled and credentials set. |
| `reverb` Cargo feature | `Cargo.toml`: `laravel-rust = { version = "0.2", features = ["database-postgres", "redis", "sqs"] }` | Not enabled. Add `"reverb"` to run `laravel reverb:start` locally. |
| Mail | `.env.example`: `MAIL_MAILER=log`, `MAIL_FROM_ADDRESS=hello@example.com`, `MAIL_FROM_NAME="${APP_NAME}"`, `RESEND_API_KEY=` | No `src/mail.rs` and no `resources/views/mail/` yet (`resources/views/` holds only `app.html`). `ses` feature not enabled. |
| SMS | `.env.example`: `SMS_SENDER=log`, `SMS_FROM=`, `TELNYX_KEY=`, `TELNYX_MESSAGING_PROFILE_ID=` | Logs only. |
| Slack | `.env.example`: `SLACK_BOT_TOKEN=`, `SLACK_SIGNING_SECRET=` | No actions or interactions route yet. |
| Notifications | None | No `src/notifications.rs`; `User` in `src/models/user.rs` implements none of `ReceivesMail`/`ReceivesSms`/`ReceivesSlack`. |
| Events | `src/events/mod.rs` has `ExampleEvent { pub id: u64 }` with no `broadcast(..)` option | Not broadcast. |
| Queue | `.env.example`: `QUEUE_CONNECTION=database` | Queued mail, SMS, notifications, Slack actions, and broadcasts all need a running worker. |
| Tests | `src/testing.rs` forces `BROADCAST_CONNECTION=discard`, `MAIL_MAILER=log`, `SMS_SENDER=log`, `QUEUE_CONNECTION=sync` | Fakes (`mail::fake`, `sms::fake`, `notification::fake`, `broadcast::fake`) layer on top of these. |

To add the pieces:

1. **Mailables**: create `src/mail.rs` (or `src/mail/mod.rs`), declare `pub mod mail;` in `src/lib.rs`, add templates under `resources/views/mail/<kebab-name>.html`, and implement `From<&User> for Address` in `src/models/user.rs`.
2. **Notifications**: create `src/notifications.rs`, declare `pub mod notifications;` in `src/lib.rs`, implement `ReceivesMail`/`ReceivesSms`/`ReceivesSlack` on `User` (and `Team` if added).
3. **Broadcast events**: add `#[event(broadcast(private = "..."))]` to structs in `src/events/mod.rs`; replace `example-channel` in `src/routes/channels.rs` with real patterns and `Authenticated<User>` checks.
4. **Slack actions**: define `#[slack::action]` structs in a module declared in `src/lib.rs`, and add `route.post("/slack/interactions", slack::interactions)` to `src/routes/api.rs` before the existing `route.fallback(..)`.
5. **Custom mail transport or SMS sender**: `with_config`/`with_services` in `src/app.rs` as shown in sections 2.7 and 3.1.

---

## 10. Footguns and gotchas for a PHP developer

1. **No SMTP.** `MAIL_MAILER=smtp` does not exist. Choices are `log`, `resend`, `ses` (feature-gated), `failover`, or your own `Transport`. Mailpit/Mailhog workflows need a custom transport.
2. **Mail is rendered at the call site, not on the worker.** `queue` renders and encrypts the email immediately. Template errors fail the HTTP request; a delayed email shows stale data. For data-as-of-send, dispatch your own `#[job]` that calls `send`.
3. **Mailable view names come from the struct.** `OrderShipped` looks for `resources/views/mail/order-shipped.html` unless `view = ".."` is set. Views are MiniJinja (`{% extends %}`, `{% import %}`, `{% call %}`), not Blade and not Markdown.
4. **Sending consumes the mailable/notification.** `mail::to(&u).queue(mailable)` moves the value. Clone first if you need it afterwards. `build(&self)` borrows so the fake can keep it.
5. **Mail views have no request context.** No session, no `errors`, no `laravel::view::share` data. Compute URLs in a constructor with `route!` before sending.
6. **Recipients need `From<&User> for Address`.** Without that impl, `mail::to(&user)` does not compile. Notifications use the separate `ReceivesMail::mail_address` trait.
7. **Notification channels are compile-time.** Writing an `sms` method and sending to a type without `ReceivesSms` is a compile error, not a runtime skip. Returning `None` from a `Receives*` method is the runtime skip.
8. **No `database` or `broadcast` notification channels.** There is no `notifications` table or `toArray`. Persist in-app notices with your own model; push realtime with broadcast events.
9. **`channels()` cannot await.** Preload whatever it needs on the notifiable or notification.
10. **Fakes shadow each other.** With `notification::fake()` active, notification emails do not reach `mail::fake()`. An `event` fake suppresses broadcasting, so test broadcasts with `broadcast::fake()` alone.
11. **Queued everything, gated by transactions.** Mail `queue`, SMS `queue`, notification `queue`, Slack actions, and broadcast events all go through the queue (`QUEUE_CONNECTION=database` here); without a worker nothing is delivered. `laravel dev` starts a worker; `reverb:start` must be started separately. All of them wait for the enclosing DB transaction to commit and are discarded on rollback.
12. **`BROADCAST_CONNECTION` unset means `discard`,** not an error. In `.env.example` it is `log`; in tests `src/testing.rs` forces `discard`.
13. **Channel patterns have no prefix; Echo names do.** Register `orders.{order}`, listen on `orders.42`, assert on `private-orders.42` in tests. Each `{param}` matches one dot-separated segment. Echo also needs `namespace: false` and a leading dot for event names containing dots (`'.order.shipped'`).
14. **The starter channel authorizes everyone.** `channel.private("example-channel", async || true)` lets guests subscribe. Extract `Authenticated<User>` in real callbacks to get the automatic `403`.
15. **Broadcast payload is only `pub` fields.** `pub(crate)` and private fields are dropped; `#[event(skip)]` removes a `pub` field. All subscribers get the same payload.
16. **`reverb` feature is only for the local server.** Publishing to managed Reverb works without it. `REVERB_SERVER_HOST/PORT` (bind) differ from `REVERB_HOST/PORT` (where clients connect).
17. **SMS is Telnyx, E.164 only.** `555-0123` fails validation. `send` returning `Ok` means Telnyx accepted it, not that the carrier delivered it.
18. **Slack escapes everything by default.** Plain strings cannot mention `@channel`; use `slack::markdown!`/`slack::mention`. Never pass user text to `Markdown::raw`. Block Kit limits are enforced before sending, so oversized messages fail tests. Anyone who can see a message can click its buttons, so authorize inside `handle`; `slack::interactions` must live in `routes::api` (no CSRF) and responds via the queue.
19. **No package auto-discovery, and `register` cannot resolve services.** Every provider is added explicitly with `.with_providers(..)`; package `config` runs before the app's `with_config`, and the app's callbacks always win. Resolve dependencies in the singleton factory or in `boot`. Packages must disable default features on `laravel-rust`, or they drag Inertia and MiniJinja into every consumer.

---

## 11. Doc references

All paths are under `/home/felipe/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-0.2.0/docs/`.

- `mail.md`: `#configuration`, `#mailers`, `#resend`, `#transport-options`, `#amazon-ses`, `#failing-over`, `#defining-your-own-mailers`, `#writing-mailables`, `#building-the-message-yourself`, `#mail-views`, `#mail-components`, `#plain-text-versions`, `#customizing-the-layout`, `#customizing-the-components`, `#previewing-mail`, `#sending-mail`, `#recipients`, `#queueing-mail`, `#sending-in-the-background`, `#attachments`, `#inline-images`, `#writing-a-transport`, `#testing`.
- `notifications.md`: `#writing-notifications`, `#mail-messages`, `#sms-messages`, `#slack-messages`, `#notifiables`, `#sending-notifications`, `#queueing-notifications`, `#choosing-channels`, `#package-channels`, `#sending-through-a-package-channel`, `#writing-a-channel`, `#testing`.
- `sms.md`: `#configuration`, `#telnyx`, `#adding-senders`, `#sending-messages`, `#phone-numbers`, `#queueing-messages`, `#testing`.
- `slack.md`: `#setting-up-a-slack-app`, `#routing-notifications`, `#posting-to-your-own-workspace`, `#posting-to-your-users-workspaces`, `#writing-messages`, `#text-and-escaping`, `#blocks`, `#message-options`, `#slacks-limits`, `#buttons-and-menus`, `#receiving-interactions`, `#writing-actions`, `#menus`, `#replying-to-the-user`, `#testing`.
- `broadcasting.md`: `#configuration`, `#broadcasting-events`, `#channels`, `#the-payload`, `#custom-broadcasts`, `#authorizing-subscriptions`, `#receiving-broadcasts`, `#installing-echo`, `#listening-for-events`, `#public-and-presence-channels`, `#client-events`, `#connection-status`, `#dispatch-options`, `#one-off-broadcasts`, `#delivery-and-transactions`, `#testing`.
- `websockets.md`: `#the-pusher-protocol`, `#installation`, `#application-credentials`, `#server-address`, `#tls`, `#allowed-origins`, `#connection-timeouts-and-limits`, `#client-events`, `#rate-limiting`, `#serving-multiple-applications`, `#running-the-server`, `#debugging`, `#production`.
- `packages.md`: `#creating-a-package`, `#service-providers`, `#what-a-provider-can-add`, `#installing-a-package`, `#registering-the-provider`, `#configuration`, `#services`, `#routes`, `#middleware`, `#views`, `#assets`, `#building-assets-with-vite`, `#migrations`, `#commands`, `#errors`, `#logging`, `#checks-at-boot`, `#testing-packages`.

Project files consulted: `/var/www/felipe/src/app.rs`, `/var/www/felipe/src/routes/channels.rs`, `/var/www/felipe/src/routes/api.rs`, `/var/www/felipe/src/lib.rs`, `/var/www/felipe/src/events/mod.rs`, `/var/www/felipe/src/testing.rs`, `/var/www/felipe/.env.example`, `/var/www/felipe/Cargo.toml`.
