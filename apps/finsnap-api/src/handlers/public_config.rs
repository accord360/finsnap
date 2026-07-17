use std::sync::Arc;

use axum::{Json, extract::State};
use finsnap_shared::config::{PublicConfig, PublicOAuthConfig, PublicOAuthProviders};

use crate::AppState;

pub async fn get_public_config(State(state): State<Arc<AppState>>) -> Json<PublicConfig> {
    Json(build_public_config(
        &state.environment,
        &state.public_app_url,
        &state.public_api_url,
        &state.google_client_id,
        &state.google_desktop_client_id,
        &state.facebook_app_id,
    ))
}

#[doc(hidden)]
pub fn build_public_config(
    environment: &str,
    public_app_url: &str,
    public_api_url: &str,
    google_web_client_id: &str,
    google_native_client_id: &str,
    facebook_app_id: &str,
) -> PublicConfig {
    let facebook = optional_identifier(facebook_app_id);
    PublicConfig {
        environment: environment.to_string(),
        public_app_url: public_app_url.to_string(),
        public_api_url: public_api_url.to_string(),
        oauth: PublicOAuthConfig {
            web: PublicOAuthProviders {
                google: optional_identifier(google_web_client_id),
                facebook: facebook.clone(),
            },
            native: PublicOAuthProviders {
                google: optional_identifier(google_native_client_id),
                facebook,
            },
        },
    }
}

#[doc(hidden)]
pub fn optional_identifier(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}
