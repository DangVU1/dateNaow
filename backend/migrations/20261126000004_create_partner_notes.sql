-- "Về người ấy" (plan 2, Task 4): private notes about the partner and the
-- partner's birthday. Only the author ever reads them (spec §6.3, P23).
CREATE TABLE partner_notes (
    id         UUID PRIMARY KEY DEFAULT uuidv7(),
    author_id  UUID NOT NULL REFERENCES users (id),
    body       TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 500),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_partner_notes_author_id ON partner_notes (author_id, created_at);
CREATE TABLE partner_birthdays (
    author_id  UUID PRIMARY KEY REFERENCES users (id),
    day        SMALLINT NOT NULL CHECK (day BETWEEN 1 AND 31),
    month      SMALLINT NOT NULL CHECK (month BETWEEN 1 AND 12),
    year       SMALLINT NULL CHECK (year BETWEEN 1900 AND 2100),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
