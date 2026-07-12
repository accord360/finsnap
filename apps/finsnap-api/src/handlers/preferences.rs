use std::sync::Arc;

use axum::{Json, extract::State};

use crate::{
    AppState, auth::middleware::AuthUser, dto::preferences::Preferences, error::AppResult,
    models::preferences::UserPreferences, repositories::preferences_repo,
};

pub async fn get_preferences(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
) -> AppResult<Json<UserPreferences>> {
    let prefs = match preferences_repo::find_by_user_id(&state.db, user_id).await? {
        Some(prefs) => prefs,
        None => preferences_repo::upsert(&state.db, user_id, Preferences::default()).await?,
    };

    Ok(Json(prefs))
}

pub async fn update_preferences(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Json(req): Json<Preferences>,
) -> AppResult<Json<UserPreferences>> {
    let prefs = preferences_repo::upsert(&state.db, user_id, req).await?;
    Ok(Json(prefs))
}
