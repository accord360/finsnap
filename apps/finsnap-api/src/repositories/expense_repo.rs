use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    dto::expense::{PaymentInput, SplitInput},
    models::expense::{DebtRow, Expense, ExpensePayment, ExpenseSplit},
};

pub struct CreateExpenseParams {
    pub created_by: Uuid,
    pub description: String,
    pub total_amount: Decimal,
    pub group_id: Option<Uuid>,
    pub payments: Vec<PaymentInput>,
    pub splits: Vec<SplitInput>,
    pub personal_tag_ids: Vec<Uuid>,
    pub group_tag_ids: Vec<Uuid>,
}

pub async fn create(
    pool: &PgPool,
    params: CreateExpenseParams,
) -> Result<(Expense, Vec<ExpensePayment>, Vec<ExpenseSplit>), sqlx::Error> {
    // begin() starts a transaction — like Go's db.BeginTx(ctx, nil)
    // The transaction auto-rolls back when `tx` is dropped if we don't commit.
    // This is Rust's ownership system doing cleanup for free (RAII pattern).
    let mut tx = pool.begin().await?;

    let expense = sqlx::query_as::<_, Expense>(
        "INSERT INTO expenses (description, total_amount, group_id, created_by)
         VALUES ($1, $2, $3, $4)
         RETURNING *",
    )
    .bind(&params.description)
    .bind(params.total_amount)
    .bind(params.group_id)
    .bind(params.created_by)
    .fetch_one(&mut *tx)
    .await?;

    let mut result_payments = Vec::with_capacity(params.payments.len());
    for payment in params.payments {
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

    let mut result_splits = Vec::with_capacity(params.splits.len());

    for split in params.splits {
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

    for tag_id in params.personal_tag_ids {
        sqlx::query(
            "INSERT INTO expense_tag_assignments (expense_id, tag_id)
             VALUES ($1, $2)",
        )
        .bind(expense.id)
        .bind(tag_id)
        .execute(&mut *tx)
        .await?;
    }

    for tag_id in params.group_tag_ids {
        sqlx::query(
            "INSERT INTO group_expense_tag_assignments (expense_id, tag_id)
             VALUES ($1, $2)",
        )
        .bind(expense.id)
        .bind(tag_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok((expense, result_payments, result_splits))
}

/// Expenses the given user created or is involved in: they paid, they owe a
/// split, or the expense belongs to a group they're a member of.
pub async fn find_for_user(pool: &PgPool, user_id: Uuid) -> Result<Vec<Expense>, sqlx::Error> {
    sqlx::query_as::<_, Expense>(
        "SELECT DISTINCT e.* FROM expenses e
         LEFT JOIN group_members gm ON gm.group_id = e.group_id AND gm.user_id = $1
         LEFT JOIN expense_payments ep ON ep.expense_id = e.id AND ep.user_id = $1
         LEFT JOIN expense_splits es ON es.expense_id = e.id AND es.user_id = $1
         WHERE gm.user_id IS NOT NULL
            OR ep.user_id IS NOT NULL
            OR es.user_id IS NOT NULL
            OR e.created_by = $1
         ORDER BY e.created_at DESC",
    )
    .bind(user_id)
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

/// True if `user_id` paid for or is owed a split of the expense, or is a member
/// of the expense's group.
pub async fn is_participant(
    pool: &PgPool,
    expense_id: Uuid,
    user_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let row: Option<(i64,)> = sqlx::query_as(
        "SELECT 1::BIGINT FROM expenses e
         WHERE e.id = $1
           AND (
             e.created_by = $2
             OR EXISTS (
             SELECT 1 FROM expense_payments ep
             WHERE ep.expense_id = e.id AND ep.user_id = $2
             )
             OR EXISTS (
             SELECT 1 FROM expense_splits es
             WHERE es.expense_id = e.id AND es.user_id = $2
             )
             OR EXISTS (
             SELECT 1 FROM group_members gm
             WHERE gm.group_id = e.group_id AND gm.user_id = $2
             )
           )",
    )
    .bind(expense_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.is_some())
}

/// Tag access is narrower than expense visibility: the creator or somebody
/// directly present in the payment/split rows may manage their personal tags.
pub async fn can_manage_tags(
    pool: &PgPool,
    expense_id: Uuid,
    user_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let row: Option<(i64,)> = sqlx::query_as(
        "SELECT 1::BIGINT FROM expenses e
         WHERE e.id = $1
           AND (
             e.created_by = $2
             OR EXISTS (
               SELECT 1 FROM expense_payments ep
               WHERE ep.expense_id = e.id AND ep.user_id = $2
             )
             OR EXISTS (
               SELECT 1 FROM expense_splits es
               WHERE es.expense_id = e.id AND es.user_id = $2
             )
           )",
    )
    .bind(expense_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.is_some())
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

    let previous_group_id =
        sqlx::query_scalar::<_, Option<Uuid>>("SELECT group_id FROM expenses WHERE id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;

    if previous_group_id.is_some_and(|previous| previous != group_id) {
        // A scope change invalidates both kinds of assignment. The caller can
        // then attach tags from the new scope after the expense update.
        sqlx::query("DELETE FROM expense_tag_assignments WHERE expense_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM group_expense_tag_assignments WHERE expense_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }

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
