use sqlx::PgPool;
use uuid::Uuid;

use crate::models::{expense::DebtRow, settlement::SettlementView};

/// Settlement allocations where the given user is a party to the parent payment,
/// flattened with the payment's payer/payee so the client can attribute each
/// portion to its group (or non-group) bucket.
pub async fn find_for_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<SettlementView>, sqlx::Error> {
    sqlx::query_as::<_, SettlementView>(
        "SELECT s.id, s.payment_id, p.payer_id, p.payee_id, s.group_id, s.amount, s.created_at
         FROM settlements s
         JOIN payments p ON p.id = s.payment_id
         WHERE p.payer_id = $1 OR p.payee_id = $1
         ORDER BY s.created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
}

// Returns aggregate paid amounts between user pairs — used in balance
// computation. Sums the `payments` table (a payment's total equals the sum of
// its settlement allocations, so the net balance is unaffected by the split).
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
