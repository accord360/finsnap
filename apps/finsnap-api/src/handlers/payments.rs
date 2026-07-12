use std::sync::Arc;

use axum::{Json, extract::State, http::StatusCode};
use rust_decimal::Decimal;

use crate::{
    AppState,
    auth::middleware::AuthUser,
    dto::payment::CreatePaymentRequest,
    error::{AppError, AppResult},
    models::payment::Payment,
    repositories::payment_repo,
};

pub async fn create_payment(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Json(req): Json<CreatePaymentRequest>,
) -> AppResult<(StatusCode, Json<Payment>)> {
    if req.payer_id == req.payee_id {
        return Err(AppError::BadRequest(
            "payer and payee cannot be the same user".to_string(),
        ));
    }
    // The caller must be a party to the payment — they can't record a payment
    // between two other people.
    if req.payer_id != user_id && req.payee_id != user_id {
        return Err(AppError::Forbidden(
            "you can only create a payment that involves you".to_string(),
        ));
    }
    if req.allocations.is_empty() {
        return Err(AppError::BadRequest(
            "a payment needs at least one allocation".to_string(),
        ));
    }
    if req.allocations.iter().any(|a| a.amount <= Decimal::ZERO) {
        return Err(AppError::BadRequest(
            "allocation amounts must be positive".to_string(),
        ));
    }

    let payment = payment_repo::create(
        &state.db,
        req.payer_id,
        req.payee_id,
        req.note,
        req.allocations,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(payment)))
}
