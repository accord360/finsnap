use std::sync::Arc;

use finsnap_api::AppState;
use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() {
    // Only load a local `.env` in debug builds (or when explicitly opted in with
    // `LOAD_DOTENV=1`). Release/production builds must receive all config from
    // real environment variables — a stray `.env` shipped next to the binary
    // could otherwise silently supply weak dev defaults (e.g. `JWT_SECRET`).
    if cfg!(debug_assertions) || std::env::var("LOAD_DOTENV").as_deref() == Ok("1") {
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        dotenvy::from_path(format!("{manifest_dir}/.env")).ok();
    }

    let otlp_endpoint = std::env::var("OTLP_ENDPOINT")
        .ok()
        .filter(|v| !v.trim().is_empty());
    let tracer_provider = finsnap_api::telemetry::init(otlp_endpoint.as_deref());

    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = std::env::var("PORT").unwrap_or_else(|_| "3001".to_string());
    let jwt_secret = std::env::var("JWT_SECRET").expect("JWT_SECRET must be set");
    validate_jwt_secret(&jwt_secret);
    let environment = runtime_env("APP_ENVIRONMENT", "local");
    let public_app_url = public_url("PUBLIC_APP_URL", "http://localhost:3000");
    let public_api_url = public_url("PUBLIC_API_URL", "http://localhost:3001");
    let google_client_id = std::env::var("GOOGLE_CLIENT_ID").unwrap_or_default();
    let google_desktop_client_id = std::env::var("GOOGLE_DESKTOP_CLIENT_ID").unwrap_or_default();
    let google_desktop_client_secret =
        std::env::var("GOOGLE_DESKTOP_CLIENT_SECRET").unwrap_or_default();
    let facebook_app_id = std::env::var("FACEBOOK_APP_ID").unwrap_or_default();
    let facebook_app_secret = std::env::var("FACEBOOK_APP_SECRET").unwrap_or_default();
    let smtp = finsnap_api::email::SmtpConfig::from_env();
    if smtp.is_none() {
        tracing::warn!("SMTP not configured; verification codes will be logged, not emailed");
    }

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await
        .expect("failed to connect to database");

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("failed to run migrations");

    tracing::info!("migrations applied");

    let state = Arc::new(AppState {
        db: pool,
        jwt_secret,
        environment,
        public_app_url,
        public_api_url,
        google_client_id,
        google_desktop_client_id,
        google_desktop_client_secret,
        facebook_app_id,
        facebook_app_secret,
        smtp,
    });

    let addr = format!("{host}:{port}");
    let app = finsnap_api::router::build(state);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind");

    tracing::info!(
        otlp_endpoint = otlp_endpoint.as_deref().unwrap_or("disabled"),
        "listening on http://{addr}"
    );

    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        tracing::error!(error = %e, "axum::serve failed");
    }

    finsnap_api::telemetry::shutdown(tracer_provider);
}

fn runtime_env(name: &str, debug_default: &str) -> String {
    if let Ok(value) = std::env::var(name)
        && !value.trim().is_empty()
    {
        return value.trim().to_string();
    }
    if cfg!(debug_assertions) {
        tracing::warn!(
            variable = name,
            default = debug_default,
            "using local debug default"
        );
        return debug_default.to_string();
    }
    panic!("{name} must be set and non-empty");
}

fn public_url(name: &str, debug_default: &str) -> String {
    let raw = runtime_env(name, debug_default);
    let parsed =
        reqwest::Url::parse(&raw).unwrap_or_else(|_| panic!("{name} must be an absolute URL"));
    assert!(
        matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some(),
        "{name} must be an absolute HTTP(S) URL"
    );
    raw.trim_end_matches('/').to_string()
}

/// Refuse to start with a JWT secret that is too short or matches a known-weak
/// default. A forgeable signing key lets any caller mint tokens for any user.
///
/// In debug builds we only warn (so local dev with a short `.env` secret still
/// works); release builds hard-fail so production cannot accidentally ship with
/// `dev-secret-change-in-production`.
fn validate_jwt_secret(secret: &str) {
    const KNOWN_WEAK: &[&str] = &[
        "dev-secret-change-in-production",
        "change-me-use-openssl-rand-hex-32",
        "test-secret",
        "secret",
        "changeme",
    ];

    let too_short = secret.len() < 32;
    let weak_default = KNOWN_WEAK.iter().any(|w| secret.eq_ignore_ascii_case(w));

    if too_short || weak_default {
        let msg = format!(
            "JWT_SECRET is {} — it must be at least 32 bytes of high-entropy random data \
             (e.g. `openssl rand -hex 32`). A weak secret lets attackers forge session tokens.",
            if too_short {
                "too short"
            } else {
                "a known weak default"
            }
        );
        if cfg!(debug_assertions) {
            tracing::warn!("{msg}");
        } else {
            panic!("{msg}");
        }
    }
}

async fn shutdown_signal() {
    tokio::signal::ctrl_c()
        .await
        .expect("failed to listen for ctrl-c");
    tracing::info!("shutdown signal received, flushing traces…");
}
