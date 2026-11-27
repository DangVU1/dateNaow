-- Couples (plan 2, Task 6): invite codes, linking and unlinking (spec §6.2,
-- P14, P16). Unlinked couples are kept for the date history of plan 3.
CREATE TABLE couples (
    id             UUID PRIMARY KEY DEFAULT uuidv7(),
    linked_at      TIMESTAMPTZ NOT NULL,
    anniversary_on DATE NULL,
    unlinked_at    TIMESTAMPTZ NULL
);
CREATE TABLE couple_members (
    couple_id UUID NOT NULL REFERENCES couples (id),
    user_id   UUID NOT NULL REFERENCES users (id),
    left_at   TIMESTAMPTZ NULL,
    PRIMARY KEY (couple_id, user_id)
);
-- Mỗi người thuộc tối đa một cặp đang hoạt động (spec §6.2, P16).
CREATE UNIQUE INDEX uq_couple_members_active_user ON couple_members (user_id) WHERE left_at IS NULL;
CREATE INDEX idx_couple_members_user_id ON couple_members (user_id);
CREATE TABLE couple_invites (
    id         UUID PRIMARY KEY DEFAULT uuidv7(),
    inviter_id UUID NOT NULL REFERENCES users (id),
    code       TEXT NOT NULL CHECK (code ~ '^MEO-[2-9A-HJKMNP-Z]{6}$'),
    created_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at    TIMESTAMPTZ NULL,
    revoked_at TIMESTAMPTZ NULL
);
CREATE UNIQUE INDEX uq_couple_invites_code ON couple_invites (code);
CREATE UNIQUE INDEX uq_couple_invites_open_inviter ON couple_invites (inviter_id) WHERE used_at IS NULL AND revoked_at IS NULL;
