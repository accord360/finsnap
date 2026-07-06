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
    handlers::{auth, balances, expenses, groups, settlements, users},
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
        .layer(CorsLayer::permissive())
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
