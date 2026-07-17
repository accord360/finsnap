CREATE TYPE group_member_role AS ENUM ('owner', 'admin', 'member');

ALTER TABLE group_members
    ADD COLUMN role group_member_role NOT NULL DEFAULT 'member';

UPDATE group_members gm
SET role = 'owner'
FROM groups g
WHERE gm.group_id = g.id
  AND gm.user_id = g.created_by;

CREATE TABLE group_expense_tags (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    group_id UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    created_by UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT group_expense_tags_name_length
        CHECK (char_length(btrim(name)) BETWEEN 1 AND 32)
);

CREATE UNIQUE INDEX group_expense_tags_group_name_unique
    ON group_expense_tags (group_id, lower(name));

CREATE TABLE group_expense_tag_assignments (
    expense_id UUID NOT NULL REFERENCES expenses(id) ON DELETE CASCADE,
    tag_id UUID NOT NULL REFERENCES group_expense_tags(id) ON DELETE CASCADE,
    PRIMARY KEY (expense_id, tag_id)
);

CREATE INDEX group_expense_tag_assignments_expense_id_idx
    ON group_expense_tag_assignments (expense_id);
