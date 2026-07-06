-- Email/password auth: store a bcrypt hash for users who sign up with a password.
-- Nullable because OAuth users (Google/Meta) never set a password.
ALTER TABLE users
    ADD COLUMN password_hash TEXT;
