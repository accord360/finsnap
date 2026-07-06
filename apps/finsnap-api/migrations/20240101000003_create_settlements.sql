-- A settlement is a direct payment to reduce an outstanding balance
-- e.g. Bob pays Alice $30 to clear what he owed from the dinner expense
CREATE TABLE settlements (
    id         UUID           PRIMARY KEY DEFAULT gen_random_uuid(),
    payer_id   UUID           NOT NULL REFERENCES users(id),
    payee_id   UUID           NOT NULL REFERENCES users(id),
    amount     NUMERIC(12, 2) NOT NULL CHECK (amount > 0),
    note       TEXT,
    created_at TIMESTAMPTZ    NOT NULL DEFAULT NOW(),
    CHECK (payer_id != payee_id)
);
