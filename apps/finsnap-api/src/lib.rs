// Library target so integration tests under `tests/` can access internal
// modules. The binary (`main.rs`) is a thin wrapper that calls into here.
pub mod auth;
pub mod authz;
pub mod dto;
pub mod email;
pub mod error;
pub mod handlers;
pub mod models;
pub mod repositories;
pub mod router;
pub mod telemetry;

pub struct AppState {
    pub db: sqlx::PgPool,
    pub jwt_secret: String,
    pub environment: String,
    pub public_app_url: String,
    pub public_api_url: String,
    pub google_client_id: String,
    pub google_desktop_client_id: String,
    pub google_desktop_client_secret: String,
    pub facebook_app_id: String,
    pub facebook_app_secret: String,
    /// SMTP sender for verification emails. `None` in dev (codes are logged).
    pub smtp: Option<email::SmtpConfig>,
}
