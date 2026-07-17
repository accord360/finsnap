CREATE TABLE expense_tags (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT expense_tags_name_length
        CHECK (char_length(btrim(name)) BETWEEN 1 AND 32)
);

CREATE UNIQUE INDEX expense_tags_user_name_unique
    ON expense_tags (user_id, lower(name));

CREATE TABLE expense_tag_assignments (
    expense_id UUID NOT NULL REFERENCES expenses(id) ON DELETE CASCADE,
    tag_id UUID NOT NULL REFERENCES expense_tags(id) ON DELETE CASCADE,
    PRIMARY KEY (expense_id, tag_id)
);

CREATE INDEX expense_tag_assignments_expense_id_idx
    ON expense_tag_assignments (expense_id);
