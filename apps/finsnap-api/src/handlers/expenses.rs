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
    repositories::{expense_repo, expense_tag_repo, group_expense_tag_repo, group_repo},
};

pub async fn create_expense(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Json(req): Json<CreateExpenseRequest>,
) -> AppResult<(StatusCode, Json<ExpenseResponse>)> {
    // Validate that splits sum to total — business logic lives in the handler,
    // not the repo (repos are pure DB; handlers enforce domain rules).
    validate_expense_amounts(req.total_amount, &req.payments, &req.splits)?;
    validate_creator_involvement(user_id, &req.payments, &req.splits)?;

    validate_group_membership(&state.db, req.group_id, &req.payments, &req.splits).await?;
    // Keep personal and group tag IDs separate at the API boundary. This is
    // intentionally not the former single `tag_ids` field.
    let personal_tag_ids = unique_tag_ids(req.personal_tag_ids);
    let group_tag_ids = unique_tag_ids(req.group_tag_ids);
    validate_tag_scope(
        &state.db,
        user_id,
        req.group_id,
        &personal_tag_ids,
        &group_tag_ids,
    )
    .await?;

    let (expense, payments, splits) = expense_repo::create(
        &state.db,
        expense_repo::CreateExpenseParams {
            created_by: user_id,
            description: req.description,
            total_amount: req.total_amount,
            group_id: req.group_id,
            payments: req.payments,
            splits: req.splits,
            personal_tag_ids,
            group_tag_ids,
        },
    )
    .await?;
    let (personal_tags, group_tags) = response_tags(&state.db, &expense, user_id).await?;

    Ok((
        StatusCode::CREATED,
        Json(ExpenseResponse {
            expense,
            payments,
            splits,
            personal_tags,
            group_tags,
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
    let (personal_tags, group_tags) = response_tags(&state.db, &expense, user_id).await?;

    Ok(Json(ExpenseResponse {
        expense,
        payments,
        splits,
        personal_tags,
        group_tags,
    }))
}

pub async fn update_expense(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateExpenseRequest>,
) -> AppResult<Json<ExpenseResponse>> {
    crate::authz::require_expense_participant(&state.db, id, user_id).await?;
    validate_expense_amounts(req.total_amount, &req.payments, &req.splits)?;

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
    let (personal_tags, group_tags) = response_tags(&state.db, &expense, user_id).await?;

    Ok(Json(ExpenseResponse {
        expense,
        payments,
        splits,
        personal_tags,
        group_tags,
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

#[doc(hidden)]
pub fn unique_tag_ids(tag_ids: Vec<Uuid>) -> Vec<Uuid> {
    let mut seen = HashSet::with_capacity(tag_ids.len());
    tag_ids
        .into_iter()
        .filter(|tag_id| seen.insert(*tag_id))
        .collect()
}

#[doc(hidden)]
pub fn validate_expense_amounts(
    total_amount: Decimal,
    payments: &[crate::dto::expense::PaymentInput],
    splits: &[crate::dto::expense::SplitInput],
) -> AppResult<()> {
    let payments_sum: Decimal = payments.iter().map(|payment| payment.amount).sum();
    let splits_sum: Decimal = splits.iter().map(|split| split.amount).sum();
    if payments_sum != total_amount {
        return Err(AppError::BadRequest(format!(
            "payments sum ({payments_sum}) must equal total_amount ({total_amount})"
        )));
    }
    if splits_sum != total_amount {
        return Err(AppError::BadRequest(format!(
            "splits sum ({splits_sum}) must equal total_amount ({total_amount})"
        )));
    }
    if payments.is_empty() || splits.is_empty() {
        return Err(AppError::BadRequest(
            "at least one payment and one split are required".to_string(),
        ));
    }
    Ok(())
}

#[doc(hidden)]
pub fn validate_creator_involvement(
    user_id: Uuid,
    payments: &[crate::dto::expense::PaymentInput],
    splits: &[crate::dto::expense::SplitInput],
) -> AppResult<()> {
    if payments.iter().any(|payment| payment.user_id == user_id)
        || splits.iter().any(|split| split.user_id == user_id)
    {
        Ok(())
    } else {
        Err(AppError::Forbidden(
            "you can only create an expense that involves you".to_string(),
        ))
    }
}

async fn validate_tag_ownership(
    db: &sqlx::PgPool,
    user_id: Uuid,
    tag_ids: &[Uuid],
) -> AppResult<()> {
    if expense_tag_repo::all_owned_by(db, user_id, tag_ids).await? {
        Ok(())
    } else {
        Err(AppError::BadRequest(
            "one or more expense tags do not belong to you".to_string(),
        ))
    }
}

async fn validate_tag_scope(
    db: &sqlx::PgPool,
    user_id: Uuid,
    group_id: Option<Uuid>,
    personal_tag_ids: &[Uuid],
    group_tag_ids: &[Uuid],
) -> AppResult<()> {
    validate_tag_kind_scope(group_id, personal_tag_ids, group_tag_ids)?;

    if let Some(group_id) = group_id {
        if group_expense_tag_repo::all_belong_to_group(db, group_id, group_tag_ids).await? {
            Ok(())
        } else {
            Err(AppError::BadRequest(
                "one or more group tags do not belong to this group".to_string(),
            ))
        }
    } else {
        validate_tag_ownership(db, user_id, personal_tag_ids).await
    }
}

#[doc(hidden)]
pub fn validate_tag_kind_scope(
    group_id: Option<Uuid>,
    personal_tag_ids: &[Uuid],
    group_tag_ids: &[Uuid],
) -> AppResult<()> {
    if group_id.is_some() && !personal_tag_ids.is_empty() {
        return Err(AppError::BadRequest(
            "personal tags cannot be used on group expenses".to_string(),
        ));
    }
    if group_id.is_none() && !group_tag_ids.is_empty() {
        return Err(AppError::BadRequest(
            "group tags cannot be used on non-group expenses".to_string(),
        ));
    }
    Ok(())
}

async fn response_tags(
    db: &sqlx::PgPool,
    expense: &Expense,
    user_id: Uuid,
) -> AppResult<(
    Vec<finsnap_shared::expense_tag::ExpenseTag>,
    Vec<finsnap_shared::expense_tag::GroupExpenseTag>,
)> {
    if expense.group_id.is_some() {
        Ok((
            Vec::new(),
            group_expense_tag_repo::find_for_expense(db, expense.id).await?,
        ))
    } else {
        Ok((
            expense_tag_repo::find_for_expense_and_user(db, expense.id, user_id).await?,
            Vec::new(),
        ))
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
