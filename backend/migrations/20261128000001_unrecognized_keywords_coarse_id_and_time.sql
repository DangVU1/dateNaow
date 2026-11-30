-- A uuidv7 id holds the insert time to the millisecond, and created_at = now()
-- is the same for every phrase of one text, so an admin could group phrases
-- back into the sentence they came from (P15, DECISIONS #20, #21). New rows
-- get a random (v4) id and a day-precision created_at, at midnight UTC.
-- The 90-day prune reads created_at, so a phrase may go up to one day early.
ALTER TABLE unrecognized_keywords ALTER COLUMN id SET DEFAULT gen_random_uuid();
ALTER TABLE unrecognized_keywords
    ALTER COLUMN created_at SET DEFAULT date_trunc('day', now(), 'UTC');

-- Existing rows still carry the old ids and timestamps; drop them (dev data
-- only). CASCADE also empties unrecognized_keyword_users.
TRUNCATE unrecognized_keywords CASCADE;
