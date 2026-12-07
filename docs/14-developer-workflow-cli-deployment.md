# Developer Workflow, Console Commands, CI & Deployment

Day-to-day commands for this project, the full built-in command list captured from the compiled binary, how to find the authoritative docs, and how production deployment works. Sources: `development.md`, `installation.md`, `deployment.md`, `console.md`, the project's `package.json`, `ci.yml`, and the output of `cargo run -- list` / `route:list`.

---

## Coming from Laravel PHP

| PHP habit | Laravel for Rust |
| --- | --- |
| `php artisan serve` + `npm run dev` in two terminals | `npm run dev` (or `laravel dev`) runs **server + queue worker + Vite** together, with auto-rebuild on Rust changes |
| `php artisan <cmd>` | `laravel <cmd>` (CLI not installed on this machine) or `cargo run -- <cmd>`; in production `./portfolio <cmd>` |
| `composer install` | `cargo build` (first build compiles the whole dependency graph; later builds are incremental) |
| `composer update laravel/framework` | edit `Cargo.toml` version, `cargo update -p laravel-rust`, then read bundled `docs/upgrade.md` |
| `php artisan make:controller/model/...` | only `make:migration` exists. Handlers, models, jobs are plain files you write (see the templates in docs 04, 07, 09) |
| `php artisan migrate:rollback` | **does not exist**; `migrate:fresh` drops everything and re-runs |
| `php artisan test` / `vendor/bin/pest` | `cargo test` (`cargo test posts` filters by name) |
| `./vendor/bin/pint`, PHPStan | `cargo fmt`, `cargo clippy --all-targets` |
| `php artisan tinker` | no REPL; write a test or a throwaway `#[command]` |
| `php artisan config:cache`, `route:cache`, `optimize` | not needed: everything is compiled |
| `php artisan key:generate` | `key:generate` (same; `--show` prints without writing) |
| `php artisan queue:work`, `schedule:run`, `schedule:work` | same names |
| `php artisan vendor:publish` | not applicable |
| `php artisan storage:link` | not needed; `/storage` is served from `storage/app/public` by the framework |
| Laravel Herd / Valet / Sail | none; the binary **is** the web server (Hyper on 127.0.0.1:8000). Only MySQL (and optionally Redis) needs installing |

---

## Prerequisites on this machine

| Tool | Status | Notes |
| --- | --- | --- |
| Rust 1.100.1 | installed | `~/.cargo/bin` must be on `PATH` (`export PATH="$HOME/.cargo/bin:$PATH"`, normally added to `~/.bashrc` by rustup) |
| Node 22.22.1 | installed | OK for `package.json` engines |
| `laravel` CLI | **missing** | install with `curl -fsSL https://laravel.com/install.sh \| sh` (puts `laravel` in `~/.laravel/bin`), or keep using `cargo run --` |
| MySQL | **running** on 127.0.0.1:3306, but `.env` has no `root` password, so connections are refused (`Access denied`) | required by `migrate`, `cargo test`, sessions (`SESSION_DRIVER=database`), cache and queue (database drivers). Alternative: switch to SQLite (below) |
| Redis | not required | only if you set `CACHE_STORE`/`SESSION_DRIVER`/`QUEUE_CONNECTION` to `redis` |
| python3 | needed by `docs-path.sh` | |

### Option: SQLite for local development
In `Cargo.toml` replace `database-mysql` with `database-sqlite` (both can't easily coexist for one `DB_CONNECTION`), then in `.env`:
```ini
DB_CONNECTION=sqlite
DATABASE_URL=sqlite://storage/app/database.sqlite?mode=rwc
```
The docs recommend developing on the same database as production (CI uses MySQL 8.4), so prefer installing MySQL.

---

## First run checklist

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cd /var/www/felipe

# 1. Database (MySQL example)
#    create a database named `laravel` or set DATABASE_URL; `migrate` offers to create it
cargo run -- migrate            # creates users, sessions, cache*, jobs/job_batches/failed_jobs
cargo run -- db:seed            # optional: Test User (test@example.com / "password")

# 2. Frontend deps are installed already (node_modules present). Otherwise: npm ci

# 3. Run everything
npm run dev                     # server :8000, queue worker, Vite dev server

# 4. Verify
cargo run -- route:list
cargo test                      # needs the database
cargo fmt && cargo clippy --all-targets
npm run types:check && npm run check
```

Visit http://127.0.0.1:8000. Health check: `GET /up` → 200.

---

## Daily loop

| Task | Command |
| --- | --- |
| Run server only (auto-restart via nodemon) | `npm run dev:server` |
| Run queue worker only | `npm run dev:queue` |
| Run Vite only | `npm run dev:vite` |
| Add a migration | `cargo run -- make:migration create_posts_table` → edit `database/migrations/<ts>_create_posts_table.rs` → `cargo run -- migrate` |
| Reset DB locally | `cargo run -- migrate:fresh` (then `db:seed`) |
| Migration status | `cargo run -- migrate:status` |
| Dump schema | `cargo run -- schema:dump` → `database/schema/` |
| List routes | `cargo run -- route:list` |
| List scheduled tasks | `cargo run -- schedule:list` |
| Run one test | `cargo test the_welcome_page_renders` ; show output: `cargo test -- --nocapture` |
| Lint strictly like CI | `cargo clippy --all-targets -- -D warnings` |
| Clean only this project's artifacts | `cargo clean --workspace` (never bare `cargo clean`: it wipes the shared cache for every Laravel Rust app) |
| Production build locally | `npm run build && cargo build --release` → `target/release/portfolio` |

Hot reload behaviour with `npm run dev`: saving under `src/`, `database/migrations`, `database/schema`, `Cargo.toml`, `Cargo.lock`, `.env` rebuilds and restarts the server and worker, then the browser reloads (the `laravel:restarted` event in `resources/js/app.tsx`). Edits in `resources/` hot-reload through Vite; `resources/views/**` triggers a full page refresh.

---

## Built-in console commands (from `cargo run -- list` on this binary)

```
Laravel for Rust 0.2.0
Usage: portfolio [OPTIONS] <COMMAND>
  -q, --quiet   -v, --verbose...   -n, --no-interaction   -h, --help   -V, --version

  help                  Display help for a command
  inspire               Display an inspiring quote...          (app command, src/console/inspire.rs)
  list                  List the available commands
  migrate               Run the pending migrations             (--force in production)
  serve                 Serve the application                  (same as no command)

 cache     cache:clear, cache:prune
 db        db:seed
 feature   feature:purge
 key       key:generate
 make      make:migration
 migrate   migrate:fresh, migrate:status
 queue     queue:work, queue:clear, queue:continue, queue:failed, queue:flush, queue:forget,
           queue:pause, queue:prune-batches, queue:restart, queue:retry, queue:retry-batch
 route     route:list
 schedule  schedule:run, schedule:work, schedule:list, schedule:interrupt, schedule:clear-cache
 schema    schema:dump
 workflow  workflow:list, workflow:show, workflow:cancel, workflow:prune, workflow:recover, workflow:retry
```

Compared with artisan, note what is absent: no `make:*` generators except migrations, no `route:cache`/`config:cache`, no `migrate:rollback`, no `tinker`, no `storage:link`, no `down`/`up` maintenance mode, no `optimize`. `reverb:start` appears only with the `reverb` Cargo feature.

Your own commands: `#[command("name")] async fn name(console: &mut Console, ...)` in `src/console/`, declared in `src/console/mod.rs`. Details in [09-queues-events-scheduling-workflows-console.md](09-queues-events-scheduling-workflows-console.md).

---

## Reading the version-matched docs

The `laravel-rust` crate ships its complete documentation. Because the framework is pre-1.0 and changes fast, **these files, not the website, are authoritative for this project**:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
.agents/skills/writing-laravel-rust-apps/scripts/docs-path.sh
# → /home/felipe/.cargo/registry/src/index.crates.io-.../laravel-rust-0.2.0/docs
```

Start with `documentation.md` (table of contents). The docs in this folder cite those guide filenames. The online docs at https://laravel.com/rust/docs are the same Markdown rendered for the latest release.

Also installed: `UPGRADE.md` / `docs/upgrade.md` with breaking changes per version (0.2.0 moved `laravel::db::migrations!` to module level, made DB connections sticky by default, changed the `jobs` index to `(queue, id)`).

---

## Upgrading the framework

Follow `.agents/skills/upgrading-laravel-rust/SKILL.md`:

```bash
cargo pkgid laravel-rust            # current
cargo info laravel-rust             # latest
# edit Cargo.toml version (e.g. "0.3"), keep features
cargo update -p laravel-rust
.agents/skills/writing-laravel-rust-apps/scripts/docs-path.sh   # read <docs>/upgrade.md of the NEW version
cargo fmt && cargo clippy --all-targets && cargo test && cargo run -- route:list
```

---

## Continuous integration (`.github/workflows/ci.yml`)

- **Rust job**: MySQL 8.4 service container; `cargo fmt --check`; `Swatinem/rust-cache`; `cargo clippy --all-targets -- -D warnings`; `cargo test` with `DATABASE_URL=mysql://root:password@127.0.0.1:3306/laravel`. `CARGO_BUILD_BUILD_DIR='{workspace-root}/target'` overrides the shared build dir so caching works in CI.
- **Frontend job**: Node 24, `npm ci`, `npm run types:check`, `npm run check`, `npm run build`.
- Triggers: push to `main`/`master`/`0.x`, every pull request. Clippy warnings fail the build, so run `cargo clippy --all-targets -- -D warnings` locally before pushing.

The project is not yet a git repository; `git init` is needed before CI matters.

---

## Deployment (from `deployment.md`)

**Build**
```bash
cargo build --release          # → target/release/portfolio (migrations compiled in)
npm run build                  # → public/build/   (or npm run build:ssr + INERTIA_SSR=true)
```

**Ship next to the binary**: `public/`, `resources/views/`, `storage/`, and `bootstrap/ssr/` if SSR. Start the binary from that directory, or set `APP_BASE_PATH=/srv/app` in the process manager's environment (not in `.env`).

**Minimum production env**
```ini
APP_ENV=production
APP_DEBUG=false
APP_KEY=base64:...            # ./portfolio key:generate --show ; different from local
APP_URL=https://example.com   # also used by the trusted-hosts middleware
DATABASE_URL=mysql://app:secret@db.internal/portfolio
SERVER_HOST=0.0.0.0           # in containers / behind a load balancer
SERVER_PORT=8000
```

**Processes** (systemd, Docker, etc.):
- `./portfolio` – web server. Graceful `SIGTERM` shutdown: stops accepting, waits `SERVER_SHUTDOWN_TIMEOUT` (20 s default) for in-flight requests, then 503s the rest. `SERVER_MAX_CONNECTIONS` (8192 default) caps concurrent TCP connections.
- `./portfolio queue:work` – at least one worker; restart on every deploy (it runs the code it was compiled with).
- cron: `* * * * * cd /srv/app && ./portfolio schedule:run >> /dev/null 2>&1` (or `schedule:work` as a long-running process). Run `schedule:interrupt` after deploying if you use sub-minute tasks.
- Deploy step: `./portfolio migrate --force` from **one** server.

**Behind a proxy / load balancer**: `middleware.trust_proxies(["10.0.0.0/8"])` (or `"*"`) in `with_middleware` so `request.ip()` and generated `https://` URLs are right. Health check: `GET /up`.

**Laravel Cloud**: supported out of the box (listens on the port Cloud assigns, per-environment `APP_KEY`). Build commands `cargo build --release` and `npm ci && npm run build`; deploy command `portfolio migrate --force`; queues via the `sqs` feature with `QUEUE_CONNECTION=cloud`; scheduler toggle runs `schedule:run`; use `on_one_runner` for tasks that must not run on every instance and a shared `CACHE_STORE`.

**Storage in production**: local `storage/` is per-server and often erased on deploy; use Laravel Cloud Object Storage (no extra feature) or an S3-compatible disk (`s3` Cargo feature).

---

## Doc references
`development.md` (running locally, verification commands, shared build cache, cleaning, agents), `installation.md` (prerequisites, CLI, databases, running), `deployment.md` (all sections), `console.md` (commands), `upgrade.md`, `structure.md`.
