use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::{
    AppState,
    dto::group::{AddMemberRequest, CreateGroupRequest, GroupResponse, UpdateGroupRequest},
    dto::user::ListResponse,
    error::{AppError, AppResult},
    models::expense::Expense,
    repositories::{expense_repo, group_repo},
};

pub async fn create_group(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateGroupRequest>,
) -> AppResult<(StatusCode, Json<GroupResponse>)> {
    tracing::info!(name = %req.name, created_by = %req.created_by, "creating group");
    let group = group_repo::create(&state.db, req.name, req.created_by)
        .await
        .inspect_err(|e| tracing::error!("db error creating group: {e}"))?;
    tracing::info!(group_id = %group.id, "group row inserted, adding creator as member");
    group_repo::add_member(&state.db, group.id, req.created_by)
        .await
        .inspect_err(|e| tracing::error!("db error adding member: {e}"))?;
    let members = group_repo::find_members(&state.db, group.id).await?;
    let member_ids = members.iter().map(|member| member.user_id).collect();
    tracing::info!(group_id = %group.id, "group created successfully");
    Ok((
        StatusCode::CREATED,
        Json(GroupResponse {
            group,
            members,
            member_ids,
        }),
    ))
}

pub async fn list_groups(
    State(state): State<Arc<AppState>>,
) -> AppResult<Json<ListResponse<GroupResponse>>> {
    let groups = group_repo::find_all(&state.db).await?;
    let mut responses = Vec::with_capacity(groups.len());
    for group in groups {
        let members = group_repo::find_members(&state.db, group.id).await?;
        let member_ids = members.iter().map(|member| member.user_id).collect();
        responses.push(GroupResponse {
            group,
            members,
            member_ids,
        });
    }
    Ok(Json(ListResponse::new(responses)))
}

pub async fn get_group(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<GroupResponse>> {
    let group = group_repo::find_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("group {id} not found")))?;
    let members = group_repo::find_members(&state.db, group.id).await?;
    let member_ids = members.iter().map(|member| member.user_id).collect();
    Ok(Json(GroupResponse {
        group,
        members,
        member_ids,
    }))
}

pub async fn add_member(
    State(state): State<Arc<AppState>>,
    Path(group_id): Path<Uuid>,
    Json(req): Json<AddMemberRequest>,
) -> AppResult<Json<GroupResponse>> {
    let group = group_repo::find_by_id(&state.db, group_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("group {group_id} not found")))?;
    group_repo::add_member(&state.db, group_id, req.user_id).await?;
    let members = group_repo::find_members(&state.db, group_id).await?;
    let member_ids = members.iter().map(|member| member.user_id).collect();
    Ok(Json(GroupResponse {
        group,
        members,
        member_ids,
    }))
}

pub async fn remove_member(
    State(state): State<Arc<AppState>>,
    Path((group_id, user_id)): Path<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    group_repo::remove_member(&state.db, group_id, user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn update_group(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateGroupRequest>,
) -> AppResult<Json<GroupResponse>> {
    let group = group_repo::update_name(&state.db, id, req.name)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("group {id} not found")))?;
    let members = group_repo::find_members(&state.db, group.id).await?;
    let member_ids = members.iter().map(|member| member.user_id).collect();
    Ok(Json(GroupResponse {
        group,
        members,
        member_ids,
    }))
}

pub async fn delete_group(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let deleted = group_repo::delete(&state.db, id).await?;
    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound(format!("group {id} not found")))
    }
}

pub async fn list_group_expenses(
    State(state): State<Arc<AppState>>,
    Path(group_id): Path<Uuid>,
) -> AppResult<Json<ListResponse<Expense>>> {
    // Verify the group exists first
    group_repo::find_by_id(&state.db, group_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("group {group_id} not found")))?;

    let expenses = expense_repo::find_by_group(&state.db, group_id).await?;
    Ok(Json(ListResponse::new(expenses)))
}
