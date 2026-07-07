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
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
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
    .map_err(|e| {
        // Signing failures are server-side faults (bad key, etc.); never expose
        // jsonwebtoken internals to the caller.
        tracing::error!(error = %e, "failed to sign jwt");
        AppError::Internal("token signing failed".into())
    })
}

/// Verify a JWT's signature and expiry, returning the user id from its `sub`
/// claim. This is how the server establishes *who* is calling — never trust a
/// user id supplied in the path or query string.
pub fn decode_token(token: &str, secret: &str) -> AppResult<Uuid> {
    // A generic "invalid token" is returned for every failure (bad signature,
    // expired, malformed) so an attacker can't distinguish failure modes from
    // the response. The precise reason is logged at debug level server-side.
    let data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::new(Algorithm::HS256), // validates the `exp` claim by default
    )
    .map_err(|e| {
        tracing::debug!(error = %e, "jwt validation failed");
        AppError::Unauthorized("invalid token".into())
    })?;

    Uuid::parse_str(&data.claims.sub).map_err(|e| {
        tracing::debug!(error = %e, "jwt subject parse failed");
        AppError::Unauthorized("invalid token".into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "test-secret";

    #[test]
    fn encode_decode_round_trip() {
        let user_id = Uuid::new_v4();
        let token = encode_token(user_id, SECRET).expect("encode failed");
        let decoded = decode_token(&token, SECRET).expect("decode failed");
        assert_eq!(decoded, user_id);
    }

    #[test]
    fn decode_rejects_wrong_secret() {
        let user_id = Uuid::new_v4();
        let token = encode_token(user_id, SECRET).expect("encode failed");
        let result = decode_token(&token, "different-secret");
        assert!(
            result.is_err(),
            "should reject token signed with another secret"
        );
    }

    #[test]
    fn decode_rejects_garbage() {
        let result = decode_token("not.a.jwt", SECRET);
        assert!(result.is_err());
    }

    #[test]
    fn decode_rejects_expired_token() {
        // Build a token whose `exp` is already in the past. jsonwebtoken's
        // default validation has a 60s leeway, so we go well beyond that.
        let now = Utc::now().timestamp();
        let claims = Claims {
            sub: Uuid::new_v4().to_string(),
            iat: (now - 10_000) as usize,
            exp: (now - 5_000) as usize,
        };
        let token = encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(SECRET.as_bytes()),
        )
        .expect("encode failed");

        let result = decode_token(&token, SECRET);
        assert!(result.is_err(), "expired token should be rejected");
    }
}
