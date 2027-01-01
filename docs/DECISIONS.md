# dateNaow — Decision Log

Each entry: date, decision, rationale, and source. Superseded entries stay in place, marked **Superseded by #N**. The detailed content of each decision lives in the referenced document; this log records what was decided, when, and why.

---

## #1 — Recommendation approach: curated catalogue + rules (Hướng 2)

- **Date:** 2026-11-23
- **Decision:** Places come from a catalogue curated by admins (Saigon only at first). Gifts are chosen by rule-based scoring. Free-text wishes and notes are analysed with a keyword dictionary, without AI/LLM.
- **Options considered:** (1) Google Places + rules; (2) curated catalogue + rules; (3) Google Places + LLM.
- **Rationale:** accurate prices and date-appropriate places, no per-call API cost, testable logic, and no private data sent to third parties. Trade-off: admins must enter data manually, and coverage starts with Saigon only.
- **Source:** spec §4.

## #2 — Technology stack

- **Date:** 2026-11-23
- **Decision:** Backend Rust + Axum + Tokio + PostgreSQL + SQLx, modular monolith with Clean Architecture; frontend React + Vite + TypeScript; email/password login with JWT and Argon2; Docker Compose for local development.
- **Rationale:** chosen by the project owner.
- **Source:** spec §3, `.claude/CLAUDE.md` §2.

## #3 — Random gift suggestions before a date: buttons and frequency

- **Date:** 2026-11-25
- **Decision:** The speech bubble has four buttons: Chốt món này / Gợi ý khác / Mình tự lo quà rồi / Không tặng quà lần này. The cat suggests at most **3 times per date**, spread evenly over the time from when the date gets a day until the end of that day (three equal windows, at most once per day).
- **Options considered:** at most once per day until the date (Claude's first proposal); once every two days; a total cap.
- **Rationale:** the project owner chose a total cap of 3, spread over the remaining time, so a date planned far ahead does not mean daily interruptions.
- **Source:** spec §7.3.

## #4 — Design spec approved in full

- **Date:** 2026-11-25
- **Decision:** The project owner approved the whole design spec, including every item previously labelled [Đề xuất] (Claude's proposals), the module split (spec §8) and the repository root layout (`.claude/CLAUDE.md` §4). The spec status changed from "bản nháp, chờ duyệt" to "đã duyệt".
- **Rationale:** brainstorming and builder check were done; there are no open questions about requirements. Items in spec §9 remain for the implementer to propose.
- **Source:** `docs/superpowers/specs/2026-11-23-datenaow-design.md`.

## #5 — Implementation split into four plans

- **Date:** 2026-11-25
- **Decision:** Implementation is split into four plans, each ending in working, tested software: (1) foundation + accounts, (2) couples + partner notes + wishes + text analysis, (3) places + date plans + place-picking chat, (4) gifts + occasions + the cat. A short roadmap covers all four. Only the next plan is written in detail, just before it is built, so it can use the real interfaces of the code already written.
- **Options considered:** roadmap + detailed plan 1 (chosen); all four plans in detail now; one single plan.
- **Rationale:** smaller plans are easier to review, and later plans do not drift from code that does not exist yet.
- **Source:** `docs/superpowers/plans/2026-11-25-datenaow-roadmap.md`.

## #6 — Frontend libraries and structure

- **Date:** 2026-11-25
- **Decision:** React Router v8 in library (declarative) mode; TanStack Query v5 for server state; React Context + `useReducer` for the auth session and UI state (no global store library); feature-based folders (`src/app/`, `src/features/<feature>/`, `src/shared/`); ESLint (flat config, typescript-eslint, react-hooks rules) + Prettier; Vitest + React Testing Library + jsdom for tests. Playwright end-to-end tests are deferred to plan 3.
- **Options considered:** TanStack Router + Query; React Router + hand-written fetch; layer-based folders (`pages/`, `components/`, `hooks/`); Biome instead of ESLint + Prettier.
- **Rationale:** React Router is the simplest and best documented router for a learner; TanStack Query avoids hand-writing caching, retries and loading states; feature folders mirror the backend modules; react-hooks lint rules catch common React mistakes.
- **Source:** spec §9 (left to the implementer), `.claude/CLAUDE.md` §2.2.

## #7 — Extra backend crates, date/time library, login rate limiting, PostgreSQL version

- **Date:** 2026-11-25
- **Decision:** Besides the stack in decision #2, the backend may use tower-http, tracing-subscriber, axum-extra (cookies), uuid, dotenvy and chrono. Failed-login limits (per IP and per email, spec §6.1) use a small counter table in PostgreSQL, written in the project, with no rate-limiting crate. PostgreSQL 18 is the database version.
- **Options considered:** chrono + tower_governor; `time` + hand-written counter. PostgreSQL 19 (released 2026-11-19) was not chosen yet because it is only days old.
- **Rationale:** chrono has the most examples with sqlx. A Postgres-backed counter covers both IP and email limits, survives restarts and is easy to test. PostgreSQL 18 is mature and supported until 2030-11.
- **Source:** owner's choice on 2026-11-25; version facts gathered by the `researcher` subagent on 2026-11-25.

## #8 — Keep both test-driven-development skills

- **Date:** 2026-11-25
- **Decision:** Keep the project copy `.claude/skills/test-driven-development` and the Superpowers plugin's `superpowers:test-driven-development`. Neither is deleted.
- **Rationale:** both follow the same red-green-refactor cycle and do not conflict. The project copy matches `.claude/CLAUDE.md` §12 (discover the repo's test command, test pyramid, real PostgreSQL). The plugin's execution skills call their own copy, and one plugin skill cannot be removed without disabling the whole plugin.
- **Source:** owner's choice on 2026-11-25.

## #9 — Plan 1 proposals P1–P13 approved

- **Date:** 2026-11-25
- **Decision:** The owner approved all proposals P1–P13 in `docs/superpowers/plans/2026-11-25-plan-1-foundation-accounts.md` ("Đề xuất cần duyệt cùng kế hoạch") without changes. In short:
  - **P1 — database conventions:** plural snake_case tables; `UUID DEFAULT uuidv7()` keys; `timestamptz`; TEXT + CHECK instead of Postgres ENUM; `idx_`/`uq_` names; VND as BIGINT.
  - **P2 — API conventions:** `/api/v1` prefix; snake_case JSON; one error envelope `{"error":{"code","message","fields"}}` with a fixed status-code table; `Cache-Control: no-store` on auth and `/me` responses.
  - **P3 — sessions:**
    - HS256 JWT access token, valid for 15 minutes.
    - Opaque 32-byte refresh token, stored only as a SHA-256 hash.
    - Each refresh rotates the token and extends its lifetime to 30 days from that moment.
    - Reusing a replaced token more than 30 seconds after the replacement revokes all of the user's sessions; reuse within 30 seconds returns 409 `refresh_conflict` and revokes nothing.
    - Every refresh 401 clears the cookie.
    - Cookie: `dn_refresh`, HttpOnly, SameSite=Strict, Path=/api/v1/auth.
    - Signing up also signs the user in.
  - **P4 — passwords:** 8–128 characters with no composition rules; Argon2id with the crate's default parameters, configurable. *Amended by #16:* common passwords are also rejected. *Amended by #17:* passwords are normalised to NFC.
  - **P5 — attempt limits:** login 5 failures per email and 20 per IP in 15 minutes; password reset 3 per email and 10 per IP per hour. Attempts are recorded before they are counted; IPv6 is limited per /64; limiter keys are hashed; `X-Forwarded-For` is read only when `TRUST_PROXY=true`. *Amended by #13:* the per-email limits are replaced by limits per (email, IP) pair plus a looser global per-email cap. *Amended by #17:* a sign-up limit per IP, and only the rightmost `X-Forwarded-For` entry is used.
  - **P6 — password reset:** single-use link valid for 30 minutes, carrying the token in the URL fragment. The request endpoint always returns 204 and sends the email in a background task. Completing a reset revokes all refresh tokens. SMTP is plaintext to Mailpit only.
  - **P7 — admin bootstrap:** the `make_admin` CLI; admin checks re-read the role from the database.
  - **P8:** OpenAPI is served as JSON only.
  - **P9:** 15-second timeout, 64 KiB body limit, `x-request-id` header.
  - **P10:** CSS Modules; English route paths; Vietnamese UI copy.
  - **P11:** generic repository traits; `dyn` for Clock and EmailSender; concrete Argon2 and JWT services; the password reset transaction calls `PgUserRepository::set_password_hash_in_tx`.
  - **P12:** registering an existing email returns 409 `email_taken` (accepted, since v1 has no email verification).
  - **P13 — extra dependencies:**
    - backend: serde_json, rand, sha2, tower; http-body-util (dev only);
    - frontend (dev only): @testing-library/user-event, @testing-library/jest-dom, jsdom, typescript-eslint, @eslint/js, eslint-plugin-react-hooks, eslint-plugin-react-refresh, eslint-config-prettier, globals;
    - global tool: sqlx-cli.
- **Rationale:** see the "Lý do / ví dụ" column for each item in the plan. The plan was reviewed by the `reviewer` subagent before approval, and its findings were fixed.
- **Source:** `docs/superpowers/plans/2026-11-25-plan-1-foundation-accounts.md`.

## #10 — Plan 1 execution method

- **Date:** 2026-11-25
- **Decision:** Plan 1 is executed subagent-driven: a fresh subagent implements each task, a separate reviewer checks it before the next task starts, and the whole branch is reviewed at the end.
- **Options considered:** subagent-driven (chosen); native (one session implements all tasks, with a single review at the end).
- **Rationale:** the tasks depend tightly on each other's interfaces, and the authentication code is security-sensitive, so catching mistakes task by task is worth the extra cost.
- **Source:** owner's choice on 2026-11-25.
- **Addendum (2026-11-25):** the Superpowers plugin (`superpowers:subagent-driven-development`) is not available in the executing session, so the owner chose to run the same pattern by hand: the main agent launches one implementer subagent per task, then a separate reviewer subagent, and integrates and commits itself. For plan 1 this is a deliberate exception to the global rule that only the main agent edits files.

## #11 — Extra frontend dev dependency: @testing-library/dom

- **Date:** 2026-11-25
- **Decision:** add `@testing-library/dom@10.4.2` as an exact-pinned devDependency of `frontend/`.
- **Options considered:** approve it (chosen); drop React Testing Library, which would change #6.
- **Rationale:** `@testing-library/react` 16.3.3, `@testing-library/user-event` 14.6.13 and `@testing-library/jest-dom` 8.0.0 (approved in #6 / P13) all declare it as a required peer dependency, so the approved test stack does not work without it. It is MIT-licensed and maintained by the same project. Found in plan 1, Task 11.
- **Source:** owner's approval in chat on 2026-11-25.

## #12 — TypeScript 6.0.3 instead of 7.0.2 (version fallback)

- **Date:** 2026-11-25
- **Decision:** pin `typescript@6.0.3` in `frontend/` instead of the planned 7.0.2.
- **Options considered:** TypeScript 7.0.2 (planned); 6.0.3, the newest version typescript-eslint supports (chosen).
- **Rationale:** `typescript-eslint` 8.74.0 declares the peer range `typescript >=4.8.4 <6.1.0`, so TS 7 would break type-aware linting. This applies the version fallback pre-approved in plan 1 ("Phiên bản và phụ thuộc"); no new approval was needed. Revisit when typescript-eslint supports TS 7.
- **Source:** plan 1, Task 11; recorded in `.claude/CLAUDE.md` §2.4.

## #13 — Failed-attempt limits keyed by email + IP (amends P5)

- **Date:** 2026-11-25
- **Decision:** count failed sign-ins per (email, IP) pair — at most 5 per 15 minutes — plus a looser global cap of 50 per email per 15 minutes, keeping 20 per IP per 15 minutes. Password-reset requests are likewise limited per (email, IP) pair (3 per hour) plus the existing 10 per IP per hour and a global cap of 10 per email per hour (the exact reset numbers are Claude's proposal within the chosen option). IPv6 keeps the /64 grouping; keys stay SHA-256 hashed. Supersedes the per-email-only limits in P5 (#9).
- **Options considered:** keep per-email-only limits and correct the P5 risk wording; key by email + IP with a global per-email cap (chosen).
- **Rationale:** the final security review of plan 1 found that, with per-email limits, a stranger sending ~6 wrong passwords every 15 minutes from one IP could lock an account out indefinitely — the correct password was refused too — and the same IP could also exhaust the per-email reset-request limit, blocking recovery. Keying by email + IP stops a single IP from doing that; the global cap still bounds guessing from many IPs (at most 50 guesses per 15 minutes per email). *(Wording corrected on 2026-11-25, see #15: the original said keying by email + IP "stops that" outright.)*
- **Source:** owner's choice in chat on 2026-11-25 (final review finding F2).

## #14 — Forgot-password page shows errors when nothing was sent (amends plan 1, Task 14)

- **Date:** 2026-11-25
- **Decision:** the forgot-password page shows the same confirmation for every 204 response; on 429 it shows the rate-limit message; on a network error, a server error or an invalid email it shows an error message instead of the confirmation.
- **Options considered:** always show the confirmation except on 429 (plan wording "luôn"); show errors when nothing was sent (chosen).
- **Rationale:** confirming "check your inbox" when the request never reached the server misleads the user. The backend's 204 does not depend on whether the account exists, and the review confirmed these error cases reveal nothing about which emails have accounts.
- **Source:** owner's choice in chat on 2026-11-25.

## #15 — Residual lockout risk of #13 accepted for v1

- **Date:** 2026-11-25
- **Decision:** keep the #13 limits as implemented (commit `7589d17`) and accept the residual risk: an attacker with about 10 distinct IPv4 addresses or IPv6 /64s can keep one email's sign-in locked (global cap of 50), and about 4 can block its reset requests (global cap of 10). The #13 rationale was corrected so it no longer claims the lockout is stopped outright. Follow-up before public launch: a "known device" bypass, where a signed cookie set after a successful sign-in lets that device skip the per-email global cap.
- **Options considered:** accept and correct the wording (chosen); a known-device bypass now; count IPv6 pairs per /56.
- **Rationale:** v1 is a small couples app with little incentive for a sustained multi-IP attack. The bypass is the strongest fix but adds a task's worth of code, and /56 grouping does not help against IPv4 address pools. Review of #13, finding D1.
- **Source:** owner's choice in chat on 2026-11-25.

## #16 — Reject common passwords (amends P4)

- **Date:** 2026-11-25
- **Decision:** sign-up and password reset reject passwords found in a list of about 10,000 common passwords. The list is embedded in the backend as a data file, with no new crate. List source (owner-approved in chat on 2026-11-25): SecLists `Passwords/Common-Credentials/10k-most-common.txt`, pinned at commit `e458f754946ed0accb41744db3f71f3a3bbcdbc8` (SHA-256 `68782d6a4a19a4768d5f15dd66bd534e7a33055cc755411e33f16d18c50fdcce`), MIT licence kept next to it as `SECLISTS_LICENSE`. A short hand-written list of common Vietnamese passwords (`vietnamese.txt`, Claude's proposal) is added alongside; the owner reviews it with the code. Sign-in does not check the list, so guesses at common passwords are still counted by the attempt limiter.
- **Options considered:** block common passwords (chosen); accept 50 guesses per 15 minutes per email as decided in #13; lower the global cap to 20.
- **Rationale:** with #13, an attacker using many IPs gets up to 50 guesses per 15 minutes per email (about 4,800 a day, ten times the old P5). Blocking common passwords removes the passwords such guessing finds, and adds no new lockout risk. Lowering the cap would make lockout cheaper (#15), and a daily cap would let a single IP fill it, bringing F2 back. Review of #13, finding D2.
- **Source:** owner's choice in chat on 2026-11-25.

## #17 — Plan 1 review follow-ups (amends P4, P5 and plan 1 Task 7)

- **Date:** 2026-11-26
- **Decision:** before PR #1 is merged, the open items from the plan 1 reviews are settled as follows.
  - **Sign-up limit (amends P5):** at most 10 sign-up attempts per IP address (IPv6: per /64) per hour, using the existing attempt limiter (record first, count second, hashed keys, 429 with `Retry-After`).
  - **`X-Forwarded-For` (amends P5 wording):** with `TRUST_PROXY=true`, only the rightmost entry is used. If it is not a valid address, the socket address is used; entries further left are never used. A warning is logged once if a request carries `X-Forwarded-For` while `TRUST_PROXY` is off.
  - **Logout (amends plan 1 Task 7):** if the refresh token cannot be revoked because of a storage error, logout answers 500 and still clears the cookie, instead of always answering 204.
  - **Unicode passwords (amends P4):** passwords are normalised to NFC before every use (sign-up, password reset, sign-in), so the same password typed on two devices matches. The length rules and the common-password list (#16) apply to the normalised form. Uses the `unicode-normalization` crate, already in the dependency tree through sqlx.
  - **Other fixes:** a wrong HTTP method answers 405 with the JSON error envelope (`method_not_allowed`). Concurrent reset requests leave only one live reset link. Code that sets a new password requires a `NewPassword` type, which only the common-password check can produce. An index on `auth_attempts.attempted_at` serves the prune query. Plan 1 notes that the refresh flow loads the user before rotating the token.
  - **Kept as they are:** the ~1 ms timing difference between known and unknown emails on reset requests; the extra query when a reset is confirmed; shared-IP limits (D3); a reset clearing only the resetting IP's pair (D4).
- **Options considered:** for each item, fix now or defer. For logout: always 204 (plan) or 500 with the cookie cleared (chosen). For Unicode: NFC now (chosen) or record as a known limitation.
- **Rationale:** each fix is small and closes a gap found in review before real users exist. Normalising passwords is free before launch but would need every stored hash migrated after it. A 500 on a failed logout tells the user truthfully that the session may still be live.
- **Source:** owner's choices in chat on 2026-11-26. For the two fix lists the owner accepted Claude's recommendation to do all eight.


## #18 — Plan 2 branch (O1)

- **Date:** 2026-11-26
- **Decision:** plan 2 is built on its own branch, `feat/plan-2-couples-notes-wishes`, cut from `main`.
- **Options considered:** branch from `feat/plan-1-foundation-accounts` without waiting for PR #1 (the owner's first answer); branch from `main` (chosen once plan 1 was merged).
- **Rationale:** the owner chose not to wait for PR #1. By the time the plan was approved, plan 1 was fully on `main` (PR #1 `19a5831` and PR #2 `44d3508`, which includes #17), so branching from `main` needs no later rebase.
- **Source:** owner's answer in chat on 2026-11-26; updated after the plan 2 review; approved with plan 2 on 2026-11-26.

## #19 — Invite code format and redeem limits (O2, amends spec §6.2)

- **Date:** 2026-11-26
- **Decision:** an invite code is `MEO-` plus 6 characters from the 31-character alphabet `23456789ABCDEFGHJKMNPQRSTUVWXYZ` (0, 1, I, L and O are left out), for about 887 million codes. Input ignores case, spaces, dashes and the `MEO` prefix. A redeem attempt is limited to 10 per user per hour and 30 per IP per hour. This replaces the spec §6.2 example `MEO-4827`. Details are in P14 (#21).
- **Options considered:** `MEO-` + 4 digits as in the spec example; `MEO-` + 6 letters and digits with redeem limits (chosen).
- **Rationale:** 4 digits give only 10,000 codes, which can be guessed within the 24-hour lifetime. With 887 million codes and 10 tries per hour, guessing someone's code is practically impossible.
- **Source:** owner's answer in chat on 2026-11-26; approved with plan 2 on 2026-11-26.

## #20 — Unrecognised phrases shown only from 3 distinct users (O3, amends spec §7.2 step 6)

- **Date:** 2026-11-26
- **Decision:** admins see an unrecognised phrase only when at least 3 different users have written it, together with that number of users. This replaces "kèm số lần xuất hiện" in spec §7.2 step 6. Each user is stored only as a keyed hash per (phrase, user), so no one can join one person's phrases back into a sentence. Details, the 90-day expiry and the residual risk are in P15 (#21).
- **Options considered:** show every phrase with an occurrence count (spec); show a phrase only from N distinct users (chosen, N = 3).
- **Rationale:** a phrase that only one person wrote, for example "bị trầm cảm", can identify that person and reveal private context. A phrase written by three or more people is a common way of speaking, which is what the dictionary needs.
- **Source:** owner's answer in chat on 2026-11-26; approved with plan 2 on 2026-11-26.

## #21 — Plan 2 proposals P14–P30 approved

- **Date:** 2026-11-26
- **Decision:** the owner approved all proposals P14–P30 in `docs/superpowers/plans/2026-11-26-plan-2-couples-notes-wishes.md` ("Đề xuất cần duyệt cùng kế hoạch") without changes. In short:
  - **P14 — invite codes (per #19):** codes are stored in plain uppercase form, not hashed. A code lives 24 hours, is single-use, and each user has at most one open code. The invite link is `{APP_BASE_URL}/link?code=…`. Opening the link never links on its own: the user must press "Liên kết". This amends spec §6.2 ("mở link là … thành một cặp").
  - **P15 — unrecognised phrases (per #20):** only runs of 1–3 syllables are kept; numbers, prices, stopwords and 1-character syllables are skipped. The user key is `SHA-256(secret ‖ 0 ‖ phrase ‖ 0 ‖ user_id as 16 raw bytes)`, using the new required env var `KEYWORD_USER_SECRET` (at least 32 bytes). Phrases below the threshold are deleted after 90 days. "Bỏ qua" deletes a phrase, which may come back later; adding it as a `stopword` hides it for good. **Accepted residual risk:** whoever holds both the database and the secret (the server operator) can test whether a given user wrote a given phrase. Rotating the secret restarts the counts.
  - **P16:** new tables `keywords`, `unrecognized_keywords`, `unrecognized_keyword_users`, `partner_notes`, `partner_birthdays`, `wishes`, `couples`, `couple_members`, `couple_invites`, `note_prompts`. The partial unique index `uq_couple_members_active_user` enforces one active couple per user. Unlinked couples are kept.
  - **P17:** analysis results are not stored. Wishes and notes are re-analysed against the current dictionary when needed. Unrecognised phrases are recorded when a text is saved.
  - **P18 — analyser rules:** NFC, lowercase, teencode replacement; accent mode is chosen per candidate phrase (accented phrases use the accented table, unaccented ones the unaccented table); longest match first, up to 4 syllables; a negation applies to the nearest following entry, skipping stopwords and prices in between; a phrase that matches several entries applies all of them; one sub-wish per gift that is not negated; "rất muốn" anywhere marks every sub-wish; price patterns are read before teencode is applied.
  - **P19:** one `keywords` table with the kinds `gift`, `context`, `intensity`, `negation`, `stopword` and `alias`. Tags are lowercase Vietnamese. The in-memory dictionary is an `RwLock` with a generation counter, so a stale load cannot overwrite a newer edit.
  - **P20:** a starter dictionary of about 120 entries is seeded by a migration. The owner writes the full set later.
  - **P21 — size limits:** a wish is 1–200 characters on one line and a note 1–500 characters; each user has at most 100 of each (409 `limit_reached`). Lists are returned in full, without pagination.
  - **P22:** the partner's birthday needs day and month; the year is optional. With a year, the date may not be in the future (Vietnam time).
  - **P23 — privacy on the API:** another user's notes or wishes answer 404, never 403. Responses never contain analysis results. User text is never logged. New routes send `Cache-Control: no-store`. A privacy sweep test walks every OpenAPI path.
  - **P24:** a linked partner sees only the other person's email, the link date and the anniversary. Either partner can set the anniversary; it may not be in the future or before 1950.
  - **P25 — cat prompts:** unlinking gives both users a "refresh" prompt. Linking gives an "update" prompt only to a user who was linked before. Accepting "refresh" needs a second confirmation, then deletes all of that user's partner notes, partner birthday and wishes in one transaction. Accepting "update" opens "Về người ấy" with a link to the wish list.
  - **P26:** a placeholder pixel cat (SVG, 96 px) appears on the home page only when a prompt is pending.
  - **P27:** new pages `/couple`, `/link`, `/partner-notes`, `/wishes`, `/admin/keywords` and `/admin/unrecognized-keywords`.
  - **P28:** no new dependencies; this uses `unicode-normalization` (#17), `sha2` and `chrono::FixedOffset` (+07:00).
  - **P29:** `couples` calls the `*_in_tx` delete functions of `partner_notes` and `wishes`. Redeem limits reuse `AttemptLimiter` with a new `LimitKey::user`. Admin use cases call `actor.require_admin()`.
  - **P30:** admin keyword lists are paginated (`page`, `per_page` ≤ 100) and can be filtered by `kind` and by phrase prefix `q`.
- **Rationale:** see the "Lý do / ví dụ" column for each item in the plan. The `reviewer` subagent reviewed the plan before approval (2 blockers, 9 important, 11 minor findings), and the findings were fixed in the plan.
- **Source:** `docs/superpowers/plans/2026-11-26-plan-2-couples-notes-wishes.md`; owner's approval in chat on 2026-11-26 ("Duyệt cả bảng").

## #22 — Plan 2 execution method

- **Date:** 2026-11-26
- **Decision:** plan 2 is executed subagent-driven, the same way as plan 1 (#10 and its addendum). The main agent launches one implementer subagent per task, then a separate reviewer subagent, and integrates and commits itself. The whole branch gets a `code-reviewer` review at the end (plan 2, Task 17). The #10 exception to the global rule that only the main agent edits files is extended to plan 2.
- **Options considered:** subagent-driven (chosen); one session implements all tasks, with a single review at the end.
- **Rationale:** plan 2 holds privacy-critical code (notes, wishes, the unrecognised list) and concurrency-sensitive code (redeeming invite codes, refreshing notes), so a review after each task is worth the extra cost.
- **Source:** owner's choice in chat on 2026-11-26, following Claude's recommendation.

## #23 — Frontend files are checked out with LF line endings

- **Date:** 2026-11-27
- **Decision:** `.gitattributes` gets `frontend/** text eol=lf`, so frontend files keep LF line endings on every checkout, including Windows with `core.autocrlf=true`.
- **Options considered:** force LF in `.gitattributes` (chosen); set Prettier `"endOfLine": "auto"`.
- **Rationale:** the plan 2 baseline run (Task 0 Step 4) failed `npm run format:check` in 63 files only because the Windows checkout used CRLF, while Prettier 3 expects LF; with `--end-of-line auto` every file passed. Forcing LF fixes the cause and keeps Prettier checking line endings, the same way `*.sh` and `*.sql` are already pinned to LF.
- **Source:** owner's choice in chat on 2026-11-27, following Claude's recommendation.

## #24 — Plan 2 analyser: clarifications found while building Task 2

- **Date:** 2026-11-27
- **Decision:**
  - **Negated intensity carries the negation on (owner).** In plan 2 Task 2 step 5, a match made only of `intensity` entries that follows a negation is negated, and the negation also applies to the next content match. "không thèm son" and "không mê son" mean the user does not want lipstick. A gift or context between the negation and a gift still ends the negation ("không son nước hoa" → "Nước hoa").
  - **Seed additions (owner).** Appendix A gets these stopwords: `mua`, `tặng`, `cần`, `bị`, `nhưng`, `chứ`, `rất`, `vậy`, `tớ`, `người yêu`. It also gets these negations: `chả cần`, `chẳng cần`. The alias `ny` → `người yêu` was already in the seed. `người yêu` is added as a stopword so the expansion does not show up in the unrecognised list. Admins can still edit all of these.
  - **Implementation rules (Claude, within the approved plan):**
    - An `alias` phrase must be one syllable (`too_many_words`), because teencode is replaced token by token. A replacement may have 1–4 syllables.
    - Syllables produced by an alias do not count towards a phrase's accent mode (P18). Only the syllables the user typed decide which table is used, so "ko can son" is read like "không cần son".
    - `gift_name` is stored in NFC and must not contain control characters (`invalid`).
    - In the unrecognised list (P15), stopwords, prices, syllables with digits and one-character syllables split runs and never join them.
- **Rationale:**
  - The `code-reviewer` subagent ran the analyser on the real seed. Read literally, step 5 turned "không thèm son" into a wish for lipstick, the opposite of what it means.
  - The missing seed words made "đừng mua hoa" and "chả cần son" read as wishes.
  - Alias output always carries marks, so without the accent rule "ko can son" missed the `không cần` entry.
- **Source:** owner's choices in chat on 2026-11-27, following Claude's recommendation; `code-reviewer` review of plan 2 Task 2.

## #25: Rotating `KEYWORD_USER_SECRET` (addendum to #21 P15)

- **Date:** 2026-11-27
- **Decision:** #21 P15 says "Rotating the secret restarts the counts", but that does not happen on its own. Old and new user keys would add up, so one person could count twice towards the 3-user threshold. To rotate the secret, run `TRUNCATE unrecognized_keywords CASCADE` in the same deploy. `.env.example`, the README and the config docs say so. The schema does not change.
- **Rationale:** the `code-reviewer` review of plan 2 Task 3 found the gap. A documented operational step keeps the approved P16 schema. The alternative, a `key_id` column, would change it.
- **Source:** Claude, within the approved P15 intent; reported to the owner in the plan 2 progress report.

## #26 — User-written lines are stored in NFC (amends #21 P21)

- **Date:** 2026-11-27
- **Decision:** before a partner note (Task 4) or a wish (Task 5) is trimmed, collapsed and counted, the text is normalised to Unicode NFC, and U+200B (zero-width space) and U+FEFF (byte-order mark) are removed. The stored text is the NFC result. U+200C and U+200D stay, because emoji sequences use them. Length limits (P21) are counted after this step.
- **Rationale:** macOS keyboards send Vietnamese in NFD, where "ữ" is 3 code points. Without NFC a 200-letter note could be rejected as `too_long`, and a body of only invisible characters could be saved. The `unicode-normalization` crate is already a dependency (#17), so nothing new is added.
- **Source:** owner's choice in chat on 2026-11-27, following Claude's recommendation; `code-reviewer` review of plan 2 Task 4.

## #27 — Couples repository: invite generation, lock order and replace check (amends plan 2 Task 6)

- **Date:** 2026-11-27
- **Decision:**
  - `InviteCode::generate()` returns `Result<InviteCode, InviteCodeGenerationError>` instead of `InviteCode`, because the OS random number generator can fail and request paths must not panic (CLAUDE.md §10). `create_invite` maps the error to 500. `InviteCode::from_stored` reads codes back from the database and accepts only `MEO-XXXXXX`.
  - `redeem` locks both `users` rows (`FOR NO KEY UPDATE`, lower id first) before it locks the invite row, so crossed redeems (A enters B's code while B enters A's) run one after the other instead of deadlocking. The loser gets `invalid_or_expired`. **Lock-order rule for later plans:** lock `users` rows first (lower id first), then the couple tables; never lock a `users` row after touching `couples`, `couple_members` or `couple_invites`.
  - `replace_invite` takes the same `users` lock and checks membership inside its transaction, returning `AlreadyLinked` (409). This stops a user who was linked a moment earlier from getting a fresh open code.
  - Unicode dashes (U+2010–U+2015, U+2212) count as "gạch nối" in P14 and are stripped when a code is typed.
- **Rationale:** the `code-reviewer` review of Task 6 found the deadlock (shown by a test) and the replace race. Users see no difference.
- **Source:** owner's approval in chat on 2026-11-27, following Claude's recommendation.

## #28 — Query-string errors (addendum to P2)

- **Date:** 2026-11-28
- **Decision:** endpoints that read query parameters (first used by the plan 2 Task 9 admin lists) answer errors this way:
  - A query value that does not parse, such as `?page=abc` or `?page=-1`, gives 422 `validation_error` with field code `invalid` on that field. Out-of-range values keep `out_of_range`.
  - A query string that cannot be read at all, such as a repeated key (`?page=1&page=2`), gives 400 with the new code `invalid_query`, matching `invalid_json` for request bodies.
  - The parsing helper lives in `shared/extract.rs` so plans 3 and 4 reuse it.
- **Options considered:** `invalid_query` (chosen); reuse the generic `bad_request`.
- **Rationale:** P2 covered only JSON bodies. The `code-reviewer` review of Task 9 asked for one recorded rule before more paginated endpoints arrive. A field-level 422 tells the frontend which parameter is wrong; a named 400 code says the problem is in the URL.
- **Source:** owner's choice in chat on 2026-11-28, following Claude's recommendation; `code-reviewer` review of plan 2 Task 9.

## #29 — Admin keyword lists use stacked cards instead of a table (amends plan 2 Task 16)

- **Date:** 2026-11-28
- **Decision:** the admin pages `/admin/keywords` and `/admin/unrecognized-keywords` show each entry as a card (`<ul>`/`<li>` with a `<dl>` of label and value) instead of the `<table>` the plan describes ("bảng"). The columns stay the same: phrase, kind, gift name, tags and replacement on the keyword page; phrase and number of users on the unrecognised page. Empty values (gift name, tags, replacement) are left out of a card.
- **Options considered:** stacked cards (chosen); a real `<table>` inside a horizontally scrolling box.
- **Rationale:** the app is mobile-first (`.claude/CLAUDE.md` §18). At 375 px a five-column table needs horizontal scrolling, while cards wrap long phrases and tags and keep every value readable.
- **Source:** owner's choice in chat on 2026-11-28, following Claude's recommendation; found while building plan 2 Task 16.

## #30 — Unrecognised phrases get random ids and day-precision timestamps (addendum to #21 P15)

- **Date:** 2026-11-28
- **Decision:** a new migration changes `unrecognized_keywords.id` from `uuidv7()` to `gen_random_uuid()` (version 4) and stores the timestamps of unrecognised phrases rounded down to the day. Existing rows are cleared, since they were dev data only. The 90-day expiry still works, now counted in whole days. A phrase below the threshold may therefore expire up to one day early. In the same review fix, adding or editing a keyword now also removes the unaccented spelling of its phrase from the unrecognised list (the dictionary already matches it); an unaccented keyword removes only itself. The request log now records the path without the query string, so admin search text (and later coordinates) never reaches the logs (P23).
- **Options considered:** random ids and day precision (chosen); keep `uuidv7()` and accept the risk.
- **Rationale:** the whole-branch `code-reviewer` review of plan 2 found that a `uuidv7()` id carries its creation time to the millisecond. All new phrases from one text are inserted in one statement, so they got almost the same id and the same `created_at`. An admin reading `GET /admin/unrecognized-keywords` could then tell which phrases came from one sentence and when it was written. #20 and P15 exist to prevent exactly that.
- **Source:** owner's choice in chat on 2026-11-28, following Claude's recommendation; whole-branch review of plan 2 (Task 17).

## #31 — The 3-user threshold can be gamed with extra accounts: accepted risk for v1 (addendum to #20)

- **Date:** 2026-11-28
- **Decision:** the unrecognised list is left as it is. Anyone who creates two accounts and writes phrase X with both, then sees X listed with 3 users, learns that one real person also wrote X. Watching the count over time also tells them roughly when. This is accepted for v1 and should be looked at again once the app has many users. Possible fixes then: count only accounts older than some age, or raise the threshold.
- **Options considered:** accept and record (chosen); count only accounts at least 7 days old.
- **Rationale:** the app has few users and admins are trusted. The list still never shows sentences or user ids, and the learner only finds out about a phrase they wrote themselves.
- **Source:** owner's choice in chat on 2026-11-28, following Claude's recommendation; whole-branch review of plan 2 (Task 17).

## #32 — Plan 3 branch (O4)

- **Date:** 2026-12-01
- **Decision:** plan 3 is built on `feat/plan-3-places-date-plans`, cut from `main` at `8c445de` after PR #3 (plan 2) was merged.
- **Options considered:** wait for the PR #3 merge and branch from `main` (chosen); branch from `feat/plan-2-couples-notes-wishes` at once and rebase later.
- **Rationale:** plan 3 changes `couples` (Tasks 8 and 10), so branching from a `main` that already has plan 2 avoids a rebase with conflicts.
- **Source:** owner's answer in chat on 2026-12-01; approved with plan 3 on 2026-12-01.

## #33 — Disliked tags lower a place's rank (O5, amends spec §7.1 step 5)

- **Date:** 2026-12-01
- **Decision:** place ranking also uses the viewer's "không thích" tags from "Về người ấy". Each place loses `PLACE_WEIGHT_DISLIKE × (matching disliked tags / disliked tags)` points (default weight 3). A place with a disliked tag ranks lower but is not removed. Details are in P34 (#37).
- **Options considered:** ignore disliked tags, as the spec does; lower the score (chosen); remove the place.
- **Rationale:** with the note "Người ấy dị ứng hải sản", a 4.8★ seafood place should not top the list. It is not removed because the dictionary can misread a sentence.
- **Source:** owner's answer in chat on 2026-12-01, following Claude's recommendation.

## #34 — Each partner gives the other a private nickname (O6)

- **Date:** 2026-12-01
- **Decision:** the chat bar shows a nickname that the viewer chose for their partner, for example "Gấu". It is stored in the viewer's own `couple_members` row (`partner_nickname`, 1–30 characters), is never shown to the partner, and does not carry over to a new couple. Without a nickname the app shows "Người ấy". This is a small feature outside the roadmap (plan 3, Tasks 10 and 17). P24 (#21) is unchanged.
- **Options considered:** a `display_name` profile field the partner sees; a private nickname (chosen); the part of the partner's email before `@`; always "Người ấy".
- **Rationale:** the nickname reveals nothing new to the partner, disappears on unlinking and fits the tone of the app.
- **Source:** owner's answer in chat on 2026-12-01, following Claude's recommendation.

## #35 — WebSocket authenticates with its first message (O7)

- **Date:** 2026-12-01
- **Decision:** after the WebSocket opens, the browser sends `{"type":"auth","token":"<access token>"}` within `WS_AUTH_TIMEOUT_SECS` (default 5 s). The server sends nothing before authentication succeeds, so spec §8 ("xác thực bằng JWT lúc mở kết nối") still holds. Close codes and the rest of the protocol are in P42 (#37).
- **Options considered:** first message (chosen); a one-time 30-second ticket from a REST call; the token in the URL.
- **Rationale:** the token never appears in a URL, where proxies log it, and no ticket table or extra endpoint is needed.
- **Source:** owner's answer in chat on 2026-12-01, following Claude's recommendation.

## #36 — Place photos are stored as uploaded (O8)

- **Date:** 2026-12-01
- **Decision:** place photos are stored as the admin uploaded them; the server only checks the format by its first bytes (P39). EXIF data, including GPS, is not removed. The upload page reminds the admin: "Nên dùng ảnh đã xuất lại hoặc chụp màn hình; ảnh gốc từ điện thoại có thể chứa vị trí nơi chụp."
- **Options considered:** keep the file and remind the admin (chosen); decode and re-encode with the `image` crate to strip EXIF.
- **Rationale:** a photo of a place is usually taken at that place, whose location is public anyway. Re-encoding would add about 7 direct crates and slow the build. Remaining risk: an admin uploads a photo taken at home.
- **Source:** owner's answer in chat on 2026-12-01, following Claude's recommendation.

## #37 — Plan 3 proposals P31–P48 approved

- **Date:** 2026-12-01
- **Decision:** the owner approved all proposals P31–P48 in `docs/superpowers/plans/2026-12-01-plan-3-places-date-plans.md` ("Đề xuất cần duyệt cùng kế hoạch") without changes. In short:
  - **P31 — plan lifecycle and visibility:** the start time must be in the future and at most one year ahead. A plan becomes history at its start time; then every write answers 409 `plan_closed` and the WebSocket refuses it. Together mode needs an active couple (409 `not_linked`); surprise mode works without one. Both partners can see, edit and cancel a together plan; only the creator sees a surprise plan. Anyone else gets 404, never 403. Cancelling keeps the plan in history as "Đã hủy".
  - **P32 — budgets:** the outing budget is 50,000–100,000,000 VND, required and shared. The gift budget is 0–100,000,000 VND, optional and per person, stored in `date_plan_gift_budgets` and returned only as the caller's `my_gift_budget_vnd`.
  - **P33 — location and privacy:** the browser asks for location only when the user presses "Dùng vị trí hiện tại"; otherwise the user picks an area (plan 3, Appendix A). Coordinates are rounded to 2 decimals before storage and sent only in a request body. Each person keeps one latest location per plan. Locations are deleted when the plan is cancelled or over. No API returns the partner's coordinates, area or the midpoint; only `partner_location_set`. Place cards show the area, never a distance. Limits: 10 location updates per hour per plan and 30 suggestion calls per 10 minutes per user. The residual risk is accepted in #38.
  - **P34 — §7.1 rules:** midpoint of the viewer and, if shared, the partner (surprise: the creator and the chosen area centre); 409 `location_required` without the viewer's location. Radius 5 km, widened to 10 km when fewer than 3 places pass all filters; hand-written haversine. Budget filter `min price × 2 ≤ outing budget`. Opening hours at the start time in Vietnam time, ranges past midnight supported, places without hours kept. If at least 3 places have rating ≥ 4.0, only those are kept. Score = weighted sum of rating, liked tags, nearness and price fit, each scaled to 0–1; default weights 4/3/2/1 from env vars; minus the disliked-tag term (#33). Ties go to the nearer place, then the name. Top 10. Tags come only from the viewer's own notes. The weights give a strong tendency, not a strict order.
  - **P35 — chat for choosing places only:** place cards (from suggestions, catalogue search or a custom name and address), quick replies sent as codes only, and system lines that record who acted. At most 300 lines per plan and 60 additions or picks per user per 10 minutes. Cards of hidden places stay visible but greyed out and cannot be picked.
  - **P36 — picking flow:** one pending pick per plan (409 `pick_pending`); only the partner can accept (♥, confirms the place) or decline (✕). The proposer can withdraw. A pending pick waits in the database until the partner opens the plan. Surprise plans have no chat: the creator confirms a place directly.
  - **P37 — animations:** CSS only; the overlay fades in over 200 ms, the card pops up over 350 ms, 8 hearts fly for 1200 ms, and "Chốt kèo! 🎉" shows for 1.6 s. `prefers-reduced-motion` leaves only fades. The pop-up is an `alertdialog` with focus on ✕.
  - **P38:** new pages `/date-plans`, `/date-plans/new`, `/date-plans/:id`, `/admin/places`, `/admin/places/new` and `/admin/places/:id`, plus a home link "Buổi hẹn".
  - **P39 — places and photos:** admins add, edit, hide and unhide places, but never delete them. The plan lists the field rules: Saigon bounding box, `rating_x10`, five categories, up to 10 tags, opening hours per weekday. One photo per place: JPEG/PNG/WebP up to 2 MiB, detected by magic bytes, saved as `{uuid}.{ext}` under `UPLOAD_DIR`, served at `/media/places/…` with `nosniff` and a one-year cache.
  - **P40:** new tables `places`, `place_opening_hours`, `date_plans`, `date_plan_gift_budgets`, `date_plan_locations`, `date_plan_items`, `date_plan_picks`, and the column `couple_members.partner_nickname` (#34). The partial unique index `uq_date_plan_picks_pending` enforces one pending pick. Composite foreign keys `(plan_id, item_id)` keep picks and confirmations inside their own plan.
  - **P41 — unlinking cancels upcoming plans:** inside the unlink transaction, `cancel_upcoming_for_couple_in_tx` cancels the couple's upcoming plans, cancels pending picks and deletes locations. After commit, `UnlinkHandler` notifies the hub through the `DatePlanEvents` trait in `couples::application`. **Lock order (extends #27):** `users` → `couples`/`couple_members` → `date_plans` → `date_plan_*` rows.
  - **P42 — WebSocket protocol:** `GET /api/v1/date-plans/{id}/ws`, `Origin` must match `APP_BASE_URL` (403 before upgrade), messages capped at 4 KiB, authentication per #35. Close codes: `4408` no auth in time, `4401` bad token, `4404` not found, not visible, past or cancelled, `4410` after `cancelled`, `1008` unexpected client message. Events carry no data (`ready`, `changed`, `cancelled`); the client reloads over REST. Gift budget, location and suggestion calls emit no event.
  - **P43 — API rules:** `Cache-Control: no-store` on every new route except `/media`. Chat authors appear as `"me"`, `"partner"` or `null`, never as user ids. Coordinates, areas, budgets, custom place text and query strings are never logged. The privacy sweep test covers every new endpoint.
  - **P44 — module wiring:** `date_plans` uses the existing `GetPartnerHandler` and `GetPartnerTagsHandler` (always with the viewer's id), and the `PlaceCatalog` struct of `places`. Weights come from `PLACE_WEIGHT_*` env vars (0–100). New `AttemptLimiter` actions: `date_plan_chat`, `date_plan_location`, `date_plan_suggest`.
  - **P45 — new dependencies:** axum features `ws` and `multipart`; tower-http features `fs` and `set-header`; tokio feature `fs`; dev-dependency `tokio-tungstenite =0.29.0`; frontend dev-dependency `@playwright/test 1.65.1` with Playwright's Chromium. Versions were re-checked with `cargo info` and `npm view` on 2026-12-01 (plan 3, Task 0 Step 2).
  - **P46 — Playwright e2e:** `frontend/e2e/`, Chromium only with the `Pixel 7` profile, run locally against the Docker dev stack with fixed e2e accounts and places. Two browser contexts act as two phones.
  - **P47:** places are not seeded by a migration. `backend/seeds/dev_places.sql` (12 sample places) is loaded by hand for manual testing.
  - **P48 — hourly location sweep:** approved separately in #39.
- **Rationale:** see the "Lý do / ví dụ" column for each item in the plan. The `reviewer` subagent reviewed the plan before approval (4 blocking, 12 important, 9 minor findings), and the findings were fixed in the plan.
- **Source:** `docs/superpowers/plans/2026-12-01-plan-3-places-date-plans.md`; owner's approval in chat on 2026-12-01 ("Duyệt tất cả").

## #38 — Residual location-probing risk accepted (P33)

- **Date:** 2026-12-01
- **Decision:** suggestions are centred on the midpoint of both partners, as spec §7.1 step 1 requires. A partner who keeps changing their own location and watches which places enter or leave the list can still roughly estimate the other's area. Rounding to about 1.1 km, the rate limits in P33 and never returning coordinates, distances or the midpoint make this slow and coarse (an error of a few km), but cannot stop it. Only a person who has chosen to share their location for that plan can be probed. This is accepted for v1.
- **Options considered:** accept the risk (chosen); suggest only around the viewer, which removes the risk but departs from spec §7.1 step 1.
- **Rationale:** a "place between the two of you" always carries some information about both locations; the remaining leak is coarse and limited to a plan the person chose to share their location for.
- **Source:** owner's explicit acceptance in chat on 2026-12-01, following Claude's recommendation.

## #39 — Hourly background sweep of stale locations (P48)

- **Date:** 2026-12-01
- **Decision:** the backend runs its first background task: a `tokio` loop that starts at boot and repeats every hour, deleting the stored locations of plans that are over or cancelled. Errors are logged and the loop continues; it stops with the server. This is a narrow exception to spec §7.3, which says the app needs no scheduled jobs (that section is about gift prompts).
- **Options considered:** an hourly in-process sweep (chosen); clean up only when someone opens a plan.
- **Rationale:** spec §7.1 keeps only the latest location tied to a plan. Without the sweep, both partners' locations could stay in the database long after the date if neither opens the app again. No new tool or crate is needed.
- **Source:** owner's approval in chat on 2026-12-01, following Claude's recommendation.

## #40 — Plan 3 execution method

- **Date:** 2026-12-02
- **Decision:** plan 3 is executed subagent-driven, the same way as plans 1 and 2 (#10 and its addendum, #22). The main agent launches one implementer subagent per task, then a separate reviewer subagent, and integrates and commits itself. The whole branch gets a `code-reviewer` review at the end (plan 3, Task 19). The #10 exception to the global rule that only the main agent edits files is extended to plan 3. The owner approved in advance the "Commit" step of every plan 3 task; pushing still needs separate approval.
- **Options considered:** subagent-driven (chosen); one session implements all tasks, with a single review at the end.
- **Rationale:** plan 3 holds privacy-critical code (surprise plans, gift budgets, locations) and concurrency-sensitive code (simultaneous picks, unlinking during a pick, WebSocket), so a review after each task is worth the extra cost.
- **Source:** owner's choice in chat on 2026-12-02, following Claude's recommendation.

## #41 — Chat system lines are rate-limited and merged (addendum to P35, #37)

- **Date:** 2026-12-03
- **Decision:** user lines stop at 300 per plan (P35), but system lines (time or budget changed, pick declined or withdrawn, confirmed) skip that cap so an edit or an answer is never blocked. To keep them bounded: (1) every `PATCH /date-plans/{id}` that actually changes something counts as one attempt against the existing `date_plan_chat` limiter (60 per 10 minutes per user, P44); over the limit it returns 429 and changes nothing. A PATCH that changes nothing is not counted. (2) When the chat ends with a run of system lines (no user line and no confirmed line after it) that already holds a line with the same code, a new system line of that code updates that line instead of adding one: it takes the new author and time. For time and budget changes the earlier line may be by either partner, so it shows who changed it last. Pick answers (declined, withdrawn) merge only into a line by the same author, because each answers one partner's proposal and its author must not flip. The run, not only the newest line, is checked so that a PATCH changing both time and budget (two lines) is merged too. Between two lines that are not merged (user lines and confirmed lines) there are then at most 2 time/budget lines and 4 pick lines. Confirmed lines are never merged, so every "Chốt kèo!" stays; each needs an accepted proposal, which the `date_plan_chat` limiter bounds, so only both partners together, on purpose, could fill the 300 lines with them. Merged lines keep their place, so lines are ordered by `seq`, not by time (Task 7 must not expect times to rise down the chat). No new numbers are introduced. History: on 2026-12-03 merging was first same-author only; after the plan 3 Task 5 code review the owner chose merging time and budget lines across partners, over not counting system lines toward 300 or accepting the risk.
- **Options considered:** count and merge (chosen); a hard total ceiling on system lines; leave system lines unbounded.
- **Rationale:** without it, a partner toggling the time could grow the chat without bound and use up the 300-line room for picking places. Example: Bình changes the time five times in a row, or An and Bình take turns, and the chat shows one "... đã đổi giờ hẹn" line, not five.
- **Source:** owner's choice in chat on 2026-12-03, following Claude's recommendation (plan 3 Task 4 review finding, carried in the Task 4 handoff).

## #42 — Area centres of Thủ Đức and Nhà Bè use the populated part (amends plan 3 Appendix A)

- **Date:** 2026-12-03
- **Decision:** the "Chọn quận" centres of Thủ Đức and Nhà Bè are the centres of their populated parts: Thủ Đức 10.850, 106.770 (near Ngã tư Thủ Đức) and Nhà Bè 10.695, 106.740 (near Phú Xuân / Nguyễn Hữu Thọ). Task 4 had moved them to their OpenStreetMap bounding-box centres (10.820, 106.790 and 10.651, 106.729); those fall in sparsely settled land. The other 16 centres keep the bounding-box check of Task 4.
- **Options considered:** populated centres (chosen); keep the bounding-box centres.
- **Rationale:** the centre stands in for where a person in that area most likely is; for Nhà Bè the populated centre is about 5 km closer to where people live, which gives better suggestions.
- **Source:** owner's choice in chat on 2026-12-03, following Claude's recommendation.

## #43 — A late ♥ after unlinking answers 409 `plan_closed` (corrects the P41 example, #37)

- **Date:** 2026-12-05
- **Decision:** when unlinking wins the race against the partner's ♥, the ♥ answers 409 `plan_closed`, not 404 as the example column of P41 in plan 3 said. The P41 example now says so. The rule itself is unchanged; only the example was wrong.
- **Rationale:** P31 keeps a cancelled together plan visible to both former partners as history, and every write to it answers 409 `plan_closed`; a 404 would mean the partner lost sight of the plan, which P31 does not allow. The Task 8 race test asserts exactly 409 `plan_closed`, and Task 16 (frontend) should handle that code on ♥.
- **Source:** plan 3 Task 8 code review; owner's approval in chat on 2026-12-05 ("Yes, fix it").

## #44 — Accept the duplicate crates that axum's `ws` feature pulls in (addendum to #37 P45)

- **Date:** 2026-12-05
- **Decision:** plan 3 Task 9 turns on axum's `ws` feature even though it adds 7 older duplicate crate lines next to the newer ones the project already uses: `digest` 0.10, `block-buffer` 0.10, `crypto-common` 0.1 and `cpufeatures` 0.2 (via `tungstenite` → `sha1`, for the WebSocket handshake key), and `rand` 0.9, `rand_core` 0.9 and `getrandom` 0.3 (via `tungstenite`, for frame masks). Verified on 2026-12-05 with `cargo tree -d -e normal --features axum/ws` against the tree without it. Task 9's check becomes "only these 7 extra duplicates, nothing else".
- **Options considered:** accept the duplicates (chosen); another WebSocket crate instead of axum's built-in support (changes the approved stack §2.1 and adds a new crate); pin other crates to older versions to match (not possible: sqlx 0.9 needs the newer lines).
- **Rationale:** axum 0.8.9 requires `tokio-tungstenite` ^0.29, so the duplicates cannot be avoided while keeping the approved stack. They cost a little build time and binary size; they cause no behaviour difference and remain covered by dependency audits.
- **Source:** owner's choice in chat on 2026-12-05 ("Accept duplicates"), following Claude's recommendation.

## #45 — WebSocket server errors, non-upgrade requests and `APP_BASE_URL` checks (addendum to #37 P42)

- **Date:** 2026-12-05
- **Decision:** three details the P42 protocol did not cover, found while building plan 3 Task 9: (1) when the server fails while checking whether the user may watch the plan (for example a database error), the socket closes with the standard code `1011`; clients treat it as a temporary failure and reconnect with growing waits, like a lost connection (Task 16). (2) A plain HTTP request to `/api/v1/date-plans/{id}/ws` that is not a WebSocket upgrade answers 400 with the error code `websocket_required`, in the project's usual JSON error format. (3) `APP_BASE_URL` must be an http(s) URL; otherwise the server refuses to start, because the `Origin` check needs its origin (scheme, host, port).
- **Options considered:** accept all three (chosen); close with `4404` on a server error too (no new code, but the client would think the plan is gone and stop reconnecting).
- **Rationale:** `1011` is the RFC 6455 code for an unexpected server condition and keeps "plan not available" (`4404`) distinct from "try again". Failing at startup on a bad `APP_BASE_URL` is better than every socket being refused with 403 without a clear cause.
- **Source:** plan 3 Task 9 code review; owner's approval in chat on 2026-12-05 ("Chấp nhận cả ba"), following Claude's recommendation.

## #46 — Suggestions use their own query key (amends plan 3 Task 12)

- **Date:** 2026-12-06
- **Decision:** the frontend query key for a plan's suggestions is `['date-plan-suggestions', id]`, not `['date-plan', id, 'suggestions']` as plan 3 Task 12 said. `suggestionsQueryOptions(id)` in `features/date-plans/api.ts` sets `retry: false`, `refetchOnWindowFocus: false` and a 5-minute `staleTime`. Suggestions are invalidated explicitly, only after a change that alters them: the user's own location, the time, the outing budget or `partner_area`. Plan 3 Task 12 and Task 15 now say so.
- **Options considered:** a separate key (chosen); keep the plan's key and pass `exact: true` to every plan reload in Tasks 15 and 16.
- **Rationale:** TanStack Query matches keys by prefix, so the old key made every reload of the plan (after each action, each WebSocket `ready`/`changed`/`cancelled`, each return to the tab) refetch the suggestions too. Each suggestions call counts against the limit of 30 per 10 minutes (P44), even a 409 `location_required`, and the default `retry: 1` doubled failures, so an active chat would soon get 429. With `exact: true` a single forgotten flag would bring the bug back silently, and unit tests with a mocked API would not catch it. The 5-minute `staleTime` is Claude's choice within the reviewer's "a few minutes".
- **Source:** plan 3 Task 12 code review; owner's approval in chat on 2026-12-06 ("Đổi khóa ngay"), following Claude's recommendation.

## #47 — The plan list returns `cancel_reason` (amends plan 3 Task 5 and Task 14)

- **Date:** 2026-12-06
- **Decision:** each row of `GET /api/v1/date-plans` gets the field `cancel_reason` (`"by_user"`, `"unlinked"` or `null`, always present), with the same value as `cancel_reason` in the plan detail. Task 14 adds it to the backend `PlanSummaryResponse` (with OpenAPI, the `.sqlx` cache and an integration test) and to the frontend `DatePlanSummaryDto`, then shows "Đã hủy vì đã hủy liên kết" on list rows. Plan 3 Task 5 and Task 14 now say so.
- **Options considered:** add the field in Task 14 (chosen); drop the "vì đã hủy liên kết" suffix from the list and show it only on the plan page.
- **Rationale:** Task 14 asked for the suffix on list rows, but the Task 5 list contract had no `cancel_reason`, so the plan contradicted itself (found by the plan 3 Task 12 code review). The field reveals nothing new: both partners already see a cancelled together plan and its `cancel_reason` in the detail (P31), and a surprise plan is listed only for its creator.
- **Source:** plan 3 Task 12 code review; owner's choice in chat on 2026-12-06 ("Thêm trong Task 14"), following Claude's recommendation.

## #48 — The together plan page is a vertical chat (amends #37 P38)

- **Date:** 2026-12-10
- **Decision:** on `/date-plans/:id` (together mode) the chat lines, place cards included, stack vertically in `seq` order: the user's lines on the right, the partner's on the left, system lines centred, as plan 3 Task 15 built it. Only the quick-reply row scrolls sideways. P38's words "thẻ xếp ngang cuộn được" (cards in a sideways-scrolling row) no longer apply.
- **Options considered:** keep the vertical chat (chosen); rebuild the page as a sideways-scrolling row of cards, as P38 said.
- **Rationale:** P38 and the Task 15 text contradicted each other (found in the plan 3 Task 15 code review). A vertical chat reads in time order like a messaging app and keeps each system line ("Người ấy muốn xem chỗ khác", "Chốt kèo!") next to the card it is about; the Task 16 pick dialog sits in the middle of the screen, so it works the same either way. Rebuilding would have redone part of Task 15 and its tests.
- **Source:** owner's choice in chat on 2026-12-10 ("Giữ chat dọc"), following Claude's recommendation.

## #49 — Date-plan WebSocket: send timeout, silent clients and token expiry (addendum to #37 P42)

- **Date:** 2026-12-12
- **Decision:** three rules the P42 protocol did not cover, added after the plan 3 whole-branch review (Task 19): (1) every message the server sends on a date-plan socket must go out within 10 s, or the server treats the connection as gone. (2) The server pings every 30 s; a client that sends nothing at all (not even a pong) for 2 pings in a row is dropped without a close frame, and the browser sees code `1006` and reconnects with the usual backoff. No new close code is introduced. (3) When the access token used for the `auth` message expires while the socket is open, the server closes with the existing code `4401`; the client refreshes the token once and reconnects (Task 16). The client also reconnects with backoff (1–30 s) when a token refresh fails, instead of waiting for the tab to come back.
- **Options considered:** add the three rules (chosen); leave sockets open until TCP gives up and until the user leaves the page.
- **Rationale:** a phone that changes networks can leave a half-open connection that keeps a server task and a hub receiver alive for many minutes; a timeout and a pong check free them within about a minute. Closing on token expiry means a signed-out or expired session stops receiving change notices, the same rule as REST. Example: Bình's phone goes from Wi-Fi to 4G mid-chat; the old socket is dropped within about 60 s and the page reconnects on its own.
- **Source:** plan 3 Task 19 code review; owner's approval in chat on 2026-12-12 ("Duyệt #49, commit"), following Claude's recommendation.

## #50 — Plan 4 branch (O9)

- **Date:** 2026-12-12
- **Decision:** plan 4 is built on `feat/plan-4-gifts-occasions-cat`, cut from `main` at `0fd7498` after PR #4 (plan 3) was merged.
- **Options considered:** wait for the PR #4 merge and branch from `main` (chosen); branch from `feat/plan-3-places-date-plans` at once and rebase later.
- **Rationale:** plan 4 changes code of plan 3 (`date_plans`, `couples`), so branching from a `main` that already has plan 3 avoids a rebase with conflicts.
- **Source:** owner's answer in chat on 2026-12-12 ("Theo khuyên cả 5"), following Claude's recommendation.

## #51 — Placeholder cat sprite drawn by Claude (O10)

- **Date:** 2026-12-12
- **Decision:** until the pixel artist's sprite exists (spec §6.7), Claude draws a placeholder sprite sheet `frontend/src/features/cat/cat-sprite.svg`: one row of 4 frames of 32×32 pixels (idle, blink, pointing paw, peeking), shown at 96 px with `image-rendering: pixelated`. The artist's sprite replaces that file with the same layout; a PNG needs one changed `import` line. Details in P57 (#57).
- **Options considered:** a placeholder sprite now (chosen); wait for the artist's sprite; keep the plan 2 placeholder and only animate peeking in.
- **Rationale:** it does not block the plan, and a fixed frame layout makes the later swap a file replacement.
- **Source:** owner's answer in chat on 2026-12-12, following Claude's recommendation.

## #52 — Who gets holiday reminders (O11, amends spec §7.3)

- **Date:** 2026-12-12
- **Decision:** the cat reminds a user of holidays only if the user is linked, or has at least one "Về người ấy" note or a partner birthday. Birthday reminders need only the partner birthday; anniversary reminders need an active couple.
- **Options considered:** remind everyone; linked users or users with notes or a birthday (chosen); linked users only.
- **Rationale:** a user who keeps notes about someone is courting a person, so a Valentine reminder helps; a user who has just signed up and written nothing is not disturbed.
- **Source:** owner's answer in chat on 2026-12-12, following Claude's recommendation.

## #53 — The gender rule applies to reminders only (O12)

- **Date:** 2026-12-12
- **Decision:** the spec §7.3 gender rule (8/3 and 20/10 only for men, 19/11 only for women) decides which holidays the cat reminds a user of. When the user asks for a gift suggestion themselves, the list of occasions shows every holiday.
- **Options considered:** reminders only (chosen); reminders and the manual list.
- **Rationale:** a user who asks on their own should not have choices hidden; for example a woman may want a gift idea for 20/10.
- **Source:** owner's answer in chat on 2026-12-12, following Claude's recommendation.

## #54 — Residual risk: a giver can probe the names of the partner's wished gifts (O13)

- **Date:** 2026-12-12
- **Decision:** accepted for v1. By asking for suggestions many times with different budgets, occasions and "Gợi ý khác", a giver can learn the gift names (never the sentences) in the linked partner's wish list and roughly their prices. The only limit is 30 suggestions per 10 minutes per user (P60); the 10-item cap per "Gợi ý khác" run does not stop probing, because restarting, changing the budget or switching occasion starts again.
- **Options considered:** accept with the rate limit (chosen); a daily cap of 20 suggestions; no budget change after a suggestion in an occasion.
- **Rationale:** the giver must receive gifts from the wish list, so any limit only slows probing. The recipient still never learns which wishes were suggested, and the sentences never leave the server.
- **Source:** owner's explicit acceptance in chat on 2026-12-12, following Claude's recommendation.

## #55 — Random gift suggestions end at the start time (P51, amends spec §7.3)

- **Date:** 2026-12-13
- **Decision:** the time from a date plan's creation to its **start time** (not to the end of its day, as spec §7.3 says) is split into the three equal windows of #3. Each window's moment comes from `SHA-256("gift-window" ‖ plan_id ‖ user_id ‖ index)`, so nothing random is stored. The cat appears at the first app open after the moment while still in the window; at most once per Vietnam day per plan, three times in all; it stops once the user answers.
- **Options considered:** end at the start time (chosen); keep "end of the day" and accept that the third suggestion is sometimes lost; store random moments in the database.
- **Rationale:** at its start time a plan becomes history and its gift budget can no longer change (#37 P31), so window time after it cannot be used. With "end of the day" a plan made at 8:00 on Monday for 19:00 on Saturday would lose the third suggestion about 11% of the time.
- **Source:** plan 4 P51; owner's approval in chat on 2026-12-13 ("Duyệt cả bảng").

## #56 — Second hourly sweep: stale gift occasion state (P62, extends #39)

- **Date:** 2026-12-13
- **Decision:** the backend runs a second hourly loop, in the same style as the location sweep (#39), that deletes `gift_occasions` rows of occasions more than 30 days past. It never creates reminders: those are still computed when the user opens the app (spec §7.3).
- **Options considered:** a second sweep (chosen); no sweep, leaving the rows until the user refreshes notes or unlinks.
- **Rationale:** these rows hold the gift keys already shown to a giver, which come from the partner's wishes; they should not stay forever.
- **Source:** plan 4 P62; owner's approval in chat on 2026-12-13 ("Duyệt cả bảng").

## #57 — Plan 4 proposals P49–P66 approved

- **Date:** 2026-12-13
- **Decision:** the owner approved all proposals P49–P66 in `docs/superpowers/plans/2026-12-12-plan-4-gifts-occasions-cat.md` ("Đề xuất cần duyệt cùng kế hoạch") without changes. In short:
  - **P49 — occasion calendar:** occasion keys such as `valentine-2027-02-14`, `birthday-…`, `anniversary-…`, `plan-{id}`, `casual-{today}`; fixed holidays, Christmas as one occasion on 24/12 (plans on 24 or 25/12 count), Thất tịch from a 2026–2035 table, birthday from the giver's own notes, anniversary of the active couple, 29/2 → 28/2, Vietnam time. A calendar occasion that falls on a date plan's day follows that plan (earliest start, then id).
  - **P50 — prepared and reminders:** "prepared" means a visible upcoming plan on that day or a budget for the occasion. Early reminder once on T-7…T-4 if not prepared or dismissed; late reminder once on T-3…T-1 (ready question if prepared, last call if not); none on the day; the text uses the real number of days left.
  - **P51 — random suggestions:** see #55. The first appearance asks for the plan's gift budget if missing, stored in `date_plan_gift_budgets` without a WebSocket event.
  - **P52 — asking by hand:** a "Gợi ý quà" button on home and plan pages; the cat is always shown collapsed there and tapping it starts the flow; on home "dịp lễ hay đi date thường?", holidays list or upcoming plans or a casual budget for today.
  - **P53 — bubbles:** budget question with 200k/500k/1tr and "Chỉ mình bạn thấy"; four buttons per #3; "Gợi ý khác" moves to the next unshown gift, with an "out of ideas" bubble.
  - **P54 — §7.4 rules:** wish items with item and context tags; missing price → average of catalogue ideas of the same gift type, else dropped; dislikes exclude; +3/+2 per tag/+1 occasion/+1 price ≥ 80%/−3 chosen at an earlier occasion (same giver, same couple, same gift key); ties by price closeness, name, key; fallback to the catalogue, and "Gợi ý khác" continues into it; weights from `GIFT_WEIGHT_*` env vars (default 3/2/1/1/3).
  - **P55 — cat lines:** composed in the frontend from a reason code (very wanted, liked tag, occasion, budget fit as default); only gift name, tag, price and occasion name, never the recipient's text.
  - **P56 — gift ideas:** name, optional gift type from the dictionary, price range, up to 10 tags, suitable occasions; add, edit, hide, never delete; dev seed `backend/seeds/dev_gift_ideas.sql`.
  - **P57 — the pixel cat:** sprite contract per #51, peek-in 400 ms, blink every 4 s, bubble pop 150 ms, reduced motion static; one bubble at a time, note prompts first; home and plan pages only; hidden while the pick dialog is open.
  - **P58 — tables:** `gift_ideas`, `gift_occasions` (per user and occasion; plan occasions never hold a budget), `gift_history`.
  - **P59 — API:** `POST /cat/next`, `GET /gifts/occasions`, `PUT /gifts/budget`, `POST /gifts/suggestion`, `POST /gifts/answer`, admin gift-idea routes and `GET /admin/gift-types`. Occasion keys and dates travel only in bodies or page state, never in URLs. Suggestions carry no wish id, idea id, source field or score; "choose" acts on the gift currently shown.
  - **P60 — module wiring:** `GetWishesForGiverHandler` replaces `GetAnalyzedWishesHandler` and checks the link itself; `GetPartnerFactsHandler`, `ListGiftPlansHandler`, `GetGiftPlanHandler` are new internal handlers; `couples` calls `gifts::infrastructure::*_in_tx`; `date_plans` never calls `gifts`. Limits `cat_next` 60 and `gift_suggest` 30 per 10 minutes per user.
  - **P61:** pure domain services `calendar`, `cat_timing`, `selection`, tested at every day milestone with fake clocks; `FakeClock::set` in integration tests.
  - **P62 — refresh and unlink:** refreshing notes deletes the gift history of couples the user has left and of the user's unlinked period; unlinking deletes both members' `gift_occasions`; lock order `users` → `couples`/`couple_members` → `date_plans` → `date_plan_*` → `gift_*`; second sweep per #56.
  - **P63:** `no-store`, no WebSocket events, nothing about gifts in plan responses, nothing private logged; privacy sweep canaries for the wish text and budgets.
  - **P64:** no new dependencies.
  - **P65 — frontend:** `features/cat/` rewritten (`CatSprite`, `CatHost`, `GiftCat`, `giftFlow`, `catLines`); money helpers moved to `shared/money.ts` with a new `parseShortVnd`; `/cat/next` called once per page visit, also under `StrictMode`; admin gift-idea pages.
  - **P66:** a Playwright scenario proving the recipient sees no trace of a chosen suggestion, plus a birthday reminder scenario.
- **Rationale:** see the "Lý do / ví dụ" column for each item in the plan. The `reviewer` subagent reviewed the plan before approval (0 blocking, 11 important, 17 minor findings), and the findings were fixed in the plan.
- **Source:** `docs/superpowers/plans/2026-12-12-plan-4-gifts-occasions-cat.md`; owner's approval in chat on 2026-12-13 ("Duyệt cả bảng, commit").

## #58 — Plan 4 execution method

- **Date:** 2026-12-13
- **Decision:** plan 4 is executed the same way as plan 3 (#40): each task runs in its own session, started by the plan 4 coordinating session and kept in the "dateNaow · Kế hoạch 4" sidebar section; inside it an implementer subagent writes the task and a separate reviewer subagent checks it before the next task starts. The whole branch gets a `code-reviewer` review at the end (plan 4, Task 13). The #10 exception to the global rule that only the main agent edits files is extended to plan 4. The owner approved in advance the "Commit" step of every plan 4 task, Task 0 included; pushing still needs separate approval.
- **Options considered:** as plan 3 (chosen); one session implements all tasks, with a single review at the end.
- **Rationale:** plan 4 holds privacy-critical code (the partner's wishes, private budgets, the suggestion history) and timing rules that are easy to get subtly wrong, so a review after each task is worth the extra cost.
- **Source:** owner's choice in chat on 2026-12-13 ("Như KH3, duyệt commit"), following Claude's recommendation.

## #59 — U+0000 is dropped from one-line user text

- **Date:** 2026-12-17
- **Decision:** `shared::text::clean_user_line` drops U+0000 (NUL) along with U+200B and U+FEFF. Every input cleaned by it (wishes, partner notes, partner nickname, custom places, place fields and filters, gift idea names) now saves the text without the NUL instead of failing with 500, because PostgreSQL `TEXT` cannot store that character. Gift idea names still reject every other control character with 422 `invalid`.
- **Options considered:** drop it silently (chosen); reject it with 422 `invalid` in each validator.
- **Rationale:** a real user can hardly type a NUL, so losing it harms no one; one change in one place covers every field and matches how other invisible characters are handled (#26).
- **Source:** found in plan 4 Task 3 (gift idea names); owner's choice in chat on 2026-12-17 ("Bỏ NUL đi (lặng lẽ)"), following Claude's recommendation.

## #60 — Linking a new couple deletes both users' occasion states (amends P62, #57)

- **Date:** 2026-12-18
- **Decision:** the link (`redeem`) transaction deletes every `gift_occasions` row of both users, as unlinking already does (P62). `gift_history` is not touched: it is used only within the same couple, and refreshing notes still deletes the old couples' history. Lock order stays `users` → `couples`/`couple_members` → `gift_*`.
- **Options considered:** delete on linking too (chosen); keep the rows until the occasion is 30 days past (the sweep of #56).
- **Rationale:** occasion states written while single (reminders shown, "Không", a holiday budget, gift keys already shown, a birthday taken from notes about someone else) belong to that time. Kept, they would carry over to the new couple: for example the new couple's Valentine would count as already dismissed or prepared, and no reminder would show. Found in the review of plan 4 Task 5.
- **Source:** owner's choice in the plan 4 coordinator chat on 2026-12-18 ("Xóa, làm trong Task 6"), following Claude's recommendation; built in plan 4 Task 6.

## #61 — Extra lines of the gift cat

- **Date:** 2026-12-30
- **Decision:** the lines and labels that plan 4 Task 11 needed beyond P50-P55 stay as built: "Dịp nào vậy bạn?", "Quà cho buổi hẹn nào?", "Mèo đang nghĩ…", "Dịp này không còn nữa, bạn chọn lại nhé.", "Bạn nhập từ 0 đến 100tr, ví dụ 500k hoặc 1,5tr nhé.", "Mèo chưa tìm được món nào vừa ngân sách của bạn. Bạn thử đổi ngân sách nhé." (P53's line when the app does not know the amount), "date thường" as an occasion name ("quà date thường này"), and the short labels "Số khác", "Gửi", "Thử lại", "Đóng".
- **Rationale:** P53 and P55 gave no text for these steps (picking an occasion or plan, waiting, a wrong amount, an occasion that is gone). Like the other lines they use occasion names and amounts only, never the partner's text.
- **Source:** written by Claude in plan 4 Task 11 (`a8d0749`), approved by the owner in that session's chat on 2026-12-30. The code is in `frontend/src/features/cat/{catLines.ts,giftFlow.ts,GiftActions.tsx}`.

## #62 — The plan page controls start right of the cat

- **Date:** 2026-12-30
- **Decision:** below 640 px the controls of `/date-plans/:id` (status, "Sửa" and its form, the gift budget line and its form, "Hủy buổi hẹn" and its question) start right of the collapsed cat, in the together and surprise views, like the home page links. The empty chat text and "Về danh sách buổi hẹn" do too, because a closed plan is too short to scroll and the cat would cover them for good. The cat keeps its size and place (P57); the title, the cards below and the chat keep the full width. The small buttons among the controls and "Gợi ý quà" grow from 40 to 44 px.
- **Options considered:** move the content (chosen); leave the cat over the left edge of the buttons, which could still be tapped on their right part.
- **Rationale:** the cat has been on this page all the time since plan 4 Task 11 and covered the start of the buttons, of the gift budget line and of the boxes in the edit form. Known limits: chat lines and place cards may still pass under the cat, and on a short closed plan the first of them stays partly under it; on a short phone (640 px high) it covers the start of a line of the surprise view's "Chỉ mình bạn thấy…" note.
- **Source:** owner's answer in the plan 4 coordinator chat on 2026-12-30 ("Lùi sang phải"); built in plan 4 Task 13.

## #63 — Refreshing notes also deletes the user's birthday occasion states (amends P62, #57)

- **Date:** 2026-12-31
- **Decision:** when a user answers "Có" to "Làm mới ghi chú", the user's own `gift_occasions` rows with a birthday key are deleted in the same transaction. The other occasion states and the active couple's `gift_history` stay, as in P62.
- **Options considered:** delete them (chosen); keep them until the hourly sweep, 30 days past the birthday.
- **Rationale:** the key holds the partner's birthday (`birthday-YYYY-MM-DD`), and the app promises to delete the notes forever. P62 kept the rows because unlinking had already deleted the older ones, but a user can ask for a birthday gift after unlinking and before answering, and the date then stayed for up to about 13 months. Only that user could read it. Found in the whole-branch review of plan 4 Task 13.
- **Known limits:** a gift chosen for a birthday in a new couple, while the old question is still pending, keeps its key in that couple's `gift_history`, which P62 protects. A gift request running at the same moment as the refresh can still write one birthday state after it; the hourly sweep deletes it later.
- **Source:** owner's choice in the plan 4 Task 13 chat on 2026-12-31 ("Sửa đi"), following Claude's recommendation.

## #64 — Residual limit: "Chốt món này" with two tabs or devices (P59)

- **Date:** 2026-12-31
- **Decision:** accepted for v1. "Chốt món này" stores the gift the server showed last for that occasion. When the same user has the cat open in two tabs or on two devices, that may be the gift the other tab shows, not the one the user is looking at.
- **Options considered:** accept (chosen); send an opaque token with each suggestion and compare it when the user chooses, which changes the API contract of P59.
- **Rationale:** the stored choice is never shown to anyone. It only lowers the score of that gift at later occasions, so at worst a wrong gift gets the −3. Nothing private leaks. Read from the code in the whole-branch review of plan 4 Task 13, not reproduced.
- **Source:** owner's explicit acceptance in the plan 4 Task 13 chat on 2026-12-31 ("Chấp nhận giới hạn hai tab, ghi vào DECISIONS"), following Claude's recommendation.

## #65 — The repository stays public (O14)

- **Date:** 2027-01-01
- **Decision:** `DangVU1/dateNaow` stays public on GitHub, and so do its container images.
- **Options considered:** public (chosen); private.
- **Rationale:** Actions minutes are free, required checks work on the free plan, and the server needs no token to read code or images. The code, the spec, this log and the commit author emails are readable by anyone, so no secret, server address or personal data may be committed.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #66 — No server yet; its location is open (O15, O16)

- **Date:** 2027-01-01
- **Decision:** plan 5 Tasks 1-8 are done first, without a server. The server location (Singapore or Vietnam) and the domain are chosen before Task 9. Each purchase still needs its own approval.
- **Options considered:** decide later (chosen); a VPS in Singapore now; a VPS in Vietnam now.
- **Rationale:** Tasks 1-8 need only the repository. A database abroad may bring legal duties on cross-border transfer of personal data (plan 5, Appendix A); this was read in secondary sources only and needs a professional's answer.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #67 — Place photos stay on the server disk (O17, amends spec §8)

- **Date:** 2027-01-01
- **Decision:** the first real deployment keeps place photos in the `uploads` volume, with off-site backups, instead of moving them to object storage.
- **Options considered:** disk with backups (chosen); object storage now, as spec §8 said.
- **Rationale:** only admins upload photos, each at most 2 MB, and there is one instance. Object storage adds an SDK, keys and another point of failure without solving a present problem. Revisit with more than one instance or a full disk.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #68 — Email through Resend, backups to Backblaze B2 (O18, O19)

- **Date:** 2027-01-01
- **Decision:** password-reset emails go through Resend (port 465, implicit TLS). Backups are encrypted with restic and stored in Backblaze B2. Creating the accounts is left to the owner.
- **Options considered:** email: Resend (chosen), Brevo, Amazon SES, Mailgun, Postmark; backups: B2 (chosen), Cloudflare R2, VPS snapshots only.
- **Rationale:** both have a free tier that is enough at first (Resend: 100 emails a day; B2: 10 GB), and the restic documentation covers B2 through its S3 API. Snapshots alone are lost together with the VPS account.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #69 — First launch for acquaintances only; plan 6 before opening up (O20)

- **Date:** 2027-01-01
- **Decision:** the first launch is a trial for the owner and a few people who were told how their data is handled. A privacy policy, consent at sign-up and account deletion come in plan 6, before more users are invited.
- **Options considered:** narrow trial (chosen); plan 6 first; open to everyone at once.
- **Rationale:** the app holds private notes, birthdays and approximate locations, and has none of those three features. Known limit: sign-up stays open to anyone who knows the address; plan 5 only keeps the app out of search engines (`noindex`).
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #70 — The owner deploys by hand (O21)

- **Date:** 2027-01-01
- **Decision:** CI builds and publishes the images; the owner runs `deploy.sh` on the server.
- **Options considered:** by hand (chosen); CI connects to the server over SSH after each merge.
- **Rationale:** GitHub never holds a key to the server, and the owner picks the moment of the short interruption.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #71 — Plan 5 proposals P67-P84 approved

- **Date:** 2027-01-01
- **Decision:** the proposals P67-P84 of `docs/superpowers/plans/2027-01-01-plan-5-ci-deployment.md` are approved as written, including what they add: GitHub Actions pinned by SHA, the `caddy`, `restic/restic`, `curlimages/curl` and `node` images, and the `lettre` features `tokio1-rustls`, `ring` and `webpki-roots`. Deleted data leaves the backups after about 38 days (P80).
- **Options considered:** the whole table (chosen); item by item.
- **Rationale:** see the reason next to each proposal in the plan. To be checked with the real key in Task 9: whether `restic forget --prune` works with a B2 key that lacks `deleteFiles`. If it does not, P80 comes back to the owner.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #72 — Privacy policy: operator and contact (O22)

- **Date:** 2027-01-01
- **Decision:** the policy names the owner by their real name and gives a dedicated email address on the app's domain. Name, address and server location (with the provider's name) are environment variables on the server, never in the repository. The owner supplies them before plan 6 Task 11.
- **Options considered:** real name with a dedicated address (chosen); real name with a personal address; the app's name only.
- **Rationale:** users must be told who controls their data, and the repository is public (#65). A dedicated address keeps the personal one off the Internet and can be handed over.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #73 — Minimum age 18, self-declared (O23)

- **Date:** 2027-01-01
- **Decision:** sign-up requires ticking "Tôi đủ 18 tuổi trở lên". No birth date is asked.
- **Options considered:** 18 (chosen); 16; none.
- **Rationale:** avoids the special rules on children's data. Known limit: a false declaration is not detected.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #74 — Together plans stay with the partner after an account is deleted (O24, amends spec §6.2)

- **Date:** 2027-01-01
- **Decision:** past and cancelled together plans stay in the partner's history with the deleted user detached, including places that user typed. Surprise plans of the deleted user are deleted.
- **Options considered:** keep (chosen); keep the plan but delete the user's chat lines; delete the plan for both.
- **Rationale:** it is the partner's history too, and an unchanged history does not reveal the deletion. Known limit: an address typed as a custom place remains; the confirmation text says so.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #75 — Accounts are deleted at once, without an email (O25)

- **Date:** 2027-01-01
- **Decision:** deletion needs the password, takes effect immediately and cannot be undone.
- **Options considered:** at once (chosen); a 7-day waiting period.
- **Rationale:** a simple promise and no "pending deletion" state. Email is only for password resets (spec §2). Known limit: whoever knows the password can delete the account, and the owner of the account is not told.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #76 — Consent gate for existing users and policy changes (O26)

- **Date:** 2027-01-01
- **Decision:** whoever has not accepted the current policy version sees only a consent screen, where they can still download their data, delete the account and sign out. Only a change of meaning raises the version.
- **Options considered:** blocking screen (chosen); a notice only.
- **Rationale:** silence is not consent.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #77 — Two boxes at sign-up, location asked separately (O27)

- **Date:** 2027-01-01
- **Decision:** one box for the account and the core features, one for the age, neither pre-ticked. Location consent is asked at first use.
- **Options considered:** two boxes plus location (chosen); one box for everything; one box for each kind of data.
- **Rationale:** notes, wishes and plans serve one purpose; location is optional and sensitive. Open question for a lawyer (#80): whether the core features may share one consent.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #78 — Users can download their own data (O28)

- **Date:** 2027-01-01
- **Decision:** a JSON file from the settings, after the password is entered again. It leaves out the gift suggestion history and the reminder state.
- **Options considered:** self-service (chosen); by hand on request.
- **Rationale:** by hand, the operator would have to read private notes to send them.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #79 — Location consent can be withdrawn (O29)

- **Date:** 2027-01-01
- **Decision:** a switch in the settings; turning it off deletes the stored locations at once, and the server refuses new ones.
- **Options considered:** yes (chosen); leave it to the browser's permission.
- **Rationale:** the browser's permission neither deletes what is stored nor records the withdrawal.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #80 — Ask a lawyer before the first real user (O30)

- **Date:** 2027-01-01
- **Decision:** before plan 5 Task 9, a lawyer answers: whether the two 60-day filings (processing, cross-border transfer) apply to an individual and how to file them; the legal basis for notes about someone who does not use the app; #77 and #82. The fee needs its own approval.
- **Options considered:** before the first real user (chosen); before opening up; not at all.
- **Rationale:** the 60 days may start with the trial. The legal research read only unofficial copies and summaries (plan 6, Appendix B), and it is not legal advice.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #81 — Backups keep deleted data for at most 30 days (O31, amends P80, #71)

- **Date:** 2027-01-01
- **Decision:** `restic forget --keep-within 21d --prune --max-unused 0` instead of `--keep-within 30d --prune`.
- **Options considered:** at most 30 days (chosen); 30d, at most 39 days; 11d, at most 20 days.
- **Rationale:** 21 days, 1 day until the next backup, 7 days hidden in B2 and 1 day until its daily rule make 30, which fits the deletion deadline found for cases with a processor. By default `restic prune` may keep up to 5% unused data, so P80 did not guarantee 38 days. Known limits: a data error found after 21 days cannot be repaired from a backup; `--keep-within` counts from the newest snapshot, so nothing expires while backups are stopped.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #82 — Consent records are deleted with the account (O32)

- **Date:** 2027-01-01
- **Decision:** `consent_events` rows go with the account.
- **Options considered:** delete (chosen); keep a minimal record for a set time.
- **Rationale:** "everything is deleted" stays true. Known limit: afterwards the operator cannot prove that the person had consented. To be confirmed by the lawyer (#80).
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.

## #83 — Plan 6 proposals P85-P103 approved

- **Date:** 2027-01-01
- **Decision:** the proposals P85-P103 of `docs/superpowers/plans/2027-01-01-plan-6-privacy-account-deletion.md` are approved as written, and so is the policy text in its Appendix A as a draft; the owner approves the final text in Task 11. Among them: a new module `privacy` (P85, amends spec §8), a database read of the account on every signed-in request (P89), a migration that deletes the stored locations collected before consent existed (P91), and a start only after plan 5 Tasks 3-8 are in `main` (P103). No new dependency (P102).
- **Options considered:** the whole table (chosen); item by item.
- **Rationale:** see the reason next to each proposal. The lock order and the sample SQL were reviewed against the code but not run; Task 4 must prove them with tests.
- **Source:** owner's approval in chat on 2027-01-01 ("Duyệt tất cả"), following Claude's recommendation.
