use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::middleware::AuthUser,
    dto::group::{
        AddMemberRequest, CreateGroupRequest, GroupInviteResponse, GroupMember, GroupMemberRole,
        GroupResponse, UpdateGroupMemberRoleRequest, UpdateGroupRequest,
    },
    dto::user::ListResponse,
    error::{AppError, AppResult},
    models::expense::Expense,
    repositories::{expense_repo, group_repo},
};

pub async fn create_group(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Json(req): Json<CreateGroupRequest>,
) -> AppResult<(StatusCode, Json<GroupResponse>)> {
    tracing::info!(name = %req.name, created_by = %user_id, "creating group");
    let name = validated_name(req.name)?;
    let image_url = normalized_image_url(req.image_url)?;
    let group = group_repo::create(&state.db, name, image_url, user_id)
        .await
        .inspect_err(|e| tracing::error!("db error creating group: {e}"))?;
    tracing::info!(group_id = %group.id, "group row inserted, adding creator as member");
    group_repo::add_owner(&state.db, group.id, user_id)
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
    AuthUser(user_id): AuthUser,
) -> AppResult<Json<ListResponse<GroupResponse>>> {
    // Identity comes from the JWT — the server scopes results to the caller.
    let groups = group_repo::find_for_user(&state.db, user_id).await?;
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
    AuthUser(user_id): AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<GroupResponse>> {
    crate::authz::require_group_member(&state.db, id, user_id).await?;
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
    AuthUser(user_id): AuthUser,
    Path(group_id): Path<Uuid>,
    Json(req): Json<AddMemberRequest>,
) -> AppResult<Json<GroupResponse>> {
    // Any member can add other users to the group.
    crate::authz::require_group_member(&state.db, group_id, user_id).await?;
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
    AuthUser(user_id): AuthUser,
    Path((group_id, member_id)): Path<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    // Any member can remove other members, but the creator cannot be removed.
    crate::authz::require_group_member(&state.db, group_id, user_id).await?;
    let is_creator = group_repo::is_creator(&state.db, group_id, member_id).await?;
    if is_creator {
        return Err(AppError::BadRequest(
            "the group creator cannot be removed".to_string(),
        ));
    }
    group_repo::remove_member(&state.db, group_id, member_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn update_member_role(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path((group_id, member_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateGroupMemberRoleRequest>,
) -> AppResult<Json<GroupMember>> {
    crate::authz::require_group_creator(&state.db, group_id, user_id).await?;
    if member_id == user_id || req.role == GroupMemberRole::Owner {
        return Err(AppError::BadRequest(
            "ownership is changed only through ownership transfer".to_string(),
        ));
    }
    let member = group_repo::update_member_role(&state.db, group_id, member_id, req.role)
        .await?
        .ok_or_else(|| AppError::NotFound("group member not found".to_string()))?;
    Ok(Json(member))
}

pub async fn update_group(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateGroupRequest>,
) -> AppResult<Json<GroupResponse>> {
    // Only the creator can rename the group.
    crate::authz::require_group_creator(&state.db, id, user_id).await?;
    let name = validated_name(req.name)?;
    let image_url = normalized_image_url(req.image_url)?;
    let group = group_repo::update_details(&state.db, id, name, image_url)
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

pub async fn leave_group(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(group_id): Path<Uuid>,
) -> AppResult<StatusCode> {
    crate::authz::require_group_member(&state.db, group_id, user_id).await?;

    if group_repo::is_creator(&state.db, group_id, user_id).await? {
        let successor = group_repo::find_member_ids(&state.db, group_id)
            .await?
            .into_iter()
            .find(|member_id| *member_id != user_id);
        if let Some(successor_id) = successor {
            group_repo::transfer_ownership(&state.db, group_id, successor_id).await?;
            group_repo::remove_member(&state.db, group_id, user_id).await?;
        } else {
            group_repo::delete(&state.db, group_id).await?;
        }
    } else {
        group_repo::remove_member(&state.db, group_id, user_id).await?;
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn create_invite(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(group_id): Path<Uuid>,
) -> AppResult<(StatusCode, Json<GroupInviteResponse>)> {
    crate::authz::require_group_member(&state.db, group_id, user_id).await?;
    let group = group_repo::find_by_id(&state.db, group_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("group {group_id} not found")))?;
    let token = group_repo::create_invite(&state.db, group_id, user_id).await?;
    Ok((
        StatusCode::CREATED,
        Json(GroupInviteResponse {
            token,
            group_id,
            group_name: group.name,
        }),
    ))
}

pub async fn get_invite(
    State(state): State<Arc<AppState>>,
    AuthUser(_user_id): AuthUser,
    Path(token): Path<Uuid>,
) -> AppResult<Json<GroupInviteResponse>> {
    let group = group_repo::find_invite_group(&state.db, token)
        .await?
        .ok_or_else(|| AppError::NotFound("group invitation not found".to_string()))?;
    Ok(Json(GroupInviteResponse {
        token,
        group_id: group.id,
        group_name: group.name,
    }))
}

pub async fn join_with_invite(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(token): Path<Uuid>,
) -> AppResult<Json<GroupResponse>> {
    let group = group_repo::find_invite_group(&state.db, token)
        .await?
        .ok_or_else(|| AppError::NotFound("group invitation not found".to_string()))?;
    group_repo::add_member(&state.db, group.id, user_id).await?;
    let members = group_repo::find_members(&state.db, group.id).await?;
    let member_ids = members.iter().map(|member| member.user_id).collect();
    Ok(Json(GroupResponse {
        group,
        members,
        member_ids,
    }))
}

#[doc(hidden)]
pub fn validated_name(name: String) -> AppResult<String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::BadRequest("group name is required".to_string()));
    }
    if name.chars().count() > 100 {
        return Err(AppError::BadRequest(
            "group name must be at most 100 characters".to_string(),
        ));
    }
    Ok(name)
}

#[doc(hidden)]
pub fn normalized_image_url(image_url: Option<String>) -> AppResult<Option<String>> {
    let Some(image_url) = image_url else {
        return Ok(None);
    };
    let image_url = image_url.trim().to_string();
    if image_url.is_empty() {
        return Ok(None);
    }
    if image_url.len() > 2_048
        || !(image_url.starts_with("https://") || image_url.starts_with("http://localhost"))
    {
        return Err(AppError::BadRequest(
            "image URL must be HTTPS (localhost HTTP is allowed for development)".to_string(),
        ));
    }
    Ok(Some(image_url))
}

pub async fn delete_group(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    // Only the creator can delete the group.
    crate::authz::require_group_creator(&state.db, id, user_id).await?;
    let deleted = group_repo::delete(&state.db, id).await?;
    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound(format!("group {id} not found")))
    }
}

pub async fn list_group_expenses(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
    Path(group_id): Path<Uuid>,
) -> AppResult<Json<ListResponse<Expense>>> {
    // Only members can see a group's expenses.
    crate::authz::require_group_member(&state.db, group_id, user_id).await?;
    let expenses = expense_repo::find_by_group(&state.db, group_id).await?;
    Ok(Json(ListResponse::new(expenses)))
}
