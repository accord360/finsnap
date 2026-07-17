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
    handlers::{
        auth, expense_tags, expenses, friends, group_expense_tags, groups, payments, preferences,
        public_config, settlements, users,
    },
};

pub fn build(state: Arc<AppState>) -> Router {
    // ── Public routes (no JWT required) ──────────────────────────────────────
    let public_auth = Router::new()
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

    let public = Router::new()
        .route("/health", get(|| async { "OK" }))
        .route("/public/config", get(public_config::get_public_config))
        .nest("/public", public_auth.clone())
        // Compatibility aliases for already-installed clients. New clients use
        // the canonical /public/auth/* namespace.
        .merge(public_auth);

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
            "/expense-tags",
            post(expense_tags::create_tag).get(expense_tags::list_tags),
        )
        .route(
            "/expenses/{id}/tags",
            get(expense_tags::get_expense_tags).put(expense_tags::update_expense_tags),
        )
        .route(
            "/expenses/{id}/group-tags",
            get(group_expense_tags::get_expense_group_tags)
                .put(group_expense_tags::update_expense_group_tags),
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
            "/groups/{id}/members/{user_id}/role",
            axum::routing::put(groups::update_member_role),
        )
        .route(
            "/groups/{id}/expense-tags",
            get(group_expense_tags::list_group_tags).post(group_expense_tags::create_group_tag),
        )
        .route(
            "/groups/{id}/expense-tags/{tag_id}",
            axum::routing::put(group_expense_tags::update_group_tag)
                .delete(group_expense_tags::delete_group_tag),
        )
        .route("/groups/{id}/leave", post(groups::leave_group))
        .route("/groups/{id}/invites", post(groups::create_invite))
        .route(
            "/groups/{id}/members/{user_id}",
            axum::routing::delete(groups::remove_member),
        )
        .route("/group-invites/{token}", get(groups::get_invite))
        .route(
            "/group-invites/{token}/join",
            post(groups::join_with_invite),
        )
        .route("/groups/{id}/expenses", get(groups::list_group_expenses))
        .route("/payments", post(payments::create_payment))
        .route("/settlements", get(settlements::list_settlements))
        .route("/friends", get(friends::list_friends))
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
    let origins = parse_cors_origins(&raw);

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

#[doc(hidden)]
pub fn parse_cors_origins(raw: &str) -> Vec<axum::http::header::HeaderValue> {
    raw.split(',')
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
        .collect()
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
