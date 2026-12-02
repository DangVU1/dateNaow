-- Date plans (plan 3 Task 4, P31-P33, P40). A plan becomes history at its
-- start time; cancelling keeps it as history ("Đã hủy"). Surprise plans are
-- visible only to their creator; together plans to every member (current
-- or former) of their couple. Gift budgets and locations are per person, in
-- their own tables, so no query that reads a plan pulls in the partner's
-- budget or location by accident.
CREATE TABLE date_plans (
  id UUID PRIMARY KEY DEFAULT uuidv7(),
  creator_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  -- Together: the couple. Surprise: the creator's couple when created while
  -- linked (so unlinking cancels it, P41), else NULL. Never changes.
  couple_id UUID NULL REFERENCES couples(id),
  mode TEXT NOT NULL CHECK (mode IN ('together','surprise')),
  starts_at TIMESTAMPTZ NOT NULL,
  outing_budget_vnd BIGINT NOT NULL CHECK (outing_budget_vnd BETWEEN 50000 AND 100000000),
  partner_area TEXT NULL CHECK (char_length(partner_area) BETWEEN 1 AND 50),
  status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','cancelled')),
  cancel_reason TEXT NULL CHECK (cancel_reason IN ('by_user','unlinked')),
  cancelled_at TIMESTAMPTZ NULL,
  confirmed_item_id UUID NULL,       -- foreign key added by the next migration (no items table yet)
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  CHECK (mode = 'surprise' OR couple_id IS NOT NULL),
  CHECK (mode = 'surprise' OR partner_area IS NULL),
  CHECK ((status = 'cancelled') = (cancelled_at IS NOT NULL)),
  CHECK ((status = 'cancelled') = (cancel_reason IS NOT NULL))
);
CREATE INDEX ix_date_plans_creator ON date_plans (creator_id, starts_at);
CREATE INDEX ix_date_plans_couple ON date_plans (couple_id, starts_at) WHERE couple_id IS NOT NULL;

-- Each person's own gift budget for a plan (P32); never shown to the partner.
CREATE TABLE date_plan_gift_budgets (
  plan_id UUID NOT NULL REFERENCES date_plans(id) ON DELETE CASCADE,
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  amount_vnd BIGINT NOT NULL CHECK (amount_vnd BETWEEN 0 AND 100000000),
  PRIMARY KEY (plan_id, user_id)
);

-- Each person's one latest location for a plan (P33): GPS rounded to two
-- decimals, or an area centre. Deleted when the plan is cancelled or over.
CREATE TABLE date_plan_locations (
  plan_id UUID NOT NULL REFERENCES date_plans(id) ON DELETE CASCADE,
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  lat DOUBLE PRECISION NOT NULL CHECK (lat BETWEEN 10.3 AND 11.2),
  lng DOUBLE PRECISION NOT NULL CHECK (lng BETWEEN 106.3 AND 107.1),
  source TEXT NOT NULL CHECK (source IN ('gps','area')),
  updated_at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (plan_id, user_id)
);
