-- Phrases the analyser did not recognise (P15, DECISIONS #20). Only runs of
-- 1-3 syllables are stored, never a whole sentence, and never a user id.
CREATE TABLE unrecognized_keywords (
    id         UUID PRIMARY KEY DEFAULT uuidv7(),
    phrase     TEXT NOT NULL CHECK (char_length(phrase) BETWEEN 1 AND 60),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX uq_unrecognized_keywords_phrase ON unrecognized_keywords (phrase);
-- Serves the 90-day prune run on every record (P15).
CREATE INDEX idx_unrecognized_keywords_created_at ON unrecognized_keywords (created_at);

-- One row for each user who wrote the phrase. user_key = SHA-256(secret ‖ 0 ‖
-- phrase ‖ 0 ‖ user_id as 16 raw bytes) differs per phrase, so the phrases of
-- one user cannot be joined back together (P15).
CREATE TABLE unrecognized_keyword_users (
    keyword_id UUID NOT NULL REFERENCES unrecognized_keywords (id) ON DELETE CASCADE,
    user_key   BYTEA NOT NULL CHECK (length(user_key) = 32),
    PRIMARY KEY (keyword_id, user_key)
);
