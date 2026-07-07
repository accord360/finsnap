// ── Meta (Facebook) token validation ─────────────────────────────────────────
//
// Meta doesn't issue OIDC id_tokens by default — instead we get an access_token
// and call the Graph API to get user info. The API call itself validates the token.
//
// Graph API: GET https://graph.facebook.com/me?fields=id,name,email,picture&access_token=<token>

use serde::Deserialize;

use crate::error::{AppError, AppResult};

#[derive(Debug, Deserialize)]
pub struct FacebookPicture {
    pub data: FacebookPictureData,
}

#[derive(Debug, Deserialize)]
pub struct FacebookPictureData {
    pub url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct FacebookUserInfo {
    pub id: String,
    pub name: Option<String>,
    pub email: Option<String>,
    pub picture: Option<FacebookPicture>,
}

// ── code path: exchange an authorization code for an access token ─────────────
//
// Used by the native loopback flow: the app captures the `code` on a fixed
// localhost redirect and sends it here, so the app secret stays on the server.
//   GET https://graph.facebook.com/v19.0/oauth/access_token
//       ?client_id=..&redirect_uri=..&client_secret=..&code=..

#[derive(Debug, Deserialize)]
struct FacebookTokenResponse {
    access_token: String,
}

pub async fn exchange_code(
    code: &str,
    redirect_uri: &str,
    app_id: &str,
    app_secret: &str,
) -> AppResult<String> {
    if app_id.is_empty() || app_secret.is_empty() {
        return Err(AppError::BadRequest(
            "facebook app is not configured on the server".to_string(),
        ));
    }

    let response = reqwest::Client::new()
        .get("https://graph.facebook.com/v19.0/oauth/access_token")
        .query(&[
            ("client_id", app_id),
            ("redirect_uri", redirect_uri),
            ("client_secret", app_secret),
            ("code", code),
        ])
        .send()
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "facebook token exchange request failed");
            AppError::Unauthorized("facebook authentication failed".into())
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let detail = response.text().await.unwrap_or_default();
        // Log Meta's error body server-side only — never echo it to the client.
        tracing::warn!(%status, detail, "facebook token exchange failed");
        return Err(AppError::Unauthorized(
            "facebook authentication failed".into(),
        ));
    }

    let token = response
        .json::<FacebookTokenResponse>()
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "invalid facebook token response");
            AppError::Unauthorized("facebook authentication failed".into())
        })?;

    Ok(token.access_token)
}

pub async fn verify_access_token(access_token: &str) -> AppResult<FacebookUserInfo> {
    let url = format!(
        "https://graph.facebook.com/me?fields=id,name,email,picture&access_token={access_token}"
    );

    let info = reqwest::get(&url)
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "facebook graph request failed");
            AppError::Unauthorized("facebook authentication failed".into())
        })?
        .json::<FacebookUserInfo>()
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "invalid facebook response");
            AppError::Unauthorized("facebook authentication failed".into())
        })?;

    Ok(info)
}
