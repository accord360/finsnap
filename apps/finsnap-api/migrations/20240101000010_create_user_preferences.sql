CREATE TABLE user_preferences (
    user_id       UUID        PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    currency      TEXT        NOT NULL DEFAULT 'USD',
    theme         TEXT        NOT NULL DEFAULT 'System',
    notifications BOOLEAN     NOT NULL DEFAULT TRUE,
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (currency IN ('USD', 'EUR', 'GBP', 'INR', 'JPY', 'CAD', 'AUD')),
    CHECK (theme IN ('Light', 'Dark', 'System'))
);
