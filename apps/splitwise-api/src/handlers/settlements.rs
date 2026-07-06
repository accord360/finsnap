use std::sync::Arc;

use axum::{Json, extract::State, http::StatusCode};

use crate::{
    AppState,
    dto::settlement::CreateSettlementRequest,
    dto::user::ListResponse,
    error::{AppError, AppResult},
    models::settlement::Settlement,
    repositories::settlement_repo,
};

pub async fn create_settlement(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateSettlementRequest>,
) -> AppResult<(StatusCode, Json<Settlement>)> {
    if req.payer_id == req.payee_id {
        return Err(AppError::BadRequest(
            "payer and payee cannot be the same user".to_string(),
        ));
    }

    let settlement =
        settlement_repo::create(&state.db, req.payer_id, req.payee_id, req.amount, req.note)
            .await?;

    Ok((StatusCode::CREATED, Json(settlement)))
}

pub async fn list_settlements(
    State(state): State<Arc<AppState>>,
) -> AppResult<Json<ListResponse<Settlement>>> {
    let settlements = settlement_repo::find_all(&state.db).await?;
    Ok(Json(ListResponse::new(settlements)))
}
