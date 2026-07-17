// ── Authentication middleware ─────────────────────────────────────────────────
//
// `require_auth` guards the protected routes: it demands a valid
// `Authorization: Bearer <jwt>` header, verifies it, and stashes the decoded
// user id in the request's extensions. Handlers then read that id via the
// `AuthUser` extractor — so identity always comes from a signed token, never
// from a client-supplied path/query value.

use std::sync::Arc;

use axum::{
    body::Body,
    extract::{FromRequestParts, State},
    http::{HeaderMap, Request, header::AUTHORIZATION, request::Parts},
    middleware::Next,
    response::Response,
};
use uuid::Uuid;

use crate::{AppState, auth::jwt, error::AppError};

/// The authenticated caller's user id, injected by [`require_auth`].
#[derive(Debug, Clone, Copy)]
pub struct AuthUser(pub Uuid);

pub async fn require_auth(
    State(state): State<Arc<AppState>>,
    mut request: Request<Body>,
    next: Next,
) -> Result<Response, AppError> {
    let token = bearer_token(request.headers())?;

    let user_id = jwt::decode_token(token, &state.jwt_secret)?;
    request.extensions_mut().insert(AuthUser(user_id));
    Ok(next.run(request).await)
}

#[doc(hidden)]
pub fn bearer_token(headers: &HeaderMap) -> Result<&str, AppError> {
    headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .filter(|token| !token.is_empty())
        .ok_or_else(|| AppError::Unauthorized("missing bearer token".to_string()))
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        // Present whenever the route is behind `require_auth`.
        parts
            .extensions
            .get::<AuthUser>()
            .copied()
            .ok_or_else(|| AppError::Unauthorized("authentication required".to_string()))
    }
}
