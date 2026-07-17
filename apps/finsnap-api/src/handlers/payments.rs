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
    validate_payment_request(user_id, &req)?;

    let payment = payment_repo::create(
        &state.db,
        req.payer_id,
        req.payee_id,
        req.amount,
        req.note,
        req.allocations,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(payment)))
}

#[doc(hidden)]
pub fn validate_payment_request(user_id: uuid::Uuid, req: &CreatePaymentRequest) -> AppResult<()> {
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
    if req.amount <= Decimal::ZERO {
        return Err(AppError::BadRequest(
            "payment amount must be positive".to_string(),
        ));
    }
    let mut allocation_net = Decimal::ZERO;
    for allocation in req.allocations.iter() {
        if allocation.payer_id == allocation.payee_id {
            return Err(AppError::BadRequest(
                "allocation payer and payee cannot be the same user".to_string(),
            ));
        }
        let follows_payment =
            allocation.payer_id == req.payer_id && allocation.payee_id == req.payee_id;
        let opposes_payment =
            allocation.payer_id == req.payee_id && allocation.payee_id == req.payer_id;
        if !follows_payment && !opposes_payment {
            return Err(AppError::BadRequest(
                "every allocation must involve the payment payer and payee".to_string(),
            ));
        }
        allocation_net += if follows_payment {
            allocation.amount
        } else {
            -allocation.amount
        };
    }
    if allocation_net != req.amount {
        return Err(AppError::BadRequest(
            "payment amount must equal the net of its settlement allocations".to_string(),
        ));
    }
    Ok(())
}
