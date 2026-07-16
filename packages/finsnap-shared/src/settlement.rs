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

/// Flattened settlement row for listing. Payer and payee belong to this
/// allocation and can differ from the parent payment's net direction when
/// balances in multiple groups offset one another.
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
