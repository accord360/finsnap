use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    dto::expense::{PaymentInput, SplitInput},
    models::expense::{DebtRow, Expense, ExpensePayment, ExpenseSplit},
};

pub async fn create(
    pool: &PgPool,
    description: String,
    total_amount: Decimal,
    group_id: Option<Uuid>,
    payments: Vec<PaymentInput>,
    splits: Vec<SplitInput>,
) -> Result<(Expense, Vec<ExpensePayment>, Vec<ExpenseSplit>), sqlx::Error> {
    // begin() starts a transaction — like Go's db.BeginTx(ctx, nil)
    // The transaction auto-rolls back when `tx` is dropped if we don't commit.
    // This is Rust's ownership system doing cleanup for free (RAII pattern).
    let mut tx = pool.begin().await?;

    let expense = sqlx::query_as::<_, Expense>(
        "INSERT INTO expenses (description, total_amount, group_id)
         VALUES ($1, $2, $3)
         RETURNING *",
    )
    .bind(&description)
    .bind(total_amount)
    .bind(group_id)
    .fetch_one(&mut *tx)
    .await?;

    let mut result_payments = Vec::with_capacity(payments.len());
    for payment in payments {
        let p = sqlx::query_as::<_, ExpensePayment>(
            "INSERT INTO expense_payments (expense_id, user_id, amount)
             VALUES ($1, $2, $3)
             RETURNING *",
        )
        .bind(expense.id)
        .bind(payment.user_id)
        .bind(payment.amount)
        .fetch_one(&mut *tx)
        .await?;
        result_payments.push(p);
    }

    let mut result_splits = Vec::with_capacity(splits.len());

    for split in splits {
        let s = sqlx::query_as::<_, ExpenseSplit>(
            "INSERT INTO expense_splits (expense_id, user_id, amount)
             VALUES ($1, $2, $3)
             RETURNING *",
        )
        .bind(expense.id)
        .bind(split.user_id)
        .bind(split.amount)
        .fetch_one(&mut *tx)
        .await?;

        result_splits.push(s);
    }

    tx.commit().await?;
    Ok((expense, result_payments, result_splits))
}

pub async fn find_all(pool: &PgPool) -> Result<Vec<Expense>, sqlx::Error> {
    sqlx::query_as::<_, Expense>("SELECT * FROM expenses ORDER BY created_at DESC")
        .fetch_all(pool)
        .await
}

pub async fn find_by_id(pool: &PgPool, id: Uuid) -> Result<Option<Expense>, sqlx::Error> {
    sqlx::query_as::<_, Expense>("SELECT * FROM expenses WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn find_by_group(pool: &PgPool, group_id: Uuid) -> Result<Vec<Expense>, sqlx::Error> {
    sqlx::query_as::<_, Expense>(
        "SELECT * FROM expenses WHERE group_id = $1 ORDER BY created_at DESC",
    )
    .bind(group_id)
    .fetch_all(pool)
    .await
}

pub async fn find_splits(
    pool: &PgPool,
    expense_id: Uuid,
) -> Result<Vec<ExpenseSplit>, sqlx::Error> {
    sqlx::query_as::<_, ExpenseSplit>("SELECT * FROM expense_splits WHERE expense_id = $1")
        .bind(expense_id)
        .fetch_all(pool)
        .await
}

pub async fn find_payments(
    pool: &PgPool,
    expense_id: Uuid,
) -> Result<Vec<ExpensePayment>, sqlx::Error> {
    sqlx::query_as::<_, ExpensePayment>("SELECT * FROM expense_payments WHERE expense_id = $1")
        .bind(expense_id)
        .fetch_all(pool)
        .await
}

pub async fn delete(pool: &PgPool, id: Uuid) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM expenses WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn update(
    pool: &PgPool,
    id: Uuid,
    description: String,
    total_amount: Decimal,
    group_id: Option<Uuid>,
    payments: Vec<PaymentInput>,
    splits: Vec<SplitInput>,
) -> Result<Option<(Expense, Vec<ExpensePayment>, Vec<ExpenseSplit>)>, sqlx::Error> {
    let mut tx = pool.begin().await?;

    let expense = sqlx::query_as::<_, Expense>(
        "UPDATE expenses SET description = $1, total_amount = $2, group_id = $3
         WHERE id = $4 RETURNING *",
    )
    .bind(&description)
    .bind(total_amount)
    .bind(group_id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(expense) = expense else {
        return Ok(None);
    };

    sqlx::query("DELETE FROM expense_payments WHERE expense_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    sqlx::query("DELETE FROM expense_splits WHERE expense_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;

    let mut result_payments = Vec::with_capacity(payments.len());
    for payment in payments {
        let p = sqlx::query_as::<_, ExpensePayment>(
            "INSERT INTO expense_payments (expense_id, user_id, amount)
             VALUES ($1, $2, $3) RETURNING *",
        )
        .bind(id)
        .bind(payment.user_id)
        .bind(payment.amount)
        .fetch_one(&mut *tx)
        .await?;
        result_payments.push(p);
    }

    let mut result_splits = Vec::with_capacity(splits.len());
    for split in splits {
        let s = sqlx::query_as::<_, ExpenseSplit>(
            "INSERT INTO expense_splits (expense_id, user_id, amount)
             VALUES ($1, $2, $3) RETURNING *",
        )
        .bind(id)
        .bind(split.user_id)
        .bind(split.amount)
        .fetch_one(&mut *tx)
        .await?;
        result_splits.push(s);
    }

    tx.commit().await?;
    Ok(Some((expense, result_payments, result_splits)))
}

// Computes gross debts from expenses only (before settlements).
// Each expense is reduced to per-user net positions: paid - owed.
// Debtors (negative net) are matched against creditors (positive net).
pub async fn compute_expense_debts(pool: &PgPool) -> Result<Vec<DebtRow>, sqlx::Error> {
    sqlx::query_as::<_, DebtRow>(
        "WITH user_positions AS (
             SELECT expense_id, user_id, SUM(paid) AS paid, SUM(owed) AS owed
             FROM (
                 SELECT expense_id, user_id, amount AS paid, 0::NUMERIC AS owed
                 FROM expense_payments
                 UNION ALL
                 SELECT expense_id, user_id, 0::NUMERIC AS paid, amount AS owed
                 FROM expense_splits
             ) rows
             GROUP BY expense_id, user_id
         ),
         creditors AS (
             SELECT expense_id, user_id, paid - owed AS amount
             FROM user_positions
             WHERE paid - owed > 0
         ),
         debtors AS (
             SELECT expense_id, user_id, owed - paid AS amount
             FROM user_positions
             WHERE paid - owed < 0
         ),
         totals AS (
             SELECT expense_id, SUM(amount) AS creditor_total
             FROM creditors
             GROUP BY expense_id
         )
         SELECT
             d.user_id AS debtor_id,
             c.user_id AS creditor_id,
             SUM(ROUND((d.amount * c.amount / t.creditor_total)::NUMERIC, 2)) AS amount
         FROM debtors d
         JOIN creditors c ON c.expense_id = d.expense_id
         JOIN totals t ON t.expense_id = d.expense_id
         GROUP BY d.user_id, c.user_id",
    )
    .fetch_all(pool)
    .await
}
