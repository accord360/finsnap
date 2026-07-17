use std::{collections::HashSet, sync::Arc};

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use finsnap_shared::expense_tag::{
    CreateGroupExpenseTagRequest, GroupExpenseTag, UpdateGroupExpenseTagRequest,
    UpdateGroupExpenseTagsRequest,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::middleware::AuthUser,
    dto::user::ListResponse,
    error::{AppError, AppResult},
    repositories::{expense_repo, group_expense_tag_repo},
};

pub async fn list_group_tags(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(group_id): Path<Uuid>,
) -> AppResult<Json<ListResponse<GroupExpenseTag>>> {
    crate::authz::require_group_member(&state.db, group_id, user_id).await?;
    let tags = group_expense_tag_repo::find_for_group(&state.db, group_id).await?;
    Ok(Json(ListResponse::new(tags)))
}

pub async fn create_group_tag(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(group_id): Path<Uuid>,
    Json(req): Json<CreateGroupExpenseTagRequest>,
) -> AppResult<(StatusCode, Json<GroupExpenseTag>)> {
    crate::authz::require_group_admin(&state.db, group_id, user_id).await?;
    let name = validated_name(&req.name)?;
    let tag = group_expense_tag_repo::create_or_get(&state.db, group_id, user_id, name).await?;
    Ok((StatusCode::CREATED, Json(tag)))
}

pub async fn update_group_tag(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path((group_id, tag_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateGroupExpenseTagRequest>,
) -> AppResult<Json<GroupExpenseTag>> {
    crate::authz::require_group_admin(&state.db, group_id, user_id).await?;
    let name = validated_name(&req.name)?;
    let tag = group_expense_tag_repo::update_name(&state.db, group_id, tag_id, name)
        .await?
        .ok_or_else(|| AppError::NotFound("group expense tag not found".to_string()))?;
    Ok(Json(tag))
}

pub async fn delete_group_tag(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path((group_id, tag_id)): Path<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    crate::authz::require_group_admin(&state.db, group_id, user_id).await?;
    if group_expense_tag_repo::delete(&state.db, group_id, tag_id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound(
            "group expense tag not found".to_string(),
        ))
    }
}

pub async fn get_expense_group_tags(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(expense_id): Path<Uuid>,
) -> AppResult<Json<ListResponse<GroupExpenseTag>>> {
    crate::authz::require_expense_participant(&state.db, expense_id, user_id).await?;
    let expense = expense_repo::find_by_id(&state.db, expense_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("expense {expense_id} not found")))?;
    if expense.group_id.is_none() {
        return Err(AppError::BadRequest(
            "group tags can only be used on group expenses".to_string(),
        ));
    }
    let tags = group_expense_tag_repo::find_for_expense(&state.db, expense_id).await?;
    Ok(Json(ListResponse::new(tags)))
}

pub async fn update_expense_group_tags(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(expense_id): Path<Uuid>,
    Json(req): Json<UpdateGroupExpenseTagsRequest>,
) -> AppResult<Json<ListResponse<GroupExpenseTag>>> {
    let expense = expense_repo::find_by_id(&state.db, expense_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("expense {expense_id} not found")))?;
    let group_id = expense.group_id.ok_or_else(|| {
        AppError::BadRequest("group tags can only be used on group expenses".to_string())
    })?;
    crate::authz::require_group_member(&state.db, group_id, user_id).await?;

    let mut seen = HashSet::with_capacity(req.tag_ids.len());
    let tag_ids: Vec<_> = req
        .tag_ids
        .into_iter()
        .filter(|tag_id| seen.insert(*tag_id))
        .collect();
    if !group_expense_tag_repo::all_belong_to_group(&state.db, group_id, &tag_ids).await? {
        return Err(AppError::BadRequest(
            "one or more group tags do not belong to this group".to_string(),
        ));
    }
    let tags = group_expense_tag_repo::replace_for_expense(&state.db, expense_id, &tag_ids).await?;
    Ok(Json(ListResponse::new(tags)))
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
