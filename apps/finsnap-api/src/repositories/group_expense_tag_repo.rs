use sqlx::PgPool;
use uuid::Uuid;

use crate::models::group_expense_tag::GroupExpenseTag;

pub async fn find_for_group(
    pool: &PgPool,
    group_id: Uuid,
) -> Result<Vec<GroupExpenseTag>, sqlx::Error> {
    sqlx::query_as(
        "SELECT * FROM group_expense_tags
         WHERE group_id = $1
         ORDER BY lower(name), created_at",
    )
    .bind(group_id)
    .fetch_all(pool)
    .await
}

pub async fn create_or_get(
    pool: &PgPool,
    group_id: Uuid,
    created_by: Uuid,
    name: &str,
) -> Result<GroupExpenseTag, sqlx::Error> {
    sqlx::query_as(
        "INSERT INTO group_expense_tags (group_id, name, created_by)
         VALUES ($1, $2, $3)
         ON CONFLICT (group_id, lower(name))
         DO UPDATE SET name = group_expense_tags.name
         RETURNING *",
    )
    .bind(group_id)
    .bind(name)
    .bind(created_by)
    .fetch_one(pool)
    .await
}

pub async fn update_name(
    pool: &PgPool,
    group_id: Uuid,
    tag_id: Uuid,
    name: &str,
) -> Result<Option<GroupExpenseTag>, sqlx::Error> {
    sqlx::query_as(
        "UPDATE group_expense_tags
         SET name = $1
         WHERE id = $2 AND group_id = $3
         RETURNING *",
    )
    .bind(name)
    .bind(tag_id)
    .bind(group_id)
    .fetch_optional(pool)
    .await
}

pub async fn delete(pool: &PgPool, group_id: Uuid, tag_id: Uuid) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM group_expense_tags WHERE id = $1 AND group_id = $2")
        .bind(tag_id)
        .bind(group_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn all_belong_to_group(
    pool: &PgPool,
    group_id: Uuid,
    tag_ids: &[Uuid],
) -> Result<bool, sqlx::Error> {
    if tag_ids.is_empty() {
        return Ok(true);
    }
    let (count,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM group_expense_tags
         WHERE group_id = $1 AND id = ANY($2)",
    )
    .bind(group_id)
    .bind(tag_ids)
    .fetch_one(pool)
    .await?;
    Ok(count == tag_ids.len() as i64)
}

pub async fn find_for_expense(
    pool: &PgPool,
    expense_id: Uuid,
) -> Result<Vec<GroupExpenseTag>, sqlx::Error> {
    sqlx::query_as(
        "SELECT gt.*
         FROM group_expense_tags gt
         JOIN group_expense_tag_assignments gta ON gta.tag_id = gt.id
         WHERE gta.expense_id = $1
         ORDER BY lower(gt.name), gt.created_at",
    )
    .bind(expense_id)
    .fetch_all(pool)
    .await
}

pub async fn replace_for_expense(
    pool: &PgPool,
    expense_id: Uuid,
    tag_ids: &[Uuid],
) -> Result<Vec<GroupExpenseTag>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM group_expense_tag_assignments WHERE expense_id = $1")
        .bind(expense_id)
        .execute(&mut *tx)
        .await?;
    for tag_id in tag_ids {
        sqlx::query(
            "INSERT INTO group_expense_tag_assignments (expense_id, tag_id)
             VALUES ($1, $2)",
        )
        .bind(expense_id)
        .bind(tag_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    find_for_expense(pool, expense_id).await
}
