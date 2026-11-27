-- Pending cat prompts about partner notes (plan 2, Task 6 and 8, P25):
-- "refresh" after unlinking, "update" after relinking.
CREATE TABLE note_prompts (
    user_id    UUID NOT NULL REFERENCES users (id),
    kind       TEXT NOT NULL CHECK (kind IN ('refresh', 'update')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, kind)
);
