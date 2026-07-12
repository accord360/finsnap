use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    extract::State,
    http::{Request, StatusCode},
    middleware::{Next, from_fn_with_state},
    response::Response,
    routing::{get, post},
};
use tower_http::{
    cors::CorsLayer,
    trace::{DefaultMakeSpan, DefaultOnRequest, DefaultOnResponse, TraceLayer},
};
use tracing::Level;

use crate::{
    AppState,
    auth::middleware::require_auth,
    handlers::{auth, balances, expenses, groups, preferences, settlements, users},
};

pub fn build(state: Arc<AppState>) -> Router {
    // ── Public routes (no JWT required) ──────────────────────────────────────
    let public = Router::new()
        .route("/health", get(|| async { "OK" }))
        .route("/auth/google", post(auth::google_login))
        .route("/auth/facebook", post(auth::facebook_login))
        .route("/auth/signup", post(auth::email_signup))
        .route("/auth/login", post(auth::email_login))
        .route(
            "/auth/password-setup/start",
            post(auth::start_password_setup),
        )
        .route(
            "/auth/password-setup/confirm",
            post(auth::confirm_password_setup),
        );

    // ── Protected routes (require a valid Bearer token) ──────────────────────
    // `require_auth` verifies the JWT and injects the caller's id, which handlers
    // read via the `AuthUser` extractor to scope data to that user.
    let protected = Router::new()
        .route(
            "/auth/password-reset/start",
            post(auth::start_password_reset),
        )
        .route(
            "/auth/password-reset/confirm",
            post(auth::confirm_password_reset),
        )
        .route("/profile/name", post(auth::update_name))
        .route("/auth/email-change/start", post(auth::start_email_change))
        .route(
            "/auth/email-change/confirm",
            post(auth::confirm_email_change),
        )
        .route("/users", post(users::create_user).get(users::list_users))
        .route("/users/{id}", get(users::get_user))
        .route(
            "/preferences",
            get(preferences::get_preferences).put(preferences::update_preferences),
        )
        .route(
            "/expenses",
            post(expenses::create_expense).get(expenses::list_expenses),
        )
        .route(
            "/expenses/{id}",
            get(expenses::get_expense)
                .put(expenses::update_expense)
                .delete(expenses::delete_expense),
        )
        .route(
            "/groups",
            post(groups::create_group).get(groups::list_groups),
        )
        .route(
            "/groups/{id}",
            get(groups::get_group)
                .put(groups::update_group)
                .delete(groups::delete_group),
        )
        .route("/groups/{id}/members", post(groups::add_member))
        .route(
            "/groups/{id}/members/{user_id}",
            axum::routing::delete(groups::remove_member),
        )
        .route("/groups/{id}/expenses", get(groups::list_group_expenses))
        .route(
            "/settlements",
            post(settlements::create_settlement).get(settlements::list_settlements),
        )
        .route("/balances", get(balances::get_user_balances))
        .layer(from_fn_with_state(state.clone(), require_auth));

    public
        .merge(protected)
        .layer(from_fn_with_state(state.clone(), ensure_schema))
        .with_state(state)
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_request(DefaultOnRequest::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .layer(cors_layer())
}

/// Build the CORS layer from `CORS_ALLOWED_ORIGINS` (comma-separated, e.g.
/// `"https://app.finsnap.example,https://staging.finsnap.example"`).
///
/// - Unset in **debug** builds: `permissive` (local UI on :3000 ↔ API on :3001).
/// - Unset in **release** builds: no cross-origin access (same-origin only) —
///   the safe default; production must opt in to specific origins.
/// - Set: only the listed origins may read API responses.
///
/// Auth is Bearer-token based (not cookies), so cross-origin sites can't attach
/// a user's token — but an explicit allowlist still stops unauthenticated
/// drive-by abuse (login spam, email enumeration) from arbitrary origins.
fn cors_layer() -> CorsLayer {
    let raw = std::env::var("CORS_ALLOWED_ORIGINS").unwrap_or_default();
    let origins: Vec<axum::http::header::HeaderValue> = raw
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .filter_map(|s| match s.parse() {
            Ok(v) => Some(v),
            Err(_) => {
                tracing::warn!(
                    origin = s,
                    "invalid origin in CORS_ALLOWED_ORIGINS, ignoring"
                );
                None
            }
        })
        .collect();

    if origins.is_empty() {
        if cfg!(debug_assertions) {
            tracing::warn!(
                "CORS_ALLOWED_ORIGINS unset — allowing any origin (debug only). \
                 Set it to your production origins before shipping."
            );
            CorsLayer::permissive()
        } else {
            CorsLayer::new() // no cross-origin access unless configured
        }
    } else {
        CorsLayer::new()
            .allow_origin(origins)
            .allow_credentials(false)
            .allow_methods(tower_http::cors::Any)
            .allow_headers(tower_http::cors::Any)
    }
}

async fn ensure_schema(
    State(state): State<Arc<AppState>>,
    request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    sqlx::migrate!("./migrations")
        .run(&state.db)
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "failed to ensure database schema");
            StatusCode::SERVICE_UNAVAILABLE
        })?;

    Ok(next.run(request).await)
}
