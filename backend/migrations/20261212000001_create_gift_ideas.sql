-- Gift idea catalogue kept by admins (plan 4 Task 3, P56).
-- `gift_type` is a dictionary gift name (NFC); there is no foreign key to
-- `keywords`, because one gift name can belong to several dictionary rows
-- ("son" and "son môi" are both "Son").
-- `search_text` is the unaccented, lower-case name used by the admin search
-- (like `places.search_text`, P39); written by the application on every
-- create and update.
CREATE TABLE gift_ideas (
  id UUID PRIMARY KEY DEFAULT uuidv7(),
  name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 60),
  gift_type TEXT NULL CHECK (char_length(gift_type) BETWEEN 1 AND 60),
  price_min_vnd BIGINT NOT NULL CHECK (price_min_vnd >= 0),
  price_max_vnd BIGINT NOT NULL CHECK (price_max_vnd <= 100000000),
  tags TEXT[] NOT NULL DEFAULT '{}' CHECK (cardinality(tags) <= 10),
  occasions TEXT[] NOT NULL DEFAULT '{}' CHECK (occasions <@ ARRAY['valentine','white_valentine','womens_day',
    'vn_womens_day','mens_day','christmas','qixi','birthday','anniversary']::text[]),
  search_text TEXT NOT NULL,
  hidden_at TIMESTAMPTZ NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  CHECK (price_min_vnd <= price_max_vnd)
);
CREATE INDEX idx_gift_ideas_gift_type ON gift_ideas (gift_type) WHERE hidden_at IS NULL;
