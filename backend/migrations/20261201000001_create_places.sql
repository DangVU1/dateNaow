-- Curated place catalogue (plan 3 Task 2, P39, P40). Places are hidden,
-- never deleted: old chat cards still point at them. Rating is stored x10
-- (4.3 stars = 43), so a value off the 0.1 step such as 4.25 cannot be
-- stored; the API still takes and returns 4.3.
CREATE TABLE places (
  id UUID PRIMARY KEY DEFAULT uuidv7(),
  name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 100),
  address TEXT NOT NULL CHECK (char_length(address) BETWEEN 1 AND 200),
  district TEXT NOT NULL CHECK (char_length(district) BETWEEN 1 AND 50),
  lat DOUBLE PRECISION NOT NULL CHECK (lat BETWEEN 10.3 AND 11.2),
  lng DOUBLE PRECISION NOT NULL CHECK (lng BETWEEN 106.3 AND 107.1),
  price_min_vnd BIGINT NOT NULL CHECK (price_min_vnd >= 0),
  price_max_vnd BIGINT NOT NULL CHECK (price_max_vnd <= 100000000),
  rating_x10 SMALLINT NOT NULL CHECK (rating_x10 BETWEEN 10 AND 50),
  category TEXT NOT NULL CHECK (category IN ('food','cafe','bar','activity','other')),
  tags TEXT[] NOT NULL DEFAULT '{}' CHECK (cardinality(tags) <= 10),
  -- Unaccented, lower case: name + address + district, written by the app
  -- on every create and update (places::domain::search_key).
  search_text TEXT NOT NULL,
  photo_file TEXT NULL,
  hidden_at TIMESTAMPTZ NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  CHECK (price_min_vnd <= price_max_vnd)
);

-- One row per opening range; weekday 0 = Monday ... 6 = Sunday. A range
-- with closes_at <= opens_at runs past midnight into the next day. No rows
-- means the hours are unknown. The primary key also serves the lookup by
-- place_id.
CREATE TABLE place_opening_hours (
  place_id UUID NOT NULL REFERENCES places(id) ON DELETE CASCADE,
  weekday SMALLINT NOT NULL CHECK (weekday BETWEEN 0 AND 6),
  opens_at TIME NOT NULL,
  closes_at TIME NOT NULL,
  CHECK (opens_at <> closes_at),
  PRIMARY KEY (place_id, weekday, opens_at)
);
