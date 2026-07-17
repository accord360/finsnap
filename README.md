# FinSnap

FinSnap is a full-stack expense sharing app for tracking shared spending, group
expenses, balances, and settlements. The repository is a Rust workspace with an
Axum/Postgres API, a Dioxus client, and a shared crate for DTOs and domain types.

## What is in this repo

| Path | Purpose |
| --- | --- |
| `apps/finsnap-api` | Axum REST API, SQLx repositories, auth, email flows, migrations |
| `apps/finsnap-ui` | Dioxus 0.7 client for web, desktop, Android, and iOS |
| `packages/finsnap-shared` | Shared Rust models and DTOs used by the API and UI |
| `docs/development.md` | Detailed local development and mobile build guide |
| `docker-compose.yml` | Local Postgres, Jaeger, and migration helper services |

Default local ports:

| Service | URL |
| --- | --- |
| UI | `http://localhost:3000` |
| API | `http://localhost:3001` |
| Postgres | `localhost:5432` |
| Jaeger UI | `http://localhost:16686` |

## Features

- Email/password signup and login.
- Google and Facebook login flows.
- JWT-protected user profile, group, expense, balance, and settlement APIs.
- Group expense tracking with members and per-group expense lists.
- Shared money-safe types using `rust_decimal`.
- SQL migrations embedded and run by the API.
- Cross-platform Dioxus UI with web, desktop, Android, and iOS targets.
- OpenTelemetry tracing with local Jaeger support.

## Prerequisites

- Rust stable.
- Docker, unless you provide your own Postgres instance.
- Dioxus CLI 0.7.x for the UI:

```bash
cargo install dioxus-cli@0.7.9 --locked
```

For mobile builds, see [docs/development.md](docs/development.md).

## Quick start

From the workspace root:

```bash
cp apps/finsnap-api/.env.example apps/finsnap-api/.env
```

Edit `apps/finsnap-api/.env` and set at least:

```bash
JWT_SECRET=$(openssl rand -hex 32)
```

The default `DATABASE_URL`, `HOST`, and `PORT` values already match
`docker-compose.yml`.

Start local infrastructure and run migrations:

```bash
docker compose up -d postgres jaeger
cargo run -p finsnap-api --bin db_migrate
```

Run the API:

```bash
cargo run -p finsnap-api
```

Run the UI in another terminal:

```bash
cd apps/finsnap-ui
./serve.sh
```

Open `http://localhost:3000`. The API health check is available at
`http://localhost:3001/health`.

## Common commands

```bash
# Run all tests
cargo test

# Lint all targets
cargo clippy --all-targets

# Format the workspace
cargo fmt

# Re-run database migrations
cargo run -p finsnap-api --bin db_migrate

# Reset local Postgres data
docker compose down -v
```

UI platform targets:

```bash
cd apps/finsnap-ui
./serve.sh --platform web
./serve.sh --platform desktop
./serve.sh --platform android
./serve.sh --platform ios
```

## Docker images

Build the API image from the workspace root:

```bash
docker build -f apps/finsnap-api/Dockerfile.api -t finsnap-api .
```

Run it with production configuration supplied through environment variables:

```bash
docker run --rm -p 3001:3001 \
  -e DATABASE_URL=postgres://postgres:password@host.docker.internal:5432/finsnap \
  -e JWT_SECRET="$(openssl rand -hex 32)" \
  -e APP_ENVIRONMENT=local \
  -e PUBLIC_APP_URL=http://localhost:3000 \
  -e PUBLIC_API_URL=http://localhost:3001 \
  -e GOOGLE_CLIENT_ID=your-web-client-id.apps.googleusercontent.com \
  finsnap-api
```

Build the web UI image:

```bash
docker build -f apps/finsnap-ui/Dockerfile.web -t finsnap-web .
```

Run the static web image:

```bash
docker run --rm -p 3000:80 finsnap-web
```

Or run the stack through Compose:

```bash
docker compose up --build api web
```

That starts Postgres, Jaeger, the API on `http://localhost:3001`, and the web UI
on `http://localhost:3000`.

## Configuration

### API

`apps/finsnap-api/.env` is loaded automatically in debug builds. Important
variables include:

| Variable | Purpose |
| --- | --- |
| `DATABASE_URL` | Postgres connection string |
| `HOST` / `PORT` | API bind address |
| `JWT_SECRET` | JWT signing key; use at least 32 bytes of random data |
| `APP_ENVIRONMENT` / `PUBLIC_APP_URL` / `PUBLIC_API_URL` | Public client configuration returned by `/public/config` |
| `GOOGLE_CLIENT_ID` | Public Google web OAuth client ID |
| `GOOGLE_DESKTOP_CLIENT_ID` / `GOOGLE_DESKTOP_CLIENT_SECRET` | Native OAuth loopback credentials |
| `FACEBOOK_APP_ID` / `FACEBOOK_APP_SECRET` | Meta/Facebook OAuth credentials |
| `SMTP_*` | Optional email delivery; unset values log verification codes locally |
| `CORS_ALLOWED_ORIGINS` | Comma-separated production CORS allowlist |
| `OTLP_ENDPOINT` | OpenTelemetry collector endpoint; defaults to `http://localhost:4317` |

Release builds do not read a local `.env` file unless `LOAD_DOTENV=1` is set.

### UI

The UI loads public URLs and platform-specific OAuth identifiers from
`GET /public/config` before rendering. Deployed web builds discover the initial
endpoint from the browser origin plus `/api`; native builds use their bootstrap
API URL. Actual OAuth secrets remain available only to the API.

## API surface

Public routes:

- `GET /health`
- `GET /public/config`
- `POST /public/auth/signup`
- `POST /public/auth/login`
- `POST /public/auth/google`
- `POST /public/auth/facebook`
- `POST /public/auth/password-setup/start`
- `POST /public/auth/password-setup/confirm`

The previous `/auth/*` public paths remain as compatibility aliases.

Protected routes require `Authorization: Bearer <token>`:

- Profile and account: `/profile/name`, `/auth/password-reset/*`,
  `/auth/email-change/*`
- Users: `/users`, `/users/{id}`
- Groups: `/groups`, `/groups/{id}`, `/groups/{id}/members`,
  `/groups/{id}/members/{user_id}`, `/groups/{id}/expenses`
- Expenses: `/expenses`, `/expenses/{id}`
- Settlements: `/settlements`
- Balances: `/balances`

## Development notes

- The API runs SQL migrations on startup and also exposes a `db_migrate` binary
  for explicit migration runs.
- `docker compose up -d postgres jaeger` starts the services most local
  development needs.
- Dioxus 0.7 handles Tailwind automatically through `apps/finsnap-ui/tailwind.css`.
- Android and iOS app icons/display names need the helper scripts under
  `apps/finsnap-ui/scripts/` after Dioxus regenerates mobile bundles.

For deeper setup details, real-device Android testing, iOS simulator notes, and
troubleshooting, read [docs/development.md](docs/development.md).
