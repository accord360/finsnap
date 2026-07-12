use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A single allocation of a [`crate::payment::Payment`] to a bucket. `group_id`
/// present means it settled that group's balance; `None` means non-group
/// expenses.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Settlement {
    pub id: Uuid,
    pub payment_id: Uuid,
    pub group_id: Option<Uuid>,
    pub amount: Decimal,
    pub created_at: DateTime<Utc>,
}

/// Flattened settlement row for listing: joins the allocation with its parent
/// payment so the client gets payer/payee alongside the group attribution
/// without a second lookup.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct SettlementView {
    pub id: Uuid,
    pub payment_id: Uuid,
    pub payer_id: Uuid,
    pub payee_id: Uuid,
    pub group_id: Option<Uuid>,
    pub amount: Decimal,
    pub created_at: DateTime<Utc>,
}
