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
        .map_err(|e| {
            tracing::warn!(error = %e, "google tokeninfo request failed");
            AppError::Unauthorized("google authentication failed".into())
        })?
        .json::<GoogleTokenInfoRaw>()
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "invalid google tokeninfo response");
            AppError::Unauthorized("google authentication failed".into())
        })?;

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

// ── code path: exchange an authorization code for tokens ──────────────────────
//
// Used by the native loopback/PKCE flow: the app captures the `code` on a
// 127.0.0.1 redirect and sends it here, so the client secret never leaves the
// server. We swap the code for an access token, which the caller then runs
// through `verify_access_token` (userinfo) — the token is trustworthy because it
// came straight from Google's token endpoint in exchange for our client creds.

#[derive(Debug, Deserialize)]
struct GoogleTokenResponse {
    access_token: String,
}

pub async fn exchange_code(
    code: &str,
    code_verifier: &str,
    redirect_uri: &str,
    client_id: &str,
    client_secret: &str,
) -> AppResult<String> {
    if client_id.is_empty() || client_secret.is_empty() {
        return Err(AppError::BadRequest(
            "google desktop client is not configured on the server".to_string(),
        ));
    }

    let params = [
        ("client_id", client_id),
        ("client_secret", client_secret),
        ("code", code),
        ("code_verifier", code_verifier),
        ("grant_type", "authorization_code"),
        ("redirect_uri", redirect_uri),
    ];

    let response = reqwest::Client::new()
        .post("https://oauth2.googleapis.com/token")
        .form(&params)
        .send()
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "google token exchange request failed");
            AppError::Unauthorized("google authentication failed".into())
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let detail = response.text().await.unwrap_or_default();
        // Log Google's error body server-side only — never echo it to the client,
        // it can contain details that aid token-tampering attempts.
        tracing::warn!(%status, detail, "google token exchange failed");
        return Err(AppError::Unauthorized("google authentication failed".into()));
    }

    let token = response
        .json::<GoogleTokenResponse>()
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "invalid google token response");
            AppError::Unauthorized("google authentication failed".into())
        })?;

    Ok(token.access_token)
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
        .map_err(|e| {
            tracing::warn!(error = %e, "google userinfo request failed");
            AppError::Unauthorized("google authentication failed".into())
        })?
        .json::<GoogleUserInfoRaw>()
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "invalid google userinfo response");
            AppError::Unauthorized("google authentication failed".into())
        })?;

    Ok(GoogleUserInfo {
        sub: raw.id,
        email: raw.email,
        name: raw.name,
        picture: raw.picture,
    })
}
