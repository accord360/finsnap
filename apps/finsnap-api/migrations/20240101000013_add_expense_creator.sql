-- Existing expenses predate explicit creator tracking, so this remains
-- nullable for historical rows. Every newly created expense sets it.
ALTER TABLE expenses
    ADD COLUMN IF NOT EXISTS created_by UUID REFERENCES users(id) ON DELETE SET NULL;
