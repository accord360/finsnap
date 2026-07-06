// ── JWT (JSON Web Token) ──────────────────────────────────────────────────────
//
// After validating a Google/Meta token, we issue our OWN short-lived JWT.
// All subsequent API calls send this token in the Authorization header.
//
// Structure of a JWT:  header.claims.signature
//   header:  algorithm (HS256) + type
//   claims:  the payload (sub = user UUID, exp = expiry)
//   signature: HMAC-SHA256(header + claims, JWT_SECRET) — tamper-proof
//
// Go equivalent: github.com/golang-jwt/jwt
// Python equivalent: PyJWT

use chrono::Utc;
use jsonwebtoken::{EncodingKey, Header, encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AppError, AppResult};

const TOKEN_TTL_SECONDS: i64 = 60 * 60 * 24 * 7; // 7 days

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String, // subject — the user's UUID as a string
    pub exp: usize,  // expiry — Unix timestamp
    pub iat: usize,  // issued at — Unix timestamp
}

pub fn encode_token(user_id: Uuid, secret: &str) -> AppResult<String> {
    let now = Utc::now().timestamp();
    let claims = Claims {
        sub: user_id.to_string(),
        iat: now as usize,
        exp: (now + TOKEN_TTL_SECONDS) as usize,
    };

    encode(
        &Header::default(), // HS256
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Unauthorized(format!("failed to create token: {e}")))
}
