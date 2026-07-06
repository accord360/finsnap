// ── Axum handler anatomy ──────────────────────────────────────────────────────
//
// A handler is any async fn whose parameters are extractors and whose return
// type implements IntoResponse. No registration macro needed.
//
// State(state): State<Arc<AppState>>
//   └─ Like Go's http.Handler with a receiver holding dependencies.
//      Arc = Atomically Reference Counted — shared ownership across async tasks.
//      You'd never mutate AppState (it holds a pool, not raw connections),
//      so Arc<AppState> is safe across threads.
//
// Json(req): Json<T>
//   └─ Parses the JSON body and deserializes into T. Returns 422 on failure.
//
// Path(id): Path<Uuid>
//   └─ Extracts a path segment and parses it. Returns 400 on parse failure.

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::middleware::AuthUser,
    dto::user::{CreateUserRequest, ListResponse},
    error::{AppError, AppResult},
    repositories::user_repo,
};

pub async fn create_user(
    State(state): State<Arc<AppState>>,
    AuthUser(_user_id): AuthUser,
    Json(req): Json<CreateUserRequest>,
) -> AppResult<(StatusCode, Json<crate::models::user::User>)> {
    // TODO(friendships): today "add a friend" creates a standalone user row.
    // A proper friendships table should record the relationship between the
    // caller (`_user_id`) and the newly created user.
    if let Some(user) = user_repo::find_by_email(&state.db, &req.email).await? {
        return Ok((StatusCode::OK, Json(user)));
    }

    let user = user_repo::create(&state.db, req.name, req.email).await?;
    Ok((StatusCode::CREATED, Json(user)))
}

pub async fn list_users(
    State(state): State<Arc<AppState>>,
    AuthUser(_user_id): AuthUser,
) -> AppResult<Json<ListResponse<crate::models::user::User>>> {
    let users = user_repo::find_all(&state.db).await?;
    Ok(Json(ListResponse::new(users)))
}

pub async fn get_user(
    State(state): State<Arc<AppState>>,
    AuthUser(_user_id): AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<crate::models::user::User>> {
    // ? propagates the sqlx::Error → converted to AppError::Database via #[from]
    // Then ok_or converts Option<User> → Result<User, AppError>
    let user = user_repo::find_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("user {id} not found")))?;

    Ok(Json(user))
}
