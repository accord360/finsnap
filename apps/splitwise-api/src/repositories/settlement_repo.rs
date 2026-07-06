use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::models::{expense::DebtRow, settlement::Settlement};

pub async fn create(
    pool: &PgPool,
    payer_id: Uuid,
    payee_id: Uuid,
    amount: Decimal,
    note: Option<String>,
) -> Result<Settlement, sqlx::Error> {
    sqlx::query_as::<_, Settlement>(
        "INSERT INTO settlements (payer_id, payee_id, amount, note)
         VALUES ($1, $2, $3, $4)
         RETURNING *",
    )
    .bind(payer_id)
    .bind(payee_id)
    .bind(amount)
    .bind(note)
    .fetch_one(pool)
    .await
}

pub async fn find_all(pool: &PgPool) -> Result<Vec<Settlement>, sqlx::Error> {
    sqlx::query_as::<_, Settlement>("SELECT * FROM settlements ORDER BY created_at DESC")
        .fetch_all(pool)
        .await
}

// Returns aggregate paid amounts between user pairs — used in balance computation.
pub async fn compute_settlement_credits(pool: &PgPool) -> Result<Vec<DebtRow>, sqlx::Error> {
    sqlx::query_as::<_, DebtRow>(
        "SELECT
             payer_id    AS debtor_id,
             payee_id    AS creditor_id,
             SUM(amount) AS amount
         FROM settlements
         GROUP BY payer_id, payee_id",
    )
    .fetch_all(pool)
    .await
}
