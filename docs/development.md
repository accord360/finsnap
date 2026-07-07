# FinSnap — Development Guide

Everything you need to run FinSnap locally, develop day-to-day, and produce an
installable Android APK (or iOS build) for testing on a real device.

---

## 1. Architecture at a glance

A Cargo workspace with two apps and one shared crate:

| Path | What it is | Runs on |
|---|---|---|
| `apps/finsnap-api` | Axum + SQLx (Postgres) REST API | `http://localhost:3001` |
| `apps/finsnap-ui` | Dioxus 0.7 app (web / desktop / Android / iOS) | web dev server on `http://localhost:3000` |
| `packages/finsnap-shared` | Types shared between API and UI | — |

Supporting services (via `docker-compose.yml`): **Postgres** (`:5432`) and
**Jaeger** tracing (UI `:16686`, OTLP `:4317/:4318`).

Default ports: UI **3000**, API **3001**, Postgres **5432**, Jaeger UI **16686**.

---

## 2. Prerequisites

- **Rust** (stable) — <https://rustup.rs>
- **Dioxus CLI** `dx` 0.7.x — `cargo install dioxus-cli@0.7.9 --locked`
- **Docker** (for Postgres + Jaeger) — or a local Postgres 16
- **Android** (for APK builds): Android SDK + NDK (Android Studio installs both).
  `adb` should be on your `PATH` (e.g. `~/Library/Android/sdk/platform-tools`).
- **iOS** (macOS only): full **Xcode** (not just Command Line Tools) —
  `sudo xcode-select -s /Applications/Xcode.app/Contents/Developer`
- **ngrok** (optional, for on-device testing without USB) — `brew install ngrok`

---

## 3. First-time setup

```bash
# 1. Env files (both are gitignored; only *.example is committed)
cp apps/finsnap-api/.env.example apps/finsnap-api/.env
cp apps/finsnap-ui/.env.example  apps/finsnap-ui/.env
#    Then fill in secrets in apps/finsnap-api/.env (JWT_SECRET, OAuth, SMTP…).
#    Generate a JWT secret:  openssl rand -hex 32

# 2. Start Postgres (+ Jaeger) and apply DB migrations
docker compose up -d postgres jaeger
cargo run -p finsnap-api --bin db_migrate      # applies apps/finsnap-api/migrations/*
```

`apps/finsnap-api/.env` defaults (`DATABASE_URL=postgres://postgres:password@localhost:5432/finsnap`,
`HOST=127.0.0.1`, `PORT=3001`) already match the docker-compose Postgres.

---

## 4. Everyday commands

### Run the API
```bash
cargo run -p finsnap-api          # http://localhost:3001  (auto-loads .env in debug)
```
Health check: `curl http://localhost:3001/health` → `OK`.

### Run the UI
From `apps/finsnap-ui`:
```bash
./serve.sh                        # web on http://localhost:3000 (wraps `dx serve --port 3000`)
./serve.sh --platform desktop     # native desktop window
./serve.sh --platform android     # builds + installs to a running emulator/device
./serve.sh --platform ios         # iOS simulator (needs full Xcode)
```
Tailwind is automatic in Dioxus 0.7 (it watches `apps/finsnap-ui/tailwind.css`); no
separate watcher needed.

### Tests, lint, format (workspace root)
```bash
cargo test                        # all crates
cargo clippy --all-targets        # lints (clippy.toml is configured)
cargo fmt                         # format
```

### Database
```bash
cargo run -p finsnap-api --bin db_migrate      # apply new migrations
docker compose down -v                         # wipe Postgres volume and start fresh
```

---

## 5. Key environment variables

**`apps/finsnap-ui/.env`** (baked in at build time by `build.rs`; rebuild after changes):

| Var | Purpose |
|---|---|
| `FINSNAP_API_BASE` | API origin the client calls. Unset → `http://localhost:3001` (web/desktop/iOS-sim) or `http://10.0.2.2:3001` (Android emulator). Set to a LAN IP or ngrok URL for real devices. |
| `GOOGLE_DESKTOP_CLIENT_ID` | Public OAuth client id for native loopback sign-in. |
| `FACEBOOK_APP_ID` | Public Meta app id. |

Only these public identifiers are allowlisted; `build.rs` **fails the build** if a
secret-looking var (`*SECRET*`, `*TOKEN*`, `*KEY*`, …) is present.

**`apps/finsnap-api/.env`**: `DATABASE_URL`, `HOST`, `PORT`, `JWT_SECRET` (≥32 bytes),
OAuth client id/secret pairs, `SMTP_*` (unset → email codes print to the console),
`CORS_ALLOWED_ORIGINS`. See `.env.example` for the full annotated list.

---

## 6. Build an installable Android APK (test on a real phone)

A phone can't reach `localhost`, and Dioxus doesn't bundle the app icon/name for you,
so the flow has a few extra steps. Two ways to let the phone reach your local API:

### Option A — ngrok tunnel (works from any network; recommended)

The app's HTTP client now has a TLS backend (`reqwest`'s `rustls-tls`, native-only),
so it can call ngrok's HTTPS URL.

```bash
# 1. API running locally, then expose it:
ngrok http 3001                    # note the https URL, e.g. https://xxxx.ngrok-free.dev

# 2. Point the app at that URL and rebuild:
#    apps/finsnap-ui/.env  ->  FINSNAP_API_BASE=https://xxxx.ngrok-free.dev

# 3. (once, or after `cargo clean`) apply the launcher icon + "FinSnap" name:
cd apps/finsnap-ui
dx serve --platform android        # let dx scaffold the Android project once, then Ctrl-C
./scripts/apply-android-icon.sh    # writes icon + app_name into src/{debug,release}/res

# 4. Build the APK:
dx build --platform android
#    -> target/dx/finsnap-ui/debug/android/app/app/build/outputs/apk/debug/app-debug.apk
```
Send the APK to the phone (Drive/email), open it, allow "install unknown apps", install.
**Keep the API and `ngrok http 3001` running** while you use the app — that exact URL is
baked into the APK, so if ngrok restarts with a new URL you must update `.env` and rebuild.

### Option B — same Wi-Fi (LAN)

- `apps/finsnap-ui/.env` → `FINSNAP_API_BASE=http://<your-mac-lan-ip>:3001`
- `apps/finsnap-api/.env` → `HOST=0.0.0.0` (so the phone can reach it), restart the API
- Android blocks cleartext HTTP by default; `apply-android-icon.sh`'s debug source set
  ships a `network_security_config.xml` that permits it for debug builds.
- Build/install with USB debugging: `dx serve --platform android` (phone connected via
  `adb`), or `dx build --platform android` then `adb install -r <apk>`.

### Install directly over USB (either option)
```bash
adb devices                        # confirm the phone shows up (enable USB debugging)
adb uninstall com.awwwkshay.finsnap    # clear any old install (launchers cache icons)
adb install -r target/dx/finsnap-ui/debug/android/app/app/build/outputs/apk/debug/app-debug.apk
```

---

## 7. iOS

```bash
cd apps/finsnap-ui
dx serve --platform ios            # builds + runs on the booted simulator
./scripts/apply-ios-icon.sh        # adds the app icon + "FinSnap" name, reinstalls on the sim
```
Physical iPhone builds need an Apple Developer account, device registration, and code
signing (`dx serve --platform ios --device`) — not covered here.

---

## 8. App icons & display name (why the scripts exist)

Dioxus 0.7's `dx` **hardcodes mobile app icons and the app name** and ignores
`[bundle].icon` / `[application].name` for Android and iOS — it rewrites those bundles on
every build. So we override them out-of-band, and the overrides must be re-applied after a
`cargo clean` / `target/dx` deletion:

| Platform | Icon & name | How |
|---|---|---|
| **Web** | tab/root title | `Dioxus.toml` → `[web.app] title = "FinSnap"` |
| **Desktop** | window name + `.icns`/`.ico` | `Dioxus.toml` → `[application] name` + `[bundle] icon` |
| **Android** | launcher icon + `FinSnap` name | `scripts/apply-android-icon.sh` (writes into the Gradle `debug`/`release` source sets, which AGP merges over dx's defaults) |
| **iOS** | app icon + `FinSnap` name | `scripts/apply-ios-icon.sh` (compiles an asset catalog with `actool`, injects `Assets.car` + name into the `.app`) |

Source icons live in `apps/finsnap-ui/assets/app/` (native) and `assets/web/` (favicons).

---

## 9. Troubleshooting

- **Phone not in `adb devices`** → enable Developer Options + USB debugging, set the USB
  mode to "File Transfer", try another cable, then `adb kill-server && adb start-server`.
- **App can't reach the API on a device** → you're likely still on `localhost`/`10.0.2.2`.
  Set `FINSNAP_API_BASE` (§6) and rebuild. For LAN, also set the API `HOST=0.0.0.0`.
- **Icon/name reverted to default `FinsnapUi`** → dx regenerated the bundle; re-run the
  matching `apply-*-icon.sh` and rebuild.
- **Android APK is ~180 MB** → that's a *debug* build (debug symbols). Normal for testing.
- **iOS simulator shows a blank icon** → delete the app in the simulator and reinstall;
  iOS caches home-screen icons.
