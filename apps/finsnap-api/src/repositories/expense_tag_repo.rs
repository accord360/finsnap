use sqlx::PgPool;
use uuid::Uuid;

use crate::models::expense_tag::ExpenseTag;

pub async fn find_for_user(pool: &PgPool, user_id: Uuid) -> Result<Vec<ExpenseTag>, sqlx::Error> {
    sqlx::query_as::<_, ExpenseTag>(
        "SELECT * FROM expense_tags
         WHERE user_id = $1
         ORDER BY lower(name), created_at",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
}

pub async fn create_or_get(
    pool: &PgPool,
    user_id: Uuid,
    name: &str,
) -> Result<ExpenseTag, sqlx::Error> {
    sqlx::query_as::<_, ExpenseTag>(
        "INSERT INTO expense_tags (user_id, name)
         VALUES ($1, $2)
         ON CONFLICT (user_id, lower(name))
         DO UPDATE SET name = expense_tags.name
         RETURNING *",
    )
    .bind(user_id)
    .bind(name)
    .fetch_one(pool)
    .await
}

pub async fn all_owned_by(
    pool: &PgPool,
    user_id: Uuid,
    tag_ids: &[Uuid],
) -> Result<bool, sqlx::Error> {
    if tag_ids.is_empty() {
        return Ok(true);
    }

    let (count,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM expense_tags
         WHERE user_id = $1 AND id = ANY($2)",
    )
    .bind(user_id)
    .bind(tag_ids)
    .fetch_one(pool)
    .await?;

    Ok(count == tag_ids.len() as i64)
}

pub async fn find_for_expense_and_user(
    pool: &PgPool,
    expense_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<ExpenseTag>, sqlx::Error> {
    sqlx::query_as::<_, ExpenseTag>(
        "SELECT et.*
         FROM expense_tags et
         JOIN expense_tag_assignments eta ON eta.tag_id = et.id
         WHERE eta.expense_id = $1 AND et.user_id = $2
         ORDER BY lower(et.name), et.created_at",
    )
    .bind(expense_id)
    .bind(user_id)
    .fetch_all(pool)
    .await
}

pub async fn replace_for_expense_and_user(
    pool: &PgPool,
    expense_id: Uuid,
    user_id: Uuid,
    tag_ids: &[Uuid],
) -> Result<Vec<ExpenseTag>, sqlx::Error> {
    let mut tx = pool.begin().await?;

    // Remove only assignments owned by this user. Other participants' personal
    // classifications of the same expense remain untouched.
    sqlx::query(
        "DELETE FROM expense_tag_assignments eta
         USING expense_tags et
         WHERE eta.tag_id = et.id
           AND eta.expense_id = $1
           AND et.user_id = $2",
    )
    .bind(expense_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    for tag_id in tag_ids {
        sqlx::query(
            "INSERT INTO expense_tag_assignments (expense_id, tag_id)
             VALUES ($1, $2)",
        )
        .bind(expense_id)
        .bind(tag_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    find_for_expense_and_user(pool, expense_id, user_id).await
}
