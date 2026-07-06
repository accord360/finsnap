use std::{collections::HashSet, sync::Arc};

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::{
    AppState,
    auth::middleware::AuthUser,
    dto::expense::{CreateExpenseRequest, ExpenseResponse, UpdateExpenseRequest},
    dto::user::ListResponse,
    error::{AppError, AppResult},
    models::expense::Expense,
    repositories::{expense_repo, group_repo},
};

pub async fn create_expense(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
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

    // The caller must be a participant — they paid or are owed a split.
    let involved = req.payments.iter().any(|p| p.user_id == user_id)
        || req.splits.iter().any(|s| s.user_id == user_id);
    if !involved {
        return Err(AppError::Forbidden(
            "you can only create an expense that involves you".to_string(),
        ));
    }

    validate_group_membership(&state.db, req.group_id, &req.payments, &req.splits).await?;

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
    AuthUser(user_id): AuthUser,
) -> AppResult<Json<ListResponse<Expense>>> {
    // Identity comes from the JWT — the server scopes results to the caller.
    let expenses = expense_repo::find_for_user(&state.db, user_id).await?;
    Ok(Json(ListResponse::new(expenses)))
}

pub async fn get_expense(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<ExpenseResponse>> {
    crate::authz::require_expense_participant(&state.db, id, user_id).await?;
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
    AuthUser(user_id): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateExpenseRequest>,
) -> AppResult<Json<ExpenseResponse>> {
    crate::authz::require_expense_participant(&state.db, id, user_id).await?;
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

    validate_group_membership(&state.db, req.group_id, &req.payments, &req.splits).await?;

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
    AuthUser(user_id): AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    crate::authz::require_expense_participant(&state.db, id, user_id).await?;
    let deleted = expense_repo::delete(&state.db, id).await?;
    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound(format!("expense {id} not found")))
    }
}

async fn validate_group_membership(
    db: &sqlx::PgPool,
    group_id: Option<Uuid>,
    payments: &[crate::dto::expense::PaymentInput],
    splits: &[crate::dto::expense::SplitInput],
) -> AppResult<()> {
    let Some(group_id) = group_id else {
        return Ok(());
    };

    group_repo::find_by_id(db, group_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("group {group_id} not found")))?;

    let member_ids: HashSet<Uuid> = group_repo::find_member_ids(db, group_id)
        .await?
        .into_iter()
        .collect();

    let invalid_user = payments
        .iter()
        .map(|payment| payment.user_id)
        .chain(splits.iter().map(|split| split.user_id))
        .find(|user_id| !member_ids.contains(user_id));

    if let Some(user_id) = invalid_user {
        return Err(AppError::BadRequest(format!(
            "user {user_id} is not a member of group {group_id}"
        )));
    }

    Ok(())
}
