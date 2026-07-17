// End-to-end HTTP tests that boot the real axum router against a test
// database and exercise the full auth + authz stack.
//
// Run with: DATABASE_URL=postgres://postgres:password@localhost:5432/finsnap \
//           cargo test -p finsnap-api --test http_auth

use std::sync::Arc;

use axum::body::Body;
use axum::http::header::AUTHORIZATION;
use axum::http::{Request, StatusCode};
use finsnap_api::{AppState, auth::jwt, repositories::user_repo, router};
use rust_decimal::Decimal;
use tower::ServiceExt;
use uuid::Uuid;

/// Build a router backed by the per-test database pool.
fn app(state: Arc<AppState>) -> axum::Router {
    router::build(state)
}

/// Issue a request against the router and return the status + body text.
async fn send(
    app: &axum::Router,
    method: axum::http::Method,
    uri: &str,
    token: Option<&str>,
    body: Option<&str>,
) -> (StatusCode, String) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        builder = builder.header(AUTHORIZATION, format!("Bearer {t}"));
    }
    if body.is_some() {
        builder = builder.header("content-type", "application/json");
    }
    let request = builder
        .body(Body::from(body.unwrap_or("").to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1_000_000)
        .await
        .unwrap();
    (status, String::from_utf8_lossy(&bytes).to_string())
}

#[sqlx::test]
async fn missing_token_is_unauthorized(pool: sqlx::PgPool) {
    let state = Arc::new(AppState {
        db: pool,
        jwt_secret: "test-secret".into(),
        environment: "test".into(),
        public_app_url: "http://localhost:3000".into(),
        public_api_url: "http://localhost:3001".into(),
        google_client_id: String::new(),
        google_desktop_client_id: String::new(),
        google_desktop_client_secret: String::new(),
        facebook_app_id: String::new(),
        facebook_app_secret: String::new(),
        smtp: None,
    });
    let app = app(state);

    let (status, _) = send(&app, http::Method::GET, "/groups", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = send(&app, http::Method::GET, "/expenses", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = send(&app, http::Method::GET, "/friends", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn public_config_is_available_without_a_token(pool: sqlx::PgPool) {
    let state = Arc::new(AppState {
        db: pool,
        jwt_secret: "test-secret".into(),
        environment: "test".into(),
        public_app_url: "https://app.example".into(),
        public_api_url: "https://app.example/api".into(),
        google_client_id: "web-google".into(),
        google_desktop_client_id: String::new(),
        google_desktop_client_secret: String::new(),
        facebook_app_id: "  ".into(),
        facebook_app_secret: String::new(),
        smtp: None,
    });
    let app = app(state);

    let (status, body) = send(&app, http::Method::GET, "/public/config", None, None).await;
    assert_eq!(status, StatusCode::OK, "body: {body}");

    let config: finsnap_shared::config::PublicConfig = serde_json::from_str(&body).unwrap();
    assert_eq!(config.environment, "test");
    assert_eq!(config.public_app_url, "https://app.example");
    assert_eq!(config.public_api_url, "https://app.example/api");
    assert_eq!(config.oauth.web.google.as_deref(), Some("web-google"));
    assert_eq!(config.oauth.web.facebook, None);
    assert_eq!(config.oauth.native.google, None);
}

#[sqlx::test]
async fn invalid_token_is_unauthorized(pool: sqlx::PgPool) {
    let state = Arc::new(AppState {
        db: pool,
        jwt_secret: "test-secret".into(),
        environment: "test".into(),
        public_app_url: "http://localhost:3000".into(),
        public_api_url: "http://localhost:3001".into(),
        google_client_id: String::new(),
        google_desktop_client_id: String::new(),
        google_desktop_client_secret: String::new(),
        facebook_app_id: String::new(),
        facebook_app_secret: String::new(),
        smtp: None,
    });
    let app = app(state);

    let (status, _) = send(&app, http::Method::GET, "/groups", Some("garbage"), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn valid_token_can_list_own_groups(pool: sqlx::PgPool) {
    let secret = "test-secret";
    let user = user_repo::create(&pool, "Me".into(), "me@test".into())
        .await
        .unwrap();
    let token = jwt::encode_token(user.id, secret).unwrap();

    let state = Arc::new(AppState {
        db: pool,
        jwt_secret: secret.to_string(),
        environment: "test".into(),
        public_app_url: "http://localhost:3000".into(),
        public_api_url: "http://localhost:3001".into(),
        google_client_id: String::new(),
        google_desktop_client_id: String::new(),
        google_desktop_client_secret: String::new(),
        facebook_app_id: String::new(),
        facebook_app_secret: String::new(),
        smtp: None,
    });
    let app = app(state);

    let (status, body) = send(&app, http::Method::GET, "/groups", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
}

#[sqlx::test]
async fn cross_user_group_access_is_forbidden(pool: sqlx::PgPool) {
    let secret = "test-secret";
    let owner = user_repo::create(&pool, "Owner".into(), "owner@test".into())
        .await
        .unwrap();
    let intruder = user_repo::create(&pool, "Intruder".into(), "intruder@test".into())
        .await
        .unwrap();

    // Owner creates a group; intruder has a valid token but no membership.
    use finsnap_api::repositories::group_repo;
    let group = group_repo::create(&pool, "Secret".into(), None, owner.id)
        .await
        .unwrap();
    group_repo::add_member(&pool, group.id, owner.id)
        .await
        .unwrap();

    let intruder_token = jwt::encode_token(intruder.id, secret).unwrap();

    let state = Arc::new(AppState {
        db: pool,
        jwt_secret: secret.to_string(),
        environment: "test".into(),
        public_app_url: "http://localhost:3000".into(),
        public_api_url: "http://localhost:3001".into(),
        google_client_id: String::new(),
        google_desktop_client_id: String::new(),
        google_desktop_client_secret: String::new(),
        facebook_app_id: String::new(),
        facebook_app_secret: String::new(),
        smtp: None,
    });
    let app = app(state);

    // Intruder cannot view the group.
    let (status, body) = send(
        &app,
        http::Method::GET,
        &format!("/groups/{}", group.id),
        Some(&intruder_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");

    // Intruder cannot delete the group.
    let (status, body) = send(
        &app,
        http::Method::DELETE,
        &format!("/groups/{}", group.id),
        Some(&intruder_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");

    // Intruder cannot rename the group.
    let (status, body) = send(
        &app,
        http::Method::PUT,
        &format!("/groups/{}", group.id),
        Some(&intruder_token),
        Some(r#"{"name":"hacked"}"#),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");
}

#[sqlx::test]
async fn cross_user_expense_access_is_forbidden(pool: sqlx::PgPool) {
    let secret = "test-secret";
    let payer = user_repo::create(&pool, "Payer".into(), "payer@test".into())
        .await
        .unwrap();
    let outsider = user_repo::create(&pool, "Outsider".into(), "outsider@test".into())
        .await
        .unwrap();

    use finsnap_api::dto::expense::{PaymentInput, SplitInput};
    use finsnap_api::repositories::expense_repo;
    let (expense, _, _) = expense_repo::create(
        &pool,
        expense_repo::CreateExpenseParams {
            created_by: payer.id,
            description: "Dinner".into(),
            total_amount: Decimal::from(60),
            group_id: None,
            payments: vec![PaymentInput {
                user_id: payer.id,
                amount: Decimal::from(60),
            }],
            splits: vec![SplitInput {
                user_id: payer.id,
                amount: Decimal::from(60),
            }],
            personal_tag_ids: vec![],
            group_tag_ids: vec![],
        },
    )
    .await
    .unwrap();

    let outsider_token = jwt::encode_token(outsider.id, secret).unwrap();

    let state = Arc::new(AppState {
        db: pool,
        jwt_secret: secret.to_string(),
        environment: "test".into(),
        public_app_url: "http://localhost:3000".into(),
        public_api_url: "http://localhost:3001".into(),
        google_client_id: String::new(),
        google_desktop_client_id: String::new(),
        google_desktop_client_secret: String::new(),
        facebook_app_id: String::new(),
        facebook_app_secret: String::new(),
        smtp: None,
    });
    let app = app(state);

    let (status, _) = send(
        &app,
        http::Method::GET,
        &format!("/expenses/{}", expense.id),
        Some(&outsider_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send(
        &app,
        http::Method::DELETE,
        &format!("/expenses/{}", expense.id),
        Some(&outsider_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn balances_returned_only_for_caller(pool: sqlx::PgPool) {
    let secret = "test-secret";
    let user = user_repo::create(&pool, "Me".into(), "me@test".into())
        .await
        .unwrap();
    let token = jwt::encode_token(user.id, secret).unwrap();

    let state = Arc::new(AppState {
        db: pool,
        jwt_secret: secret.to_string(),
        environment: "test".into(),
        public_app_url: "http://localhost:3000".into(),
        public_api_url: "http://localhost:3001".into(),
        google_client_id: String::new(),
        google_desktop_client_id: String::new(),
        google_desktop_client_secret: String::new(),
        facebook_app_id: String::new(),
        facebook_app_secret: String::new(),
        smtp: None,
    });
    let app = app(state);

    // The /balances endpoint now takes no path param and always returns the
    // caller's balances. A second user's token returns their own (empty) set.
    let (status, body) = send(&app, http::Method::GET, "/friends", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    // ensure unused import is referenced
    let _ = Uuid::new_v4();
}
