use sqlx::PgPool;
use uuid::Uuid;

use crate::models::group::{Group, GroupMember};
use finsnap_shared::group::GroupMemberRole;

pub async fn create(
    pool: &PgPool,
    name: String,
    image_url: Option<String>,
    created_by: Uuid,
) -> Result<Group, sqlx::Error> {
    sqlx::query_as::<_, Group>(
        "INSERT INTO groups (name, image_url, created_by) VALUES ($1, $2, $3) RETURNING *",
    )
    .bind(name)
    .bind(image_url)
    .bind(created_by)
    .fetch_one(pool)
    .await
}

/// Groups the given user is a member of.
pub async fn find_for_user(pool: &PgPool, user_id: Uuid) -> Result<Vec<Group>, sqlx::Error> {
    sqlx::query_as::<_, Group>(
        "SELECT g.* FROM groups g
         JOIN group_members gm ON gm.group_id = g.id
         WHERE gm.user_id = $1
         ORDER BY g.created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
}

pub async fn find_by_id(pool: &PgPool, id: Uuid) -> Result<Option<Group>, sqlx::Error> {
    sqlx::query_as::<_, Group>("SELECT * FROM groups WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn find_member_ids(pool: &PgPool, group_id: Uuid) -> Result<Vec<Uuid>, sqlx::Error> {
    let rows = sqlx::query_scalar::<_, Uuid>(
        "SELECT user_id FROM group_members
         WHERE group_id = $1
         ORDER BY CASE role WHEN 'owner' THEN 0 WHEN 'admin' THEN 1 ELSE 2 END, joined_at",
    )
    .bind(group_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn find_members(pool: &PgPool, group_id: Uuid) -> Result<Vec<GroupMember>, sqlx::Error> {
    sqlx::query_as::<_, GroupMember>(
        "SELECT group_id, user_id, role, joined_at
         FROM group_members WHERE group_id = $1 ORDER BY joined_at",
    )
    .bind(group_id)
    .fetch_all(pool)
    .await
}

pub async fn add_member(pool: &PgPool, group_id: Uuid, user_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO group_members (group_id, user_id)
         VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
    )
    .bind(group_id)
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn add_owner(pool: &PgPool, group_id: Uuid, user_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO group_members (group_id, user_id, role)
         VALUES ($1, $2, 'owner')
         ON CONFLICT (group_id, user_id) DO UPDATE SET role = 'owner'",
    )
    .bind(group_id)
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn remove_member(
    pool: &PgPool,
    group_id: Uuid,
    user_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM group_members WHERE group_id = $1 AND user_id = $2")
        .bind(group_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete(pool: &PgPool, id: Uuid) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM groups WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn update_details(
    pool: &PgPool,
    id: Uuid,
    name: String,
    image_url: Option<String>,
) -> Result<Option<Group>, sqlx::Error> {
    sqlx::query_as::<_, Group>(
        "UPDATE groups SET name = $1, image_url = $2 WHERE id = $3 RETURNING *",
    )
    .bind(name)
    .bind(image_url)
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn transfer_ownership(
    pool: &PgPool,
    group_id: Uuid,
    new_creator_id: Uuid,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE group_members SET role = 'member' WHERE group_id = $1 AND role = 'owner'")
        .bind(group_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE group_members SET role = 'owner' WHERE group_id = $1 AND user_id = $2")
        .bind(group_id)
        .bind(new_creator_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE groups SET created_by = $1 WHERE id = $2")
        .bind(new_creator_id)
        .bind(group_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn member_role(
    pool: &PgPool,
    group_id: Uuid,
    user_id: Uuid,
) -> Result<Option<GroupMemberRole>, sqlx::Error> {
    sqlx::query_scalar("SELECT role FROM group_members WHERE group_id = $1 AND user_id = $2")
        .bind(group_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

pub async fn update_member_role(
    pool: &PgPool,
    group_id: Uuid,
    user_id: Uuid,
    role: GroupMemberRole,
) -> Result<Option<GroupMember>, sqlx::Error> {
    sqlx::query_as(
        "UPDATE group_members SET role = $1
         WHERE group_id = $2 AND user_id = $3
         RETURNING group_id, user_id, role, joined_at",
    )
    .bind(role)
    .bind(group_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
}

pub async fn is_admin(pool: &PgPool, group_id: Uuid, user_id: Uuid) -> Result<bool, sqlx::Error> {
    Ok(member_role(pool, group_id, user_id)
        .await?
        .is_some_and(GroupMemberRole::can_manage_tags))
}

pub async fn create_invite(
    pool: &PgPool,
    group_id: Uuid,
    created_by: Uuid,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO group_invites (group_id, created_by) VALUES ($1, $2) RETURNING token",
    )
    .bind(group_id)
    .bind(created_by)
    .fetch_one(pool)
    .await
}

pub async fn find_invite_group(pool: &PgPool, token: Uuid) -> Result<Option<Group>, sqlx::Error> {
    sqlx::query_as::<_, Group>(
        "SELECT g.* FROM groups g JOIN group_invites i ON i.group_id = g.id WHERE i.token = $1",
    )
    .bind(token)
    .fetch_optional(pool)
    .await
}

/// True if `user_id` is a member of the group.
pub async fn is_member(pool: &PgPool, group_id: Uuid, user_id: Uuid) -> Result<bool, sqlx::Error> {
    let row: Option<(Uuid,)> =
        sqlx::query_as("SELECT group_id FROM group_members WHERE group_id = $1 AND user_id = $2")
            .bind(group_id)
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    Ok(row.is_some())
}

/// True if `user_id` created the group.
pub async fn is_creator(pool: &PgPool, group_id: Uuid, user_id: Uuid) -> Result<bool, sqlx::Error> {
    let row: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM groups WHERE id = $1 AND created_by = $2")
            .bind(group_id)
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    Ok(row.is_some())
}
