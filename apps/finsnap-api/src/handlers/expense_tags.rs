use std::{collections::HashSet, sync::Arc};

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::middleware::AuthUser,
    dto::{
        expense_tag::{CreateExpenseTagRequest, ExpenseTag, UpdateExpenseTagsRequest},
        user::ListResponse,
    },
    error::{AppError, AppResult},
    repositories::{expense_repo, expense_tag_repo},
};

pub async fn list_tags(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
) -> AppResult<Json<ListResponse<ExpenseTag>>> {
    let tags = expense_tag_repo::find_for_user(&state.db, user_id).await?;
    Ok(Json(ListResponse::new(tags)))
}

pub async fn get_expense_tags(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(expense_id): Path<Uuid>,
) -> AppResult<Json<ListResponse<ExpenseTag>>> {
    crate::authz::require_expense_participant(&state.db, expense_id, user_id).await?;
    let expense = expense_repo::find_by_id(&state.db, expense_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("expense {expense_id} not found")))?;
    if expense.group_id.is_some() {
        return Err(AppError::BadRequest(
            "personal tags can only be used on non-group expenses".to_string(),
        ));
    }
    let tags = expense_tag_repo::find_for_expense_and_user(&state.db, expense_id, user_id).await?;
    Ok(Json(ListResponse::new(tags)))
}

pub async fn update_expense_tags(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(expense_id): Path<Uuid>,
    Json(req): Json<UpdateExpenseTagsRequest>,
) -> AppResult<Json<ListResponse<ExpenseTag>>> {
    crate::authz::require_expense_tag_editor(&state.db, expense_id, user_id).await?;

    let mut seen = HashSet::with_capacity(req.tag_ids.len());
    let tag_ids: Vec<Uuid> = req
        .tag_ids
        .into_iter()
        .filter(|tag_id| seen.insert(*tag_id))
        .collect();
    if !expense_tag_repo::all_owned_by(&state.db, user_id, &tag_ids).await? {
        return Err(AppError::BadRequest(
            "one or more expense tags do not belong to you".to_string(),
        ));
    }

    let tags =
        expense_tag_repo::replace_for_expense_and_user(&state.db, expense_id, user_id, &tag_ids)
            .await?;
    Ok(Json(ListResponse::new(tags)))
}

pub async fn create_tag(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Json(req): Json<CreateExpenseTagRequest>,
) -> AppResult<(StatusCode, Json<ExpenseTag>)> {
    let name = validated_name(&req.name)?;

    let tag = expense_tag_repo::create_or_get(&state.db, user_id, name).await?;
    Ok((StatusCode::CREATED, Json(tag)))
}

#[doc(hidden)]
pub fn validated_name(name: &str) -> AppResult<&str> {
    let name = name.trim();
    if !(1..=32).contains(&name.chars().count()) {
        return Err(AppError::BadRequest(
            "tag name must be between 1 and 32 characters".to_string(),
        ));
    }
    Ok(name)
}
