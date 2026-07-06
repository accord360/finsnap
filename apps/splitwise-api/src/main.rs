mod auth;
mod dto;
mod error;
mod handlers;
mod models;
mod repositories;
mod router;
mod telemetry;

use std::sync::Arc;

use sqlx::postgres::PgPoolOptions;

pub struct AppState {
    pub db: sqlx::PgPool,
    pub jwt_secret: String,
    pub google_client_id: String,
}

#[tokio::main]
async fn main() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    dotenvy::from_path(format!("{manifest_dir}/.env")).ok();

    let otlp_endpoint =
        std::env::var("OTLP_ENDPOINT").unwrap_or_else(|_| "http://localhost:4317".to_string());
    let tracer_provider = telemetry::init(&otlp_endpoint);

    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = std::env::var("PORT").unwrap_or_else(|_| "3001".to_string());
    let jwt_secret = std::env::var("JWT_SECRET").expect("JWT_SECRET must be set");
    let google_client_id = std::env::var("GOOGLE_CLIENT_ID").expect("GOOGLE_CLIENT_ID must be set");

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
        google_client_id,
    });

    let addr = format!("{host}:{port}");
    let app = router::build(state);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind");

    tracing::info!(%otlp_endpoint, "listening on http://{addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .unwrap();

    telemetry::shutdown(tracer_provider);
}

async fn shutdown_signal() {
    tokio::signal::ctrl_c()
        .await
        .expect("failed to listen for ctrl-c");
    tracing::info!("shutdown signal received, flushing traces…");
}
