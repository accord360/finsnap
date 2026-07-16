use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{dto::payment::SettlementAllocationInput, models::payment::Payment};

/// Records a net payment and its per-bucket settlement allocations atomically.
/// Allocations can point in either direction, which lets one net transfer clear
/// offsetting balances across multiple groups without overstating money moved.
pub async fn create(
    pool: &PgPool,
    payer_id: Uuid,
    payee_id: Uuid,
    amount: Decimal,
    note: Option<String>,
    allocations: Vec<SettlementAllocationInput>,
) -> Result<Payment, sqlx::Error> {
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
        // Allocation direction may differ from the net payment direction when
        // opposite group balances offset each other.
        sqlx::query(
            "INSERT INTO settlements (payment_id, group_id, payer_id, payee_id, amount)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(payment.id)
        .bind(alloc.group_id)
        .bind(alloc.payer_id)
        .bind(alloc.payee_id)
        .bind(alloc.amount)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(payment)
}
