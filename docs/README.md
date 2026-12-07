# Portfolio — Architecture & Framework Documentation

Documentation for building this application on **Laravel for Rust** (`laravel-rust` 0.2.0, beta). Written for a developer who knows Laravel PHP and is new to Rust. Every claim was checked against the version-matched guides bundled in the installed crate and against this project's source.

| # | Document | Covers |
| --- | --- | --- |
| 01 | [Architecture Overview](01-architecture-overview.md) | Stack, boot sequence, request lifecycle, discovery model, module map, current project state |
| 02 | [Directory Structure](02-directory-structure.md) | Every file in the skeleton with its PHP equivalent |
| 03 | [Foundation: Builder, Config, Container, Context, Errors, Logging](03-foundation-config-container-errors.md) | `src/app.rs`, `.env`, `src/config/`, `#[singleton]`/`Inject`, `laravel::Result`, tracing |
| 04 | [HTTP Layer](04-routing-handlers-middleware.md) | Routing, handlers & extractors, middleware groups, requests, responses, sessions, cookies, CSRF, rate limiting |
| 05 | [Validation & Typed Input](05-validation-and-input.md) | `#[laravel::input]`, `Valid<T>`, `Query<T>`, rule catalog, custom rules |
| 06 | [Database Layer](06-database-migrations-queries.md) | Connections, forward-only migrations, schema builder, query builder, seeding, pagination, Redis |
| 07 | [Models, Relationships, Factories](07-models-relationships-factories.md) | `#[model]`, typed columns, eager loading, `create!`/`update!`, factories, search |
| 08 | [Auth & Security](08-auth-and-security.md) | Guards, `Authenticated<User>`, policies, hashing, encryption, verification, password reset, social login |
| 09 | [Background Work & Console](09-queues-events-scheduling-workflows-console.md) | Jobs, events/listeners, schedule, tasks, durable workflows, commands |
| 10 | [Frontend](10-frontend-inertia-views-templates.md) | Inertia v3 + React, root view, MiniJinja templates, head metadata, Vite Plus |
| 11 | [Testing](11-testing.md) | `#[laravel::test]`, HTTP assertions, DB isolation, fakes, direct job tests |
| 12 | [Infrastructure Services](12-cache-storage-http-client-features-utilities.md) | Cache, storage, HTTP client, feature flags, processes, time/strings |
| 13 | [Communication & Realtime](13-mail-notifications-broadcasting-websockets-packages.md) | Mail, notifications, SMS, Slack, broadcasting, WebSockets, package development |
| 14 | [Developer Workflow, CLI, CI & Deployment](14-developer-workflow-cli-deployment.md) | Daily commands, full command list, docs location, CI, production |
| 15 | [PHP → Rust Cheatsheet](15-php-to-rust-cheatsheet.md) | Translation tables and the Rust language concepts you need |

## Authoritative sources

- Bundled docs for the installed version (preferred): run `.agents/skills/writing-laravel-rust-apps/scripts/docs-path.sh` (needs `cargo` on `PATH`) → `.../laravel-rust-0.2.0/docs/documentation.md`.
- Online: https://laravel.com/rust/docs (may describe a newer release).
- Project conventions: [AGENTS.md](../AGENTS.md) and [.agents/skills/](../.agents/skills/).

## Before the first `cargo test` / `migrate`

PostgreSQL is not running on this machine (nothing on 127.0.0.1:5432) and the `laravel` CLI is not installed. See [14-developer-workflow-cli-deployment.md](14-developer-workflow-cli-deployment.md#prerequisites-on-this-machine).
