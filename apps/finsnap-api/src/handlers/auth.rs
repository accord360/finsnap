use std::sync::Arc;

use axum::{Json, extract::State, http::StatusCode};
use uuid::Uuid;

// Request/response DTOs are shared with the UI crate so both sides agree on shape.
pub use finsnap_shared::auth::{
    AuthResponse, ConfirmEmailChangeRequest, ConfirmPasswordResetRequest,
    ConfirmPasswordSetupRequest, EmailLoginRequest, EmailSignupRequest, FacebookAuthRequest,
    GoogleAuthRequest, StartEmailChangeRequest, StartEmailChangeResponse, StartPasswordResetResponse,
    StartPasswordSetupRequest, StartPasswordSetupResponse, UpdateNameRequest,
};

use crate::{
    AppState,
    auth::{facebook, google, jwt::encode_token, middleware::AuthUser},
    error::{AppError, AppResult},
};

/// Internal row for reading the stored password hash during login.
#[derive(Debug, sqlx::FromRow)]
struct AuthRow {
    id: Uuid,
    name: String,
    email: Option<String>,
    avatar_url: Option<String>,
    password_hash: Option<String>,
}

// ── Google login ──────────────────────────────────────────────────────────────

pub async fn google_login(
    State(state): State<Arc<AppState>>,
    Json(req): Json<GoogleAuthRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    // 1. Validate token with Google — prefer id_token (stronger: includes aud check),
    //    fall back to access_token (web PKCE flow may not return an id_token), or
    //    exchange an authorization code from the native loopback flow server-side.
    let info = if let Some(ref id_token) = req.id_token {
        google::verify_id_token(id_token, &state.google_client_id).await?
    } else if let Some(ref access_token) = req.access_token {
        google::verify_access_token(access_token).await?
    } else if let Some(ref code) = req.code {
        let access_token = google::exchange_code(
            code,
            req.code_verifier.as_deref().unwrap_or_default(),
            req.redirect_uri.as_deref().unwrap_or_default(),
            &state.google_desktop_client_id,
            &state.google_desktop_client_secret,
        )
        .await?;
        google::verify_access_token(&access_token).await?
    } else {
        return Err(crate::error::AppError::BadRequest(
            "provide an id_token, access_token, or authorization code".to_string(),
        ));
    };

    // 2. Upsert user — find by google_id, or create
    //    ON CONFLICT (google_id) DO UPDATE keeps name/avatar fresh on every login
    let user = sqlx::query_as::<_, crate::models::user::User>(
        "INSERT INTO users (name, email, google_id, avatar_url)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (google_id) DO UPDATE
           SET name       = EXCLUDED.name,
               avatar_url = EXCLUDED.avatar_url
         RETURNING *",
    )
    .bind(&info.name)
    .bind(&info.email)
    .bind(&info.sub)
    .bind(&info.picture)
    .fetch_one(&state.db)
    .await?;

    // 3. Issue our own JWT
    let token = encode_token(user.id, &state.jwt_secret)?;

    Ok((
        StatusCode::OK,
        Json(AuthResponse {
            token,
            user_id: user.id.to_string(),
            name: Some(user.name),
            email: user.email,
            avatar_url: user.avatar_url,
        }),
    ))
}

// ── Email / password signup ───────────────────────────────────────────────────

pub async fn email_signup(
    State(state): State<Arc<AppState>>,
    Json(req): Json<EmailSignupRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    let name = req.name.trim();
    let email = req.email.trim().to_lowercase();

    if name.is_empty() {
        return Err(AppError::BadRequest("name is required".into()));
    }
    if !email.contains('@') {
        return Err(AppError::BadRequest("a valid email is required".into()));
    }
    if req.password.len() < 6 {
        return Err(AppError::BadRequest(
            "password must be at least 6 characters".into(),
        ));
    }

    // Reject if the email is already registered. If the row was created by a
    // friend invite and has no password, the user can claim it through OTP.
    let existing: Option<(Uuid, Option<String>)> =
        sqlx::query_as("SELECT id, password_hash FROM users WHERE email = $1")
            .bind(&email)
            .fetch_optional(&state.db)
            .await?;
    if existing.is_some() {
        // Uniform message — never reveal whether the account has a password.
        return Err(AppError::BadRequest(
            "a user already exists with this email".into(),
        ));
    }

    let hash = bcrypt::hash(&req.password, bcrypt::DEFAULT_COST)
        .map_err(|e| {
            tracing::error!(error = %e, "bcrypt password hash failed");
            AppError::Internal("password hashing failed".into())
        })?;

    let user = sqlx::query_as::<_, crate::models::user::User>(
        "INSERT INTO users (name, email, password_hash)
         VALUES ($1, $2, $3)
         RETURNING *",
    )
    .bind(name)
    .bind(&email)
    .bind(&hash)
    .fetch_one(&state.db)
    .await?;

    tracing::info!(user_id = %user.id, "email signup");

    let token = encode_token(user.id, &state.jwt_secret)?;

    Ok((
        StatusCode::CREATED,
        Json(AuthResponse {
            token,
            user_id: user.id.to_string(),
            name: Some(user.name),
            email: user.email,
            avatar_url: user.avatar_url,
        }),
    ))
}

pub async fn start_password_setup(
    State(state): State<Arc<AppState>>,
    Json(req): Json<StartPasswordSetupRequest>,
) -> AppResult<Json<StartPasswordSetupResponse>> {
    let email = req.email.trim().to_lowercase();
    if !email.contains('@') {
        return Err(AppError::BadRequest("a valid email is required".into()));
    }

    let row: Option<(Uuid, Option<String>)> =
        sqlx::query_as("SELECT id, password_hash FROM users WHERE email = $1")
            .bind(&email)
            .fetch_optional(&state.db)
            .await?;

    let Some((_, password_hash)) = row else {
        return Err(AppError::NotFound("no user exists with this email".into()));
    };
    if password_hash.is_some() {
        return Err(AppError::BadRequest(
            "this account already has a password; log in instead".into(),
        ));
    }

    let otp = generate_otp();
    let otp_hash = bcrypt::hash(&otp, bcrypt::DEFAULT_COST)
        .map_err(|e| {
            tracing::error!(error = %e, "bcrypt otp hash failed");
            AppError::Internal("otp hashing failed".into())
        })?;
    let expires_at = chrono::Utc::now() + chrono::Duration::minutes(10);

    sqlx::query(
        "INSERT INTO password_setup_otps (email, otp_hash, expires_at)
         VALUES ($1, $2, $3)
         ON CONFLICT (email) DO UPDATE
           SET otp_hash = EXCLUDED.otp_hash,
               expires_at = EXCLUDED.expires_at,
               created_at = NOW()",
    )
    .bind(&email)
    .bind(&otp_hash)
    .bind(expires_at)
    .execute(&state.db)
    .await?;

    crate::email::send_otp(&state.smtp, &email, &otp).await?;

    Ok(Json(StartPasswordSetupResponse {
        message: "verification code sent".to_string(),
    }))
}

pub async fn confirm_password_setup(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ConfirmPasswordSetupRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    let email = req.email.trim().to_lowercase();
    let otp = req.otp.trim();

    if req.password.len() < 6 {
        return Err(AppError::BadRequest(
            "password must be at least 6 characters".into(),
        ));
    }

    let row: Option<(String, chrono::DateTime<chrono::Utc>)> =
        sqlx::query_as("SELECT otp_hash, expires_at FROM password_setup_otps WHERE email = $1")
            .bind(&email)
            .fetch_optional(&state.db)
            .await?;
    let Some((otp_hash, expires_at)) = row else {
        return Err(AppError::Unauthorized(
            "invalid or expired verification code".into(),
        ));
    };
    if expires_at < chrono::Utc::now() {
        sqlx::query("DELETE FROM password_setup_otps WHERE email = $1")
            .bind(&email)
            .execute(&state.db)
            .await?;
        return Err(AppError::Unauthorized("invalid or expired verification code".into()));
    }

    let otp_ok = bcrypt::verify(otp, &otp_hash)
        .map_err(|_| AppError::Unauthorized("invalid or expired verification code".into()))?;
    if !otp_ok {
        return Err(AppError::Unauthorized("invalid or expired verification code".into()));
    }

    let password_hash = bcrypt::hash(&req.password, bcrypt::DEFAULT_COST)
        .map_err(|e| {
            tracing::error!(error = %e, "bcrypt password hash failed");
            AppError::Internal("password hashing failed".into())
        })?;

    let user = sqlx::query_as::<_, crate::models::user::User>(
        "UPDATE users
         SET password_hash = $1
         WHERE email = $2 AND password_hash IS NULL
         RETURNING *",
    )
    .bind(&password_hash)
    .bind(&email)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::BadRequest("password is already set for this account".into()))?;

    sqlx::query("DELETE FROM password_setup_otps WHERE email = $1")
        .bind(&email)
        .execute(&state.db)
        .await?;

    tracing::info!(user_id = %user.id, "password set through otp");

    let token = encode_token(user.id, &state.jwt_secret)?;

    Ok((
        StatusCode::CREATED,
        Json(AuthResponse {
            token,
            user_id: user.id.to_string(),
            name: Some(user.name),
            email: user.email,
            avatar_url: user.avatar_url,
        }),
    ))
}

// ── Password reset (logged-in user) ───────────────────────────────────────────
//
// Reuses the `password_setup_otps` table (keyed by email) for the OTP, but unlike
// password-setup this runs for an authenticated user and overwrites an existing
// password. The email is taken from the caller's own account, so a user can only
// reset their own credentials.

pub async fn start_password_reset(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
) -> AppResult<Json<StartPasswordResetResponse>> {
    let email: Option<String> = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&state.db)
        .await?
        .flatten();
    let Some(email) = email else {
        return Err(AppError::BadRequest(
            "your account has no email to send a reset code to".into(),
        ));
    };
    let email = email.trim().to_lowercase();

    let otp = generate_otp();
    let otp_hash = bcrypt::hash(&otp, bcrypt::DEFAULT_COST)
        .map_err(|e| {
            tracing::error!(error = %e, "bcrypt otp hash failed");
            AppError::Internal("otp hashing failed".into())
        })?;
    let expires_at = chrono::Utc::now() + chrono::Duration::minutes(10);

    sqlx::query(
        "INSERT INTO password_setup_otps (email, otp_hash, expires_at)
         VALUES ($1, $2, $3)
         ON CONFLICT (email) DO UPDATE
           SET otp_hash = EXCLUDED.otp_hash,
               expires_at = EXCLUDED.expires_at,
               created_at = NOW()",
    )
    .bind(&email)
    .bind(&otp_hash)
    .bind(expires_at)
    .execute(&state.db)
    .await?;

    crate::email::send_otp(&state.smtp, &email, &otp).await?;

    Ok(Json(StartPasswordResetResponse {
        message: "verification code sent".to_string(),
    }))
}

pub async fn confirm_password_reset(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Json(req): Json<ConfirmPasswordResetRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    let otp = req.otp.trim();

    if req.password.len() < 6 {
        return Err(AppError::BadRequest(
            "password must be at least 6 characters".into(),
        ));
    }

    let email: Option<String> = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&state.db)
        .await?
        .flatten();
    let Some(email) = email else {
        return Err(AppError::BadRequest(
            "your account has no email to reset a password for".into(),
        ));
    };
    let email = email.trim().to_lowercase();

    let row: Option<(String, chrono::DateTime<chrono::Utc>)> =
        sqlx::query_as("SELECT otp_hash, expires_at FROM password_setup_otps WHERE email = $1")
            .bind(&email)
            .fetch_optional(&state.db)
            .await?;
    let Some((otp_hash, expires_at)) = row else {
        return Err(AppError::Unauthorized(
            "invalid or expired verification code".into(),
        ));
    };
    if expires_at < chrono::Utc::now() {
        sqlx::query("DELETE FROM password_setup_otps WHERE email = $1")
            .bind(&email)
            .execute(&state.db)
            .await?;
        return Err(AppError::Unauthorized("invalid or expired verification code".into()));
    }

    let otp_ok = bcrypt::verify(otp, &otp_hash)
        .map_err(|_| AppError::Unauthorized("invalid or expired verification code".into()))?;
    if !otp_ok {
        return Err(AppError::Unauthorized("invalid or expired verification code".into()));
    }

    let password_hash = bcrypt::hash(&req.password, bcrypt::DEFAULT_COST)
        .map_err(|e| {
            tracing::error!(error = %e, "bcrypt password hash failed");
            AppError::Internal("password hashing failed".into())
        })?;

    // Unlike password-setup, overwrite any existing hash — this is a reset.
    let user = sqlx::query_as::<_, crate::models::user::User>(
        "UPDATE users
         SET password_hash = $1
         WHERE id = $2
         RETURNING *",
    )
    .bind(&password_hash)
    .bind(user_id)
    .fetch_one(&state.db)
    .await?;

    sqlx::query("DELETE FROM password_setup_otps WHERE email = $1")
        .bind(&email)
        .execute(&state.db)
        .await?;

    tracing::info!(user_id = %user.id, "password reset through otp");

    let token = encode_token(user.id, &state.jwt_secret)?;

    Ok((
        StatusCode::OK,
        Json(AuthResponse {
            token,
            user_id: user.id.to_string(),
            name: Some(user.name),
            email: user.email,
            avatar_url: user.avatar_url,
        }),
    ))
}

// ── Profile: update name ──────────────────────────────────────────────────────

pub async fn update_name(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Json(req): Json<UpdateNameRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    let name = req.name.trim();
    if name.is_empty() {
        return Err(AppError::BadRequest("name is required".into()));
    }

    let user = sqlx::query_as::<_, crate::models::user::User>(
        "UPDATE users SET name = $1 WHERE id = $2 RETURNING *",
    )
    .bind(name)
    .bind(user_id)
    .fetch_one(&state.db)
    .await?;

    let token = encode_token(user.id, &state.jwt_secret)?;
    Ok((
        StatusCode::OK,
        Json(AuthResponse {
            token,
            user_id: user.id.to_string(),
            name: Some(user.name),
            email: user.email,
            avatar_url: user.avatar_url,
        }),
    ))
}

// ── Profile: change email (OTP to the new address) ────────────────────────────
//
// The OTP is stored (in `password_setup_otps`) keyed by the *new* email and sent
// there; `confirm_email_change` applies the change only when that code is
// presented, proving the caller controls the new mailbox.

pub async fn start_email_change(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Json(req): Json<StartEmailChangeRequest>,
) -> AppResult<Json<StartEmailChangeResponse>> {
    let new_email = req.new_email.trim().to_lowercase();
    if !new_email.contains('@') {
        return Err(AppError::BadRequest("a valid email is required".into()));
    }

    // The current email — reject a no-op change so the user gets clear feedback.
    let current_email: Option<String> = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&state.db)
        .await?
        .flatten();
    if current_email.as_deref() == Some(new_email.as_str()) {
        return Err(AppError::BadRequest(
            "that's already your email".into(),
        ));
    }

    // Reject if another account already uses the target email.
    let taken: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&new_email)
        .fetch_optional(&state.db)
        .await?;
    if taken.is_some() {
        return Err(AppError::BadRequest(
            "that email is already in use by another account".into(),
        ));
    }

    let otp = generate_otp();
    let otp_hash = bcrypt::hash(&otp, bcrypt::DEFAULT_COST)
        .map_err(|e| {
            tracing::error!(error = %e, "bcrypt otp hash failed");
            AppError::Internal("otp hashing failed".into())
        })?;
    let expires_at = chrono::Utc::now() + chrono::Duration::minutes(10);

    sqlx::query(
        "INSERT INTO password_setup_otps (email, otp_hash, expires_at)
         VALUES ($1, $2, $3)
         ON CONFLICT (email) DO UPDATE
           SET otp_hash = EXCLUDED.otp_hash,
               expires_at = EXCLUDED.expires_at,
               created_at = NOW()",
    )
    .bind(&new_email)
    .bind(&otp_hash)
    .bind(expires_at)
    .execute(&state.db)
    .await?;

    crate::email::send_otp(&state.smtp, &new_email, &otp).await?;

    Ok(Json(StartEmailChangeResponse {
        message: "verification code sent to the new email".to_string(),
    }))
}

pub async fn confirm_email_change(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Json(req): Json<ConfirmEmailChangeRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    let new_email = req.new_email.trim().to_lowercase();
    let otp = req.otp.trim();
    if !new_email.contains('@') {
        return Err(AppError::BadRequest("a valid email is required".into()));
    }

    let row: Option<(String, chrono::DateTime<chrono::Utc>)> =
        sqlx::query_as("SELECT otp_hash, expires_at FROM password_setup_otps WHERE email = $1")
            .bind(&new_email)
            .fetch_optional(&state.db)
            .await?;
    let Some((otp_hash, expires_at)) = row else {
        return Err(AppError::Unauthorized(
            "invalid or expired verification code".into(),
        ));
    };
    if expires_at < chrono::Utc::now() {
        sqlx::query("DELETE FROM password_setup_otps WHERE email = $1")
            .bind(&new_email)
            .execute(&state.db)
            .await?;
        return Err(AppError::Unauthorized("invalid or expired verification code".into()));
    }

    let otp_ok = bcrypt::verify(otp, &otp_hash)
        .map_err(|_| AppError::Unauthorized("invalid or expired verification code".into()))?;
    if !otp_ok {
        return Err(AppError::Unauthorized("invalid or expired verification code".into()));
    }

    // Apply the change. A race can still make the email taken between start and
    // confirm, so translate the unique-violation into a friendly message.
    let user = sqlx::query_as::<_, crate::models::user::User>(
        "UPDATE users SET email = $1 WHERE id = $2 RETURNING *",
    )
    .bind(&new_email)
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db) if db.is_unique_violation() => {
            AppError::BadRequest("that email is already in use by another account".into())
        }
        _ => AppError::from(e),
    })?;

    sqlx::query("DELETE FROM password_setup_otps WHERE email = $1")
        .bind(&new_email)
        .execute(&state.db)
        .await?;

    tracing::info!(user_id = %user.id, "email changed through otp");

    let token = encode_token(user.id, &state.jwt_secret)?;
    Ok((
        StatusCode::OK,
        Json(AuthResponse {
            token,
            user_id: user.id.to_string(),
            name: Some(user.name),
            email: user.email,
            avatar_url: user.avatar_url,
        }),
    ))
}

fn generate_otp() -> String {
    format!("{:06}", Uuid::new_v4().as_u128() % 1_000_000)
}

/// A valid cost-12 bcrypt hash of a random secret, used to equalise login
/// timing when the supplied email doesn't exist (so a no-row response takes the
/// same ~cost-12 time as a real password verify). It is verified at test time to
/// (a) parse as a real bcrypt hash and (b) never return `Ok(true)`. Never use
/// it for an actual account.
const DUMMY_BCRYPT_HASH: &str =
    "$2b$12$oUa7sVUAZ3b.EjTmSAqMNeuL4t01yS3glYtX.2N3UXK4GEKpWPUYy";

// ── Email / password login ────────────────────────────────────────────────────

pub async fn email_login(
    State(state): State<Arc<AppState>>,
    Json(req): Json<EmailLoginRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    let email = req.email.trim().to_lowercase();

    let row: Option<AuthRow> = sqlx::query_as(
        "SELECT id, name, email, avatar_url, password_hash FROM users WHERE email = $1",
    )
    .bind(&email)
    .fetch_optional(&state.db)
    .await?;

    // Use a uniform error so we don't leak whether the email exists.
    let invalid = || AppError::Unauthorized("invalid email or password".into());

    // Equalise timing: always run a bcrypt verify, even when the account is
    // missing or has no password, so a no-row response takes the same ~cost-12
    // time as a real one. This closes the email-enumeration timing oracle that
    // would otherwise let an attacker distinguish existing from non-existent
    // addresses by response latency. `DUMMY_BCRYPT_HASH` never matches a real
    // password, and even if it did, `row` is `None` so login is still refused.
    let (stored_hash, row) = match row {
        Some(r) if r.password_hash.is_some() => (r.password_hash.clone(), Some(r)),
        _ => (Some(DUMMY_BCRYPT_HASH.to_string()), None),
    };

    let ok = match stored_hash.as_deref() {
        Some(hash) => bcrypt::verify(&req.password, hash).unwrap_or(false),
        None => false,
    };

    let Some(row) = row else {
        return Err(invalid());
    };
    if !ok {
        return Err(invalid());
    }

    tracing::info!(user_id = %row.id, "email login");

    let token = encode_token(row.id, &state.jwt_secret)?;

    Ok((
        StatusCode::OK,
        Json(AuthResponse {
            token,
            user_id: row.id.to_string(),
            name: Some(row.name),
            email: row.email,
            avatar_url: row.avatar_url,
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dummy hash must (a) parse as a real bcrypt hash so the KDF actually
    /// runs during login timing equalisation, and (b) never verify `true` for
    /// any password. If this breaks (e.g. the constant got corrupted), the
    /// timing-equalisation would silently no-op — this test catches that.
    #[test]
    fn dummy_bcrypt_hash_is_valid_and_never_matches() {
        let res = bcrypt::verify("any-password", DUMMY_BCRYPT_HASH);
        assert!(res.is_ok(), "dummy hash must be parseable, got: {res:?}");
        assert!(
            !res.unwrap(),
            "dummy hash must never verify true for an arbitrary password"
        );
        assert!(
            !bcrypt::verify("a-different-guess", DUMMY_BCRYPT_HASH).unwrap(),
            "dummy hash must never verify true"
        );
    }
}

// ── Facebook / Meta login ─────────────────────────────────────────────────────

pub async fn facebook_login(
    State(state): State<Arc<AppState>>,
    Json(req): Json<FacebookAuthRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    // 1. Get a Meta access token (exchange the native code, or use the web one),
    //    then validate it with the Graph API.
    let info = if let Some(ref code) = req.code {
        let access_token = facebook::exchange_code(
            code,
            req.redirect_uri.as_deref().unwrap_or_default(),
            &state.facebook_app_id,
            &state.facebook_app_secret,
        )
        .await?;
        facebook::verify_access_token(&access_token).await?
    } else if let Some(ref access_token) = req.access_token {
        facebook::verify_access_token(access_token).await?
    } else {
        return Err(AppError::BadRequest(
            "provide a facebook access token or authorization code".to_string(),
        ));
    };

    let avatar = info.picture.as_ref().and_then(|p| p.data.url.clone());

    // 2. Upsert user by facebook_id
    let user = sqlx::query_as::<_, crate::models::user::User>(
        "INSERT INTO users (name, email, facebook_id, avatar_url)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (facebook_id) DO UPDATE
           SET name       = EXCLUDED.name,
               avatar_url = EXCLUDED.avatar_url
         RETURNING *",
    )
    .bind(&info.name)
    .bind(&info.email)
    .bind(&info.id)
    .bind(&avatar)
    .fetch_one(&state.db)
    .await?;

    // 3. Issue our own JWT
    let token = encode_token(user.id, &state.jwt_secret)?;

    Ok((
        StatusCode::OK,
        Json(AuthResponse {
            token,
            user_id: user.id.to_string(),
            name: Some(user.name),
            email: user.email,
            avatar_url: user.avatar_url,
        }),
    ))
}
