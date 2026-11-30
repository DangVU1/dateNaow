-- "Kho mong muốn" (plan 2, Task 5): one free-text line per wish. Only the
-- owner ever reads them; the analysis is never stored (spec §6.4, P17, P23).
CREATE TABLE wishes (
    id         UUID PRIMARY KEY DEFAULT uuidv7(),
    owner_id   UUID NOT NULL REFERENCES users (id),
    body       TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_wishes_owner_id ON wishes (owner_id, created_at);
