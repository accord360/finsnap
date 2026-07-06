use std::sync::Arc;

use axum::{Json, extract::State, http::StatusCode};
use uuid::Uuid;

// Request/response DTOs are shared with the UI crate so both sides agree on shape.
pub use splitwise_shared::auth::{
    AuthResponse, ConfirmPasswordSetupRequest, EmailLoginRequest, EmailSignupRequest,
    FacebookAuthRequest, GoogleAuthRequest, StartPasswordSetupRequest, StartPasswordSetupResponse,
};

use crate::{
    AppState,
    auth::{facebook, google, jwt::encode_token},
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
    if let Some((_, password_hash)) = existing {
        let msg = if password_hash.is_some() {
            "a user already exists with this email".to_string()
        } else {
            "a user already exists with this email and has no password; verify email to set a password"
                .to_string()
        };
        return Err(AppError::BadRequest(msg));
    }

    let hash = bcrypt::hash(&req.password, bcrypt::DEFAULT_COST)
        .map_err(|e| AppError::BadRequest(format!("failed to hash password: {e}")))?;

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
        .map_err(|e| AppError::BadRequest(format!("failed to hash otp: {e}")))?;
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

    send_password_setup_otp(&email, &otp);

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
            "verification code is missing or expired".into(),
        ));
    };
    if expires_at < chrono::Utc::now() {
        sqlx::query("DELETE FROM password_setup_otps WHERE email = $1")
            .bind(&email)
            .execute(&state.db)
            .await?;
        return Err(AppError::Unauthorized("verification code expired".into()));
    }

    let otp_ok = bcrypt::verify(otp, &otp_hash)
        .map_err(|_| AppError::Unauthorized("invalid verification code".into()))?;
    if !otp_ok {
        return Err(AppError::Unauthorized("invalid verification code".into()));
    }

    let password_hash = bcrypt::hash(&req.password, bcrypt::DEFAULT_COST)
        .map_err(|e| AppError::BadRequest(format!("failed to hash password: {e}")))?;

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

fn generate_otp() -> String {
    format!("{:06}", Uuid::new_v4().as_u128() % 1_000_000)
}

fn send_password_setup_otp(email: &str, otp: &str) {
    tracing::warn!(
        email,
        otp,
        "password setup OTP generated; configure an email provider before production"
    );
}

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

    let row = row.ok_or_else(invalid)?;
    let hash = row.password_hash.as_deref().ok_or_else(invalid)?;

    let ok = bcrypt::verify(&req.password, hash).map_err(|_| invalid())?;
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
