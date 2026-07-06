use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct User {
    pub id: Uuid,
    pub name: String,
    pub email: Option<String>,
    pub google_id: Option<String>,
    pub facebook_id: Option<String>,
    pub avatar_url: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Per-counterpart balance from the user's perspective.
/// Positive amount = counterpart owes you. Negative = you owe them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Balance {
    pub counterpart_id: Uuid,
    pub counterpart_name: String,
    pub amount: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserBalances {
    pub user_id: Uuid,
    pub balances: Vec<Balance>,
}

// ── Request types ─────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateUserRequest {
    pub name: String,
    pub email: String,
}
