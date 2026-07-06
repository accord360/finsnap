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

pub async fn verify_access_token(access_token: &str) -> AppResult<FacebookUserInfo> {
    let url = format!(
        "https://graph.facebook.com/me?fields=id,name,email,picture&access_token={access_token}"
    );

    let info = reqwest::get(&url)
        .await
        .map_err(|e| AppError::Unauthorized(format!("facebook graph request failed: {e}")))?
        .json::<FacebookUserInfo>()
        .await
        .map_err(|e| AppError::Unauthorized(format!("invalid facebook response: {e}")))?;

    Ok(info)
}
