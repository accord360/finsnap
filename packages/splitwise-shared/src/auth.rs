use serde::{Deserialize, Serialize};

// ── Requests ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoogleAuthRequest {
    // Web JS SDK path: the browser returns a token directly.
    pub id_token: Option<String>,
    pub access_token: Option<String>,
    // Native loopback/PKCE path: the app returns an authorization code and the
    // server exchanges it for tokens (so the client secret stays on the server).
    pub code: Option<String>,
    pub code_verifier: Option<String>,
    pub redirect_uri: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FacebookAuthRequest {
    // Web JS SDK path: the browser returns a user access token directly.
    pub access_token: Option<String>,
    // Native loopback path: the app returns an authorization code and the server
    // exchanges it (with the app secret) for an access token.
    pub code: Option<String>,
    pub redirect_uri: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailSignupRequest {
    pub name: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailLoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartPasswordSetupRequest {
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartPasswordSetupResponse {
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmPasswordSetupRequest {
    pub email: String,
    pub otp: String,
    pub password: String,
}

// ── Response ──────────────────────────────────────────────────────────────────

/// Returned by every auth endpoint. `token` is our own JWT, stored on the client
/// and sent as the Authorization header on subsequent requests.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResponse {
    pub token: String,
    pub user_id: String,
    pub name: Option<String>,
    pub email: Option<String>,
    pub avatar_url: Option<String>,
}
