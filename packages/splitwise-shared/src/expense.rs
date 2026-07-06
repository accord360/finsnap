use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Expense {
    pub id: Uuid,
    pub description: String,
    pub total_amount: Decimal,
    pub group_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct ExpensePayment {
    pub id: Uuid,
    pub expense_id: Uuid,
    pub user_id: Uuid,
    pub amount: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct ExpenseSplit {
    pub id: Uuid,
    pub expense_id: Uuid,
    pub user_id: Uuid,
    pub amount: Decimal,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExpenseResponse {
    #[serde(flatten)]
    pub expense: Expense,
    pub payments: Vec<ExpensePayment>,
    pub splits: Vec<ExpenseSplit>,
}

// ── Request types ─────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize)]
pub struct SplitInput {
    pub user_id: Uuid,
    pub amount: Decimal,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PaymentInput {
    pub user_id: Uuid,
    pub amount: Decimal,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateExpenseRequest {
    pub description: String,
    pub total_amount: Decimal,
    pub group_id: Option<Uuid>,
    pub payments: Vec<PaymentInput>,
    pub splits: Vec<SplitInput>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateExpenseRequest {
    pub description: String,
    pub total_amount: Decimal,
    pub group_id: Option<Uuid>,
    pub payments: Vec<PaymentInput>,
    pub splits: Vec<SplitInput>,
}
