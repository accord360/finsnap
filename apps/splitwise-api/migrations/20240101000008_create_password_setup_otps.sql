CREATE TABLE password_setup_otps (
    email      TEXT        PRIMARY KEY,
    otp_hash   TEXT        NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
