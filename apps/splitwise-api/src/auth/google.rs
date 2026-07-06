// ── Google ID token validation ────────────────────────────────────────────────
//
// Flow: Mobile app gets an id_token from Google → sends it here → we verify it
// by calling Google's tokeninfo endpoint. In production you'd validate locally
// using Google's JWKS public keys (faster, no network hop), but tokeninfo is
// simpler for learning and works fine at low volume.
//
// Tokeninfo endpoint: GET https://oauth2.googleapis.com/tokeninfo?id_token=<token>

use serde::Deserialize;

use crate::error::{AppError, AppResult};

// Normalised user info returned by either Google endpoint
pub struct GoogleUserInfo {
    pub sub: String,
    pub email: Option<String>,
    pub name: Option<String>,
    pub picture: Option<String>,
}

// ── id_token path: tokeninfo endpoint ────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct GoogleTokenInfoRaw {
    sub: String,
    aud: String,
    email: Option<String>,
    name: Option<String>,
    picture: Option<String>,
}

pub async fn verify_id_token(id_token: &str, client_id: &str) -> AppResult<GoogleUserInfo> {
    let url = format!("https://oauth2.googleapis.com/tokeninfo?id_token={id_token}");

    let raw = reqwest::get(&url)
        .await
        .map_err(|e| AppError::Unauthorized(format!("google tokeninfo request failed: {e}")))?
        .json::<GoogleTokenInfoRaw>()
        .await
        .map_err(|e| AppError::Unauthorized(format!("invalid google tokeninfo response: {e}")))?;

    if raw.aud != client_id {
        return Err(AppError::Unauthorized(
            "google token audience mismatch".to_string(),
        ));
    }

    Ok(GoogleUserInfo {
        sub: raw.sub,
        email: raw.email,
        name: raw.name,
        picture: raw.picture,
    })
}

// ── access_token path: userinfo endpoint ──────────────────────────────────────

#[derive(Debug, Deserialize)]
struct GoogleUserInfoRaw {
    id: String, // userinfo uses "id" not "sub"
    email: Option<String>,
    name: Option<String>,
    picture: Option<String>,
}

pub async fn verify_access_token(access_token: &str) -> AppResult<GoogleUserInfo> {
    let raw = reqwest::Client::new()
        .get("https://www.googleapis.com/oauth2/v1/userinfo")
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| AppError::Unauthorized(format!("google userinfo request failed: {e}")))?
        .json::<GoogleUserInfoRaw>()
        .await
        .map_err(|e| AppError::Unauthorized(format!("invalid google userinfo response: {e}")))?;

    Ok(GoogleUserInfo {
        sub: raw.id,
        email: raw.email,
        name: raw.name,
        picture: raw.picture,
    })
}
