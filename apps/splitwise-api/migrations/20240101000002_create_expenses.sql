-- An expense is something one person paid for and others share
CREATE TABLE expenses (
    id           UUID           PRIMARY KEY DEFAULT gen_random_uuid(),
    description  TEXT           NOT NULL,
    total_amount NUMERIC(12, 2) NOT NULL CHECK (total_amount > 0),
    paid_by      UUID           NOT NULL REFERENCES users(id),
    created_at   TIMESTAMPTZ    NOT NULL DEFAULT NOW()
);

-- Tracks how much each participant owes for a given expense
-- e.g. Alice paid $90 for dinner; Bob owes $30, Carol owes $30, Alice owes $30
CREATE TABLE expense_splits (
    id         UUID           PRIMARY KEY DEFAULT gen_random_uuid(),
    expense_id UUID           NOT NULL REFERENCES expenses(id) ON DELETE CASCADE,
    user_id    UUID           NOT NULL REFERENCES users(id),
    amount     NUMERIC(12, 2) NOT NULL CHECK (amount > 0),
    UNIQUE (expense_id, user_id)
);
