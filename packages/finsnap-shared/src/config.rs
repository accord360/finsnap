use serde::{Deserialize, Serialize};

/// Public OAuth identifiers available to one class of client.
///
/// These are identifiers, not credentials. A missing value means the provider
/// is disabled for that platform and should not be rendered by the client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicOAuthProviders {
    pub google: Option<String>,
    pub facebook: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicOAuthConfig {
    pub web: PublicOAuthProviders,
    pub native: PublicOAuthProviders,
}

/// Non-secret application configuration shared with unauthenticated clients.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicConfig {
    pub environment: String,
    pub public_app_url: String,
    pub public_api_url: String,
    pub oauth: PublicOAuthConfig,
}
