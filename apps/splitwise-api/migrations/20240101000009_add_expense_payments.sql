CREATE TABLE expense_payments (
    id         UUID           PRIMARY KEY DEFAULT gen_random_uuid(),
    expense_id UUID           NOT NULL REFERENCES expenses(id) ON DELETE CASCADE,
    user_id    UUID           NOT NULL REFERENCES users(id),
    amount     NUMERIC(12, 2) NOT NULL CHECK (amount > 0),
    UNIQUE (expense_id, user_id)
);

INSERT INTO expense_payments (expense_id, user_id, amount)
SELECT id, paid_by, total_amount
FROM expenses;

ALTER TABLE expenses
    DROP COLUMN paid_by;
