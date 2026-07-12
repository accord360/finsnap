use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{dto::payment::SettlementAllocationInput, models::payment::Payment};

/// Records a payment and its per-bucket settlement allocations atomically. The
/// payment's total is the sum of the allocation amounts; each allocation becomes
/// a `settlements` row linked back to the payment (with an optional `group_id`).
pub async fn create(
    pool: &PgPool,
    payer_id: Uuid,
    payee_id: Uuid,
    note: Option<String>,
    allocations: Vec<SettlementAllocationInput>,
) -> Result<Payment, sqlx::Error> {
    let amount: Decimal = allocations.iter().map(|a| a.amount).sum();

    let mut tx = pool.begin().await?;

    let payment = sqlx::query_as::<_, Payment>(
        "INSERT INTO payments (payer_id, payee_id, amount, note)
         VALUES ($1, $2, $3, $4)
         RETURNING *",
    )
    .bind(payer_id)
    .bind(payee_id)
    .bind(amount)
    .bind(note)
    .fetch_one(&mut *tx)
    .await?;

    for alloc in allocations {
        // payer_id/payee_id are denormalized onto the allocation (they mirror the
        // payment) so balance queries and legacy columns stay consistent.
        sqlx::query(
            "INSERT INTO settlements (payment_id, group_id, payer_id, payee_id, amount)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(payment.id)
        .bind(alloc.group_id)
        .bind(payer_id)
        .bind(payee_id)
        .bind(alloc.amount)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(payment)
}
