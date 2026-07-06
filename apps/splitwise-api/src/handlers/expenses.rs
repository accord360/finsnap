use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::{
    AppState,
    dto::expense::{CreateExpenseRequest, ExpenseResponse, UpdateExpenseRequest},
    dto::user::ListResponse,
    error::{AppError, AppResult},
    models::expense::Expense,
    repositories::expense_repo,
};

pub async fn create_expense(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateExpenseRequest>,
) -> AppResult<(StatusCode, Json<ExpenseResponse>)> {
    // Validate that splits sum to total — business logic lives in the handler,
    // not the repo (repos are pure DB; handlers enforce domain rules).
    let payments_sum: Decimal = req.payments.iter().map(|p| p.amount).sum();
    let splits_sum: Decimal = req.splits.iter().map(|s| s.amount).sum();
    if payments_sum != req.total_amount {
        return Err(AppError::BadRequest(format!(
            "payments sum ({payments_sum}) must equal total_amount ({})",
            req.total_amount
        )));
    }
    if splits_sum != req.total_amount {
        return Err(AppError::BadRequest(format!(
            "splits sum ({splits_sum}) must equal total_amount ({})",
            req.total_amount
        )));
    }

    if req.payments.is_empty() || req.splits.is_empty() {
        return Err(AppError::BadRequest(
            "at least one payment and one split are required".to_string(),
        ));
    }

    let (expense, payments, splits) = expense_repo::create(
        &state.db,
        req.description,
        req.total_amount,
        req.group_id,
        req.payments,
        req.splits,
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(ExpenseResponse {
            expense,
            payments,
            splits,
        }),
    ))
}

pub async fn list_expenses(
    State(state): State<Arc<AppState>>,
) -> AppResult<Json<ListResponse<Expense>>> {
    let expenses = expense_repo::find_all(&state.db).await?;
    Ok(Json(ListResponse::new(expenses)))
}

pub async fn get_expense(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<ExpenseResponse>> {
    let expense = expense_repo::find_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("expense {id} not found")))?;

    let splits = expense_repo::find_splits(&state.db, id).await?;
    let payments = expense_repo::find_payments(&state.db, id).await?;

    Ok(Json(ExpenseResponse {
        expense,
        payments,
        splits,
    }))
}

pub async fn update_expense(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateExpenseRequest>,
) -> AppResult<Json<ExpenseResponse>> {
    let payments_sum: Decimal = req.payments.iter().map(|p| p.amount).sum();
    let splits_sum: Decimal = req.splits.iter().map(|s| s.amount).sum();
    if payments_sum != req.total_amount {
        return Err(AppError::BadRequest(format!(
            "payments sum ({payments_sum}) must equal total_amount ({})",
            req.total_amount
        )));
    }
    if splits_sum != req.total_amount {
        return Err(AppError::BadRequest(format!(
            "splits sum ({splits_sum}) must equal total_amount ({})",
            req.total_amount
        )));
    }

    if req.payments.is_empty() || req.splits.is_empty() {
        return Err(AppError::BadRequest(
            "at least one payment and one split are required".to_string(),
        ));
    }

    let (expense, payments, splits) = expense_repo::update(
        &state.db,
        id,
        req.description,
        req.total_amount,
        req.group_id,
        req.payments,
        req.splits,
    )
    .await?
    .ok_or_else(|| AppError::NotFound(format!("expense {id} not found")))?;

    Ok(Json(ExpenseResponse {
        expense,
        payments,
        splits,
    }))
}

pub async fn delete_expense(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let deleted = expense_repo::delete(&state.db, id).await?;
    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound(format!("expense {id} not found")))
    }
}
