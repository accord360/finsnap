// ── Authorization helpers ─────────────────────────────────────────────────────
//
// These are domain-level access checks that build on top of the repository
// layer. They return `AppResult<()>` and surface a `Forbidden` error when the
// caller lacks access, so handlers stay readable:
//
//   authz::require_group_member(&state.db, group_id, user_id).await?;
//
// Authentication (who are you?) is handled by `require_auth` + `AuthUser`.
// Authorization (what can you do?) lives here.

use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    repositories::{expense_repo, group_repo},
};

/// Require the user to be a member of the group. Returns `NotFound` when the
/// group doesn't exist (so we don't leak existence) and `Forbidden` when the
/// user is not a member.
pub async fn require_group_member(db: &PgPool, group_id: Uuid, user_id: Uuid) -> AppResult<()> {
    let group = group_repo::find_by_id(db, group_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("group {group_id} not found")))?;
    let member = group_repo::is_member(db, group.id, user_id).await?;
    if !member {
        return Err(AppError::Forbidden(
            "you are not a member of this group".to_string(),
        ));
    }
    Ok(())
}

/// Require the user to be the creator of the group.
pub async fn require_group_creator(db: &PgPool, group_id: Uuid, user_id: Uuid) -> AppResult<()> {
    let group = group_repo::find_by_id(db, group_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("group {group_id} not found")))?;
    let creator = group_repo::is_creator(db, group.id, user_id).await?;
    if !creator {
        return Err(AppError::Forbidden(
            "only the group creator can do that".to_string(),
        ));
    }
    Ok(())
}

/// Require an owner or admin role. Group admins manage shared group tag
/// definitions; ordinary members can use those tags but cannot change them.
pub async fn require_group_admin(db: &PgPool, group_id: Uuid, user_id: Uuid) -> AppResult<()> {
    group_repo::find_by_id(db, group_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("group {group_id} not found")))?;
    if group_repo::is_admin(db, group_id, user_id).await? {
        Ok(())
    } else {
        Err(AppError::Forbidden(
            "only group owners and admins can manage group tags".to_string(),
        ))
    }
}

/// Require the user to be a participant in the expense (payer, split holder, or
/// member of the expense's group).
pub async fn require_expense_participant(
    db: &PgPool,
    expense_id: Uuid,
    user_id: Uuid,
) -> AppResult<()> {
    let expense = expense_repo::find_by_id(db, expense_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("expense {expense_id} not found")))?;
    let participant = expense_repo::is_participant(db, expense.id, user_id).await?;
    if !participant {
        return Err(AppError::Forbidden(
            "you are not a participant in this expense".to_string(),
        ));
    }
    Ok(())
}

/// Require the user to be the expense creator or directly represented in its
/// payment/split rows. Group membership alone permits viewing a group expense,
/// but does not permit managing personal tags on it.
pub async fn require_expense_tag_editor(
    db: &PgPool,
    expense_id: Uuid,
    user_id: Uuid,
) -> AppResult<()> {
    let expense = expense_repo::find_by_id(db, expense_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("expense {expense_id} not found")))?;
    if expense.group_id.is_some() {
        return Err(AppError::BadRequest(
            "personal tags can only be used on non-group expenses".to_string(),
        ));
    }
    if expense_repo::can_manage_tags(db, expense_id, user_id).await? {
        Ok(())
    } else {
        Err(AppError::Forbidden(
            "only the expense creator or a participant can manage tags".to_string(),
        ))
    }
}
