-- The private nickname a member gives their partner (plan 3 Task 10, O6b,
-- DECISIONS #34). Stored in the author's own row, so it is never shown to the
-- partner and a new couple starts without one. Cleared on unlinking. 1-30
-- characters after cleaning; NULL means none ("Người ấy").
ALTER TABLE couple_members
  ADD COLUMN partner_nickname TEXT NULL CHECK (char_length(partner_nickname) BETWEEN 1 AND 30);
