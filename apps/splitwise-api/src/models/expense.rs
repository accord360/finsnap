pub use splitwise_shared::expense::{Expense, ExpensePayment, ExpenseSplit};

use rust_decimal::Decimal;
use sqlx::FromRow;
use uuid::Uuid;

/// Used only for balance aggregation queries — not a DB table, not shared.
#[derive(Debug, FromRow)]
pub struct DebtRow {
    pub debtor_id: Uuid,
    pub creditor_id: Uuid,
    pub amount: Decimal,
}
