-- Occasion state and "already chosen" history (plan 4 Task 5, P51, P58,
-- P59, P62). `gift_occasions` is one user's state for one occasion: the
-- calendar occasion's gift budget, reminders shown, "Không", the gift
-- answer, the next usable random-suggestion window and the day of the last
-- appearance, the gift keys already shown and the one being shown. A plan
-- occasion has `plan_id` and no date or budget (its budget lives only in
-- `date_plan_gift_budgets`). `gift_history` holds the chosen gifts of each
-- giver, per couple (`couple_id` NULL: chosen while unlinked). No column
-- holds a user's sentence; gift keys are dictionary gift names or idea ids.
CREATE TABLE gift_occasions (
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  occasion_key TEXT NOT NULL CHECK (char_length(occasion_key) BETWEEN 1 AND 60),
  occasion_on DATE NULL,                          -- NULL for a plan occasion (its date is in date_plans)
  plan_id UUID NULL REFERENCES date_plans(id) ON DELETE CASCADE,
  budget_vnd BIGINT NULL CHECK (budget_vnd BETWEEN 0 AND 100000000),
  early_shown_at TIMESTAMPTZ NULL,
  late_shown_at TIMESTAMPTZ NULL,
  dismissed_at TIMESTAMPTZ NULL,
  answer TEXT NULL CHECK (answer IN ('chosen','self','none','ready')),
  answered_at TIMESTAMPTZ NULL,
  next_window SMALLINT NOT NULL DEFAULT 0 CHECK (next_window BETWEEN 0 AND 3),  -- earliest window still usable (P51)
  last_appearance_on DATE NULL,
  shown_keys TEXT[] NOT NULL DEFAULT '{}' CHECK (cardinality(shown_keys) <= 10),
  current_key TEXT NULL,                          -- gift being shown, for "Chốt món này" (P59)
  PRIMARY KEY (user_id, occasion_key),
  CHECK ((plan_id IS NULL) = (occasion_on IS NOT NULL)),
  CHECK (plan_id IS NULL OR budget_vnd IS NULL),  -- a plan's gift budget lives only in date_plan_gift_budgets (P32, P58)
  CHECK ((answer IS NULL) = (answered_at IS NULL))
);
CREATE INDEX idx_gift_occasions_occasion_on ON gift_occasions (occasion_on);
CREATE TABLE gift_history (
  id UUID PRIMARY KEY DEFAULT uuidv7(),
  giver_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  couple_id UUID NULL REFERENCES couples(id),
  gift_key TEXT NOT NULL CHECK (char_length(gift_key) BETWEEN 1 AND 80),
  occasion_key TEXT NOT NULL,
  chosen_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX idx_gift_history_giver ON gift_history (giver_id, couple_id);
CREATE INDEX idx_gift_history_couple ON gift_history (couple_id) WHERE couple_id IS NOT NULL;
