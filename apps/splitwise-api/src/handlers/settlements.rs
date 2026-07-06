use std::sync::Arc;

use axum::{Json, extract::State, http::StatusCode};

use crate::{
    AppState,
    auth::middleware::AuthUser,
    dto::settlement::CreateSettlementRequest,
    dto::user::ListResponse,
    error::{AppError, AppResult},
    models::settlement::Settlement,
    repositories::settlement_repo,
};

pub async fn create_settlement(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Json(req): Json<CreateSettlementRequest>,
) -> AppResult<(StatusCode, Json<Settlement>)> {
    if req.payer_id == req.payee_id {
        return Err(AppError::BadRequest(
            "payer and payee cannot be the same user".to_string(),
        ));
    }
    // The caller must be a party to the settlement — they can't record a
    // settlement between two other people.
    if req.payer_id != user_id && req.payee_id != user_id {
        return Err(AppError::Forbidden(
            "you can only create a settlement that involves you".to_string(),
        ));
    }

    let settlement =
        settlement_repo::create(&state.db, req.payer_id, req.payee_id, req.amount, req.note)
            .await?;

    Ok((StatusCode::CREATED, Json(settlement)))
}

pub async fn list_settlements(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
) -> AppResult<Json<ListResponse<Settlement>>> {
    let settlements = settlement_repo::find_for_user(&state.db, user_id).await?;
    Ok(Json(ListResponse::new(settlements)))
}
