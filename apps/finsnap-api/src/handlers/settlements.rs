use std::sync::Arc;

use axum::{Json, extract::State};

use crate::{
    AppState, auth::middleware::AuthUser, dto::settlement::SettlementView, dto::user::ListResponse,
    error::AppResult, repositories::settlement_repo,
};

pub async fn list_settlements(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
) -> AppResult<Json<ListResponse<SettlementView>>> {
    let settlements = settlement_repo::find_for_user(&state.db, user_id).await?;
    Ok(Json(ListResponse::new(settlements)))
}
