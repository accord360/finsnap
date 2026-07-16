use sqlx::PgPool;
use uuid::Uuid;

use crate::models::{expense::DebtRow, settlement::SettlementView};

/// Settlement allocations where the given user is a party to the parent
/// payment. Each row keeps its own direction and group attribution.
pub async fn find_for_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<SettlementView>, sqlx::Error> {
    sqlx::query_as::<_, SettlementView>(
        "SELECT s.id, s.payment_id, s.payer_id, s.payee_id, s.group_id, s.amount, s.created_at
         FROM settlements s
         JOIN payments p ON p.id = s.payment_id
         WHERE p.payer_id = $1 OR p.payee_id = $1
         ORDER BY s.created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
}

// Returns actual net money moved between user pairs, used in overall balance
// computation. Per-group attribution and direction live in `settlements`.
pub async fn compute_settlement_credits(pool: &PgPool) -> Result<Vec<DebtRow>, sqlx::Error> {
    sqlx::query_as::<_, DebtRow>(
        "SELECT
             payer_id    AS debtor_id,
             payee_id    AS creditor_id,
             SUM(amount) AS amount
         FROM payments
         GROUP BY payer_id, payee_id",
    )
    .fetch_all(pool)
    .await
}
