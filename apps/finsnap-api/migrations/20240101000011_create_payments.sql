-- A payment is the actual money transfer from one user to another. A single
-- payment is split into one or more settlement *allocations* (the `settlements`
-- table), each optionally tied to a group. This lets a lump-sum payment settle
-- several group balances (and non-group expenses) at once, and records durably
-- which group each portion cleared.
CREATE TABLE payments (
    id         UUID           PRIMARY KEY DEFAULT gen_random_uuid(),
    payer_id   UUID           NOT NULL REFERENCES users(id),
    payee_id   UUID           NOT NULL REFERENCES users(id),
    amount     NUMERIC(12, 2) NOT NULL CHECK (amount > 0),
    note       TEXT,
    created_at TIMESTAMPTZ    NOT NULL DEFAULT NOW(),
    CHECK (payer_id != payee_id)
);

-- `settlements` becomes a per-group allocation of a payment. `group_id` present
-- means the portion settled a group balance; NULL means it settled non-group
-- expenses.
ALTER TABLE settlements
    ADD COLUMN payment_id UUID REFERENCES payments(id) ON DELETE CASCADE,
    ADD COLUMN group_id   UUID REFERENCES groups(id)   ON DELETE SET NULL;

-- Backfill: every existing settlement was its own standalone transaction, so
-- give each one a matching payment and link them (group_id stays NULL = the
-- portion is treated as non-group, matching prior behaviour).
DO $$
DECLARE
    s               RECORD;
    new_payment_id  UUID;
BEGIN
    FOR s IN SELECT * FROM settlements LOOP
        INSERT INTO payments (payer_id, payee_id, amount, note, created_at)
        VALUES (s.payer_id, s.payee_id, s.amount, s.note, s.created_at)
        RETURNING id INTO new_payment_id;

        UPDATE settlements SET payment_id = new_payment_id WHERE id = s.id;
    END LOOP;
END $$;

-- Every settlement must now belong to a payment.
ALTER TABLE settlements
    ALTER COLUMN payment_id SET NOT NULL;

CREATE INDEX idx_settlements_payment_id ON settlements (payment_id);
CREATE INDEX idx_payments_payer_payee   ON payments (payer_id, payee_id);
