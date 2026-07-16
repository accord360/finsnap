use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The actual money transfer from one user to another. A payment is split into
/// one or more settlement allocations (see [`crate::settlement`]).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Payment {
    pub id: Uuid,
    pub payer_id: Uuid,
    pub payee_id: Uuid,
    pub amount: Decimal,
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
}

// ── Request types ─────────────────────────────────────────────────────────────

/// One portion of a payment applied to a specific bucket. `group_id` present
/// means the portion settles that group's balance; `None` settles non-group
/// expenses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettlementAllocationInput {
    pub group_id: Option<Uuid>,
    pub payer_id: Uuid,
    pub payee_id: Uuid,
    pub amount: Decimal,
}

/// Records a net payment together with the group / non-group balances it
/// settles. Allocations may point in opposite directions; their signed net must
/// equal `amount` in the payment's direction.
#[derive(Debug, Serialize, Deserialize)]
pub struct CreatePaymentRequest {
    pub payer_id: Uuid,
    pub payee_id: Uuid,
    /// Actual net money transferred from `payer_id` to `payee_id`.
    pub amount: Decimal,
    pub note: Option<String>,
    pub allocations: Vec<SettlementAllocationInput>,
}
