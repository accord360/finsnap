-- Add OAuth identity columns to users.
-- google_id / facebook_id uniquely identify the user at the provider.
-- email becomes nullable because some OAuth users don't grant email permission.
ALTER TABLE users
  ADD COLUMN google_id   TEXT UNIQUE,
  ADD COLUMN facebook_id TEXT UNIQUE,
  ADD COLUMN avatar_url  TEXT,
  ALTER COLUMN email DROP NOT NULL;
