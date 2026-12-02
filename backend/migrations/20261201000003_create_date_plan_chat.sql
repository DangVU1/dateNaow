-- Place-picking chat and picks (plan 3 Task 4, P35, P36, P40). Quick-reply
-- and system codes are checked by the domain enums, not by CHECK, so new
-- codes need no migration.
CREATE TABLE date_plan_items (
  id UUID PRIMARY KEY DEFAULT uuidv7(),
  plan_id UUID NOT NULL REFERENCES date_plans(id) ON DELETE CASCADE,
  -- 1, 2, 3... within one plan: COALESCE(MAX(seq), 0) + 1 under the plan's
  -- row lock (SELECT ... FOR UPDATE on date_plans).
  seq INT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('place','quick_reply','system')),
  -- For system lines too: the person who acted (P35).
  author_id UUID NULL REFERENCES users(id) ON DELETE SET NULL,
  place_id UUID NULL REFERENCES places(id),
  custom_name TEXT NULL CHECK (char_length(custom_name) BETWEEN 1 AND 100),
  custom_address TEXT NULL CHECK (char_length(custom_address) BETWEEN 1 AND 200),
  quick_code TEXT NULL,
  system_code TEXT NULL,
  created_at TIMESTAMPTZ NOT NULL,
  UNIQUE (plan_id, seq),
  UNIQUE (plan_id, id),               -- target of the composite foreign keys below
  CHECK ((kind = 'place') = (place_id IS NOT NULL OR custom_name IS NOT NULL)),
  CHECK (place_id IS NULL OR custom_name IS NULL),
  CHECK ((custom_name IS NULL) = (custom_address IS NULL)),
  CHECK ((kind = 'quick_reply') = (quick_code IS NOT NULL)),
  CHECK ((kind = 'system') = (system_code IS NOT NULL))
);

-- A plan can only confirm one of its own lines. With confirmed_item_id
-- NULL the key is not checked (MATCH SIMPLE).
ALTER TABLE date_plans ADD CONSTRAINT fk_date_plans_confirmed_item
  FOREIGN KEY (id, confirmed_item_id) REFERENCES date_plan_items(plan_id, id);

CREATE TABLE date_plan_picks (
  id UUID PRIMARY KEY DEFAULT uuidv7(),
  plan_id UUID NOT NULL REFERENCES date_plans(id) ON DELETE CASCADE,
  item_id UUID NOT NULL,
  -- A pick can only point at a line of its own plan.
  FOREIGN KEY (plan_id, item_id) REFERENCES date_plan_items(plan_id, id) ON DELETE CASCADE,
  proposer_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  status TEXT NOT NULL CHECK (status IN ('pending','accepted','declined','withdrawn','cancelled')),
  created_at TIMESTAMPTZ NOT NULL,
  resolved_at TIMESTAMPTZ NULL,
  CHECK ((status = 'pending') = (resolved_at IS NULL))
);
-- At most one pending pick per plan (spec §6.6, P36), even when both
-- partners press "Chọn" at the same moment.
CREATE UNIQUE INDEX uq_date_plan_picks_pending ON date_plan_picks (plan_id) WHERE status = 'pending';
