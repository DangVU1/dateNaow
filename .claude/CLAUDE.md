# dateNaow — Project Instructions

## 0. Project Context

dateNaow is a mobile-first web app for couples (dating or newly met) in Saigon (TP.HCM). It answers two questions — "where do we go?" (date places/activities) and "what do I gift?" — delivered through a small pixel cat that peeks in from the screen edge with a "Bạn có biết?" speech bubble.

### 0.1 Sources of truth

| Topic | Source |
|---|---|
| Product requirements, scope, recommendation rules | `docs/superpowers/specs/2026-11-23-datenaow-design.md` |
| Stack, architecture, engineering conventions | This file |
| Decision log (date, decision, rationale, superseded entries) | `docs/DECISIONS.md` |
| Cross-project working rules (approval, reporting, language) | Global `~/.claude/CLAUDE.md` |

Rules for reading the spec:
- The spec was **approved in full on 2026-11-25**. Every item in it is a decision; changing one needs the owner's approval and an entry in `docs/DECISIONS.md`.
- Items listed in spec §9 ("Để lại cho người xây dựng") are left to the implementer: propose a choice, then record it in `docs/DECISIONS.md` (and here or in the spec, where it belongs) once approved.

### 0.2 Current state

- Plan 1 (foundation + accounts) is merged into `main` (PR #1 and PR #2, the latter with `docs/DECISIONS.md` #17): backend `auth`, `users` and the `admin` guard (register, login with attempt limits, refresh rotation with reuse detection, logout, `/me` and gender, password reset via Mailpit, `make_admin` CLI, Dockerfile and compose); frontend scaffold, API client with in-memory access token and single-flight refresh, sign-in/sign-up, forgot/reset password, gender settings and `/admin` placeholder. How to run it: `README.md`.
- Stack versions are pinned (§2.4).
- Implementation is split into four plans (`docs/DECISIONS.md` #5). Roadmap: `docs/superpowers/plans/2026-11-25-datenaow-roadmap.md`. Plan 1 file: `docs/superpowers/plans/2026-11-25-plan-1-foundation-accounts.md` (approved #9, executed subagent-driven #10). Plan 2 file: `docs/superpowers/plans/2026-11-26-plan-2-couples-notes-wishes.md` (approved #18–#21, executed subagent-driven #22). It is merged into `main` (PR #3, `8c445de`). Backend modules: `couples` (invite codes, linking, anniversary, unlink, cat note prompts), `partner_notes`, `wishes`, `text_analysis` (dictionary analyser, unrecognised list) and the admin dictionary API. The backend needs the env var `KEYWORD_USER_SECRET`. Frontend pages: `/couple`, `/link`, `/partner-notes`, `/wishes`, `/admin/keywords`, `/admin/unrecognized-keywords`, and a placeholder cat on the home page. Decisions taken while building it: #23–#31.
- Plan 3 file: `docs/superpowers/plans/2026-12-01-plan-3-places-date-plans.md` (places, date plans, place-picking chat over WebSocket, Playwright e2e). Approved on 2026-12-01: O4–O8 answered (#32–#36), P31–P48 approved (#37), residual location-probing risk accepted (#38), hourly location sweep approved (#39); executed subagent-driven (#40). Built on branch `feat/plan-3-places-date-plans`, cut from `main` at `8c445de`. Tasks 0–10 are committed on that branch (not pushed): places module, date_plans tables and repository, the date-plan API (#41–#42), suggestions, the place-picking chat with one pending pick, and unlinking that cancels the couple's upcoming plans (with a `DatePlanEvents` port) plus the hourly stale-location sweep (#39), and the WebSocket change notices at `GET /api/v1/date-plans/{id}/ws` (Task 9: `DatePlanHub` serves both `PlanEvents` and `DatePlanEvents`; new env var `WS_AUTH_TIMEOUT_SECS`, default 5; #44–#45), and the private partner nickname (Task 10, #34: `couple_members.partner_nickname`, `PUT /api/v1/couple/partner-nickname`, shown only to its author as `partner_nickname` on `GET /couple` and as `partner_label` on every together-plan detail of the current couple; cleared on unlinking), and the privacy sweep extended to plan 3 (Task 11, test-only: probe data for the surprise plan, gift budgets, location and nickname in `tests/integration/privacy_sweep.rs`; `openapi_lists_every_plan_3_path`; Docker image builds and serves `/health`), and the frontend groundwork (Task 12: plan 3 types in `shared/api/types.ts`, `apiFetch` `formData` option, `features/date-plans/{api,format,messages,quickReplies}.ts`, `features/admin/placesApi.ts`, routes `/date-plans…` and `/admin/places…` with placeholder pages, `/media` Vite proxy), and the admin place pages (Task 13: `/admin/places` stacked-card list with search, visible/hidden/all filter, pagination, hide/unhide; `/admin/places/new` and `/admin/places/:id` form with district from `GET /areas` plus free text, pasted "lat, lng" box, opening hours per weekday with unknown/closed, photo preview and upload on the edit page; `features/admin/{OpeningHoursField,PlacePhotoField}.tsx`, `placeForm.ts`, `retry.ts`), and the date plan list and creation pages (Task 14: `GET /date-plans` rows carry `cancel_reason`, #47; `/date-plans` with "Sắp tới"/"Đã qua" tabs and page in the URL; `/date-plans/new` reads `datetime-local` as Vietnam time and sends `+07:00`, client checks mirror P31/P32; `features/date-plans` still imports `Pagination`, `SelectField` and `parseVnd` from `features/admin`, a known tech debt), and the together date plan page (Task 15: `/date-plans/:id` with `TogetherPlan`, `ChatBar`, `PlaceCard`, `AddPlaceSheet`, `LocationPrompt`, `useGeolocation`; geolocation only on button press, suggestions invalidated only after own location, time or outing budget changes (#46); surprise mode is a placeholder until Task 17; `features/date-plans` also imports `retryUnlessClientError`, `SelectField` and `CATEGORY_LABELS` from `features/admin`), and the pick dialog and live updates (Task 16: `PickOverlay` ♥/✕ alertdialog for the partner's pending pick, also on first load, Escape leaves it unanswered with "Xem lại"; "Rút lại" for the proposer; 409 `place_unavailable` keeps the dialog with only ✕; `MatchCelebration` "Chốt kèo! 🎉" with 8 hearts, fade only under reduced motion; `useDatePlanSocket` with first-message auth, backoff 1–30 s plus jitter, 4401 refresh once, 4404/4410/`cancelled` reload and stop; suggestions invalidated when a reload changes time or outing budget; the chat stays vertical, #48; `src/test/setup.ts` installs `src/test/fakeWebSocket.ts`), and the surprise plan page and partner nickname (Task 17: `SurprisePlan` with the "Chỉ mình bạn thấy" notice, partner area saved with a button, own location, suggestions/search/custom place each with "Chốt chỗ này", chosen place on top with "Đổi chỗ", no chat and no WebSocket; `ChatBar` exports `PlanControls`, `AddPlaceSheet` exports `PlaceChooser`; `CouplePage` nickname field via `PUT /couple/partner-nickname`, which reloads cached plans), and the Playwright e2e suite (Task 18: `frontend/e2e/` with `together`, `surprise` and `location` specs on the `Pixel 7` profile against the Docker dev stack; `global-setup.ts` signs in or registers four fixed `e2e-*@example.test` accounts (passwords in `e2e/accounts.ts`, dev database only), grants admin with the prebuilt `make_admin`, unlinks them, cancels their upcoming plans and keeps three `E2E …` places near the Quận 3 centre; `e2e/node.d.ts` declares the few Node APIs used instead of adding `@types/node`; each run uses one invite redeem, limited to 10 per hour; Playwright reuses any dev server already on port 5173). Task 19 is done too: `backend/seeds/dev_places.sql` (12 made-up "(mẫu)" places, loaded by hand, safe to load twice; test `dev_places_seed_is_valid`), README (plan 3 env vars, `uploads` volume, seed loading, e2e steps and caveats, phone testing, reverse proxy for `/api` with WebSocket and `/media`), the roadmap, a manual check at 375×812 with two browsers, and the whole-branch review. Its fixes: the date-plan WebSocket times out sends after 10 s, drops a client that answers 2 pings in a row with nothing, and closes with `4401` when the access token expires (#49); the client reconnects with backoff when a token refresh fails; the stale-location sweep locks rows in order with `SKIP LOCKED`; `set_photo` locks with `FOR NO KEY UPDATE`. Plan 3 is merged into `main` (PR #4, `0fd7498`).
- Plan 4 file: `docs/superpowers/plans/2026-12-12-plan-4-gifts-occasions-cat.md` (gift ideas, gift occasions, cat reminders and random gift suggestions, rule-based gift selection, the animated pixel cat). Approved: O9–O13 answered on 2026-12-12 (#50–#54, the probing risk accepted in #54), P49–P66 approved on 2026-12-13 (#57), with the spec §7.3 amendment of #55 and the second hourly sweep of #56. Built on branch `feat/plan-4-gifts-occasions-cat`, cut from `main` at `0fd7498`. Executed task by task in separate sessions, as plan 3 (#58). Task 0 is done and committed in `8b6882a` (baseline green: 550 unit + 411 integration backend tests, 479 frontend tests). Task 1 is done (`b270dcd`): pure `gifts` domain with occasion keys (`OccasionKey`, canonical parsing, `Debug` never prints dates or plan ids), `Holiday` and the gender rule, the Qixi table 2026-2035 (2033 re-checked), `calendar::upcoming`, reminder stages and the three appearance windows in `cat_timing`; the backend warns at start-up when next year is missing from the Qixi table. Task 2 is done (`ac013c2`): `GiftIdeaFields` validation (P56), `GiftIdea`, `OccasionTag` and `OccasionKind::tag()` (plan and casual → none; the application layer gives a plan on a calendar occasion's day that occasion's tag, P49), case-insensitive `GiftKey` (`type:{name}` / `idea:{id}`), `ReasonKind`, and `selection::{rank, next, estimated_price, fits_occasion}` with integer-only scoring, wishes first then the idea catalogue, at most 10 shown (O13); `WishCandidate::from_analysis` merges item and context tags; `Scored::from_wish` stays internal (P59). Task 3 is done (`46e9068`): migration `gift_ideas` (plan SQL plus a `search_text` column for accent-free search, as `places`), `GiftIdeaRepository` / `PgGiftIdeaRepository` (`list_admin`, `get`, `create`, `update`, `set_hidden`, `visible`; `visible()` skips and warn-logs by id a stored row that breaks the rules, like places), admin API `GET/POST /api/v1/admin/gift-ideas`, `GET/PATCH …/{id}`, `POST …/{id}/hide|unhide`, `GET /api/v1/admin/gift-types` (distinct dictionary gift names via `text_analysis::list_gift_names`); `contains_pattern` moved to `shared::sql`; gift idea names with control characters → 422 `invalid`. Task 4 is done (`527fde6`): `wishes::get_wishes_for_giver` replaces `get_analyzed_wishes` (`GetWishesForGiverHandler` calls `partner_of(giver_id)` itself; no couple → empty; `AnalyzedWish` = `wish_id` + `analysis`, no text), `partner_notes::get_partner_facts` (`PartnerFacts { birthday: (day, month), has_notes }` from the reader's own notes), and `date_plans::{list_gift_plans, get_gift_plan}` (`GiftPlan` with `status` and `phase(now)`, the plan-3 visibility SQL, only the reader's own gift budget, one query each; `get` re-applies the domain rule `viewer_of`, split out of `visibility`, and returns past or cancelled plans with their `Phase`). All internal, no new route; state fields `wishes.for_giver`, `partner_notes.get_facts`, `date_plans.{list_gift_plans, get_gift_plan}`. `bc5fbe6`: `shared::text::clean_user_line` drops U+0000, so user text with a NUL is saved without it instead of failing with 500 (#59). Task 5 is done (`0644d54`): migration `gift_occasions` / `gift_history` (plan SQL), `GiftAnswer` (`chosen`/`self`/`none`/`ready`; "dismiss" is a separate write), `OccasionState` (hand-written `Debug`, `reminder_state`, `appearance_state`), `GiftKey::from_stored`, `GiftOccasionRepository` / `PgGiftOccasionRepository` (`state`, `mark_reminder`, `record_appearance`, `set_budget`, `show`, `dismiss`, `answer`, `chosen_before`; every write is one transaction that inserts the row and locks it `FOR UPDATE`, retried once if an unlink deletes it in between; a new answer replaces the gift chosen earlier for that occasion and couple, P52; at most 10 shown keys), and `gifts::infrastructure::cleanup` (`delete_for_refresh_in_tx` in `couples::refresh_notes_in_tx`: history of couples the user left and of the user's unlinked time, and since #63 the user's `birthday-…` occasion states; `delete_occasions_for_users_in_tx` in `unlink`: both members' occasion states; `delete_stale_occasions` / `run_occasion_sweep`: a second hourly sweep in `main.rs`, rows over 30 days past in Vietnam time, `FOR UPDATE SKIP LOCKED`). No route yet. Task 6 is done (`ff6fffa`): `gifts::application::occasion_context` (from actor, key and now: calendar keys only if in the caller's own `upcoming(…, 365, false)`, `casual` only today, `plan-{id}` through `GetGiftPlanHandler` (404 unseen, 409 `plan_closed` past or cancelled), a calendar occasion on an upcoming plan's day follows the plan (earliest start, then id) and `same_evening` keeps every calendar key of that evening for the −3 and answer replacement) and the routes `GET /api/v1/gifts/occasions`, `PUT /api/v1/gifts/budget` (plan keys through `SetGiftBudgetHandler`, no event), `POST /api/v1/gifts/suggestion` (`gift_suggest` limit 30 per 10 min, 409 `budget_required`, `restart`, `null` when nothing fits, restart with nothing clears the round), `POST /api/v1/gifts/answer` (`chosen` without a current gift → 409 `no_suggestion`; `dismiss`/`ready` only for calendar keys; `ready` never replaces an answer); `GIFT_WEIGHT_*` → `GiftWeights` (0-100, defaults 3/2/1/1/3). Every `gift_occasions` write takes the context's couple and locks `users FOR SHARE` then the current couple `FOR SHARE OF c` before writing; a changed couple → rebuild and retry once, then 500. Linking (`redeem`) deletes both users' `gift_occasions` (#60). No gift action notifies `PlanEvents`. `privacy_sweep.rs`: `SURPRISE_STARTS_AT` 2027-03-27, Valentine budget probe 6 666 666, `BODY_KEYED_ROUTES`. Task 7 is done (`30350f3`): `POST /api/v1/cat/next` (`gifts::application::next_cat_bubble`), body `{"context":"home"}` or `{"context":"date_plan","plan_id"}` → `{"bubble": null | reminder | gift}`. Reminder `{"kind":"reminder","stage":"early"|"late","prepared","has_plan","days_left","occasion"}` (always the calendar key; reminder calendar `upcoming(…, 7, true)` with the caller's gender and O11; `prepared` = a visible upcoming plan that day or the key's own budget; `has_plan` only on a late reminder with a plan, so the frontend picks P50's line); gift `{"kind":"gift","occasion","budget_required","suggestion"}` (with a budget the first gift as `suggestion` with `restart` would, through `SuggestGiftHandler::suggest`, without spending `gift_suggest`). `OccasionDto` = `key`, `kind` (`holiday`/`birthday`/`anniversary`/`date_plan`), `holiday`, `date`, `plan_id`. Home order: late, then early reminders (by date, then key), then plans by due window moment, start, id; plan page only that plan (unseen → 404, past or cancelled → `null`). `mark_reminder` / `record_appearance` returning false (another tab) → next candidate; `CoupleChanged` → decide again once, then 500. An ending answer under a calendar key on the plan's day also ends that plan's suggestions (P49). Limit `cat_next` 60 per 10 min, counted after body validation (422 `context: invalid_choice`, `plan_id: required|invalid|not_allowed`). `FakeClock::set`; `privacy_sweep` `BODY_KEYED_ROUTES` has `/cat/next`. Task 8 is done (`265930c`): tests and seed only, no leak found. `privacy_sweep.rs` has `setup_with_gifts` (Bình's wish `CANARYGIFTWISH`, An's White Valentine budget 6 666 666 and together-plan budget 7 777 777 set through `PUT /gifts/budget`, a gift suggested from that wish and chosen; the probes are checked in the database) and sweeps every `GET` plus `POST /cat/next` as An (never the wish text or id), Bình and Chi (no budget, no `gift_name`, `history` or non-null `suggestion`; Chi may read `gift_name` in the keyword dictionary only); `openapi_lists_every_plan_4_path` lists exactly the 12 plan 4 operations; `backend/seeds/dev_gift_ideas.sql` (15 made-up "(mẫu)" ideas, loaded by hand, safe to load twice; test `dev_gift_ideas_seed_is_valid`); Docker image builds and serves `/health`. Task 9 is done (`4a1bb52`): `shared/money.ts` (`formatVnd`, `parseVnd` moved there, `formatVndRange`, `parseShortVnd`: "500k", "1,5tr", at most two decimals after a comma, "1.5tr" and "1,500k" rejected); plan 4 types in `shared/api/types.ts`; `features/cat/api.ts` (`getNextCatBubble`, `getGiftOccasions`, `setOccasionBudget`, `suggestGift`, `answerGift`; occasion keys in bodies only) and `features/cat/occasions.ts` (P55 names, `occasionLabel(occasion, planStartsAt?)` because the API sends no start time for a plan, `occasionDate`, `capitalizeFirst`); admin pages `/admin/gift-ideas` (stacked cards, search, visible/hidden/all filter, pagination, hide/unhide), `/admin/gift-ideas/new` and `/admin/gift-ideas/:id` (gift type from `GET /admin/gift-types`, a stored type missing from the dictionary stays selected with a warning, compared ignoring case as the backend does; quick prices; nine occasion checkboxes). Follow-up `fa7d25c`: the place and gift idea edit forms open only with data loaded in this visit (`features/admin/useOpenedFresh.ts`), and `storeSavedPlace` / `storeSavedGiftIdea` cancel only the lists and the saved item. Known: plain `npm test` can hit 5 s timeouts on a busy machine (`npm test -- --shard=N/3 --maxWorkers=3` passes). Task 10 is done (`587cd68`): `features/cat/CatSprite.tsx` shows `cat-sprite.svg` (placeholder by Claude, O10a: one row of 4 frames of 32x32, in order idle, blink, index finger up, peeking; a PNG with the same layout needs one changed import line) at 96x96 with `pose` (`idle`/`peek`/`point`) and `animate`; slide-in 400 ms, blink 150 ms every 4 s and the bubble's 150 ms scale-in are CSS only and off under `prefers-reduced-motion`. `CatBubble` has `initiallyOpen` (default `true`, read on first mount only); a new `key` replays the slide. `src/test/moduleStyles.ts` lets tests check the real CSS modules, which Vitest otherwise empties. Task 11 is done (`a8d0749`): `features/cat/CatHost.tsx` on the home page and both plan views shows one cat at a time: the note questions of plan 2 first, else `GiftCat` (`giftFlow.ts` reducer, `GiftActions.tsx` buttons, `catLines.ts` P50-P55 texts). `POST /cat/next` is sent once per visit, only while the tab is visible, no dialog is open and no note question was shown in that visit; an answer that arrives after the user started a flow is dropped. The cat always stays collapsed on these pages (also on closed plans) and a tap or the page's "Gợi ý quà" starts a manual ask; choosing an occasion asks the server first and a 409 `budget_required` leads to the budget question. `CatBubble` can be controlled (`open`, `onOpen`, `openLabel`, `focusRequestRef`): a bubble that arrives by itself never takes focus, one the user asked for does. "Tạo buổi hẹn" passes the day in the router state, never in the URL. Below 640 px the home links are indented 76 px to clear the cat. Task 12 is done (`9778ef5`): `frontend/e2e/gifts.spec.ts` proves in the browser that no API answer or page of the giver holds the raw wish text or its id, that the recipient's `/wishes`, `/` and `/date-plans` show no trace of the chosen gift and `GET /wishes` stays word for word the same, that a gift budget typed on the plan page changes nothing in the partner's plan answer, and that a birthday reminder 5 days ahead does not return after "Không". `global-setup.ts` keeps two fixed ideas ("E2E Khung ảnh", "E2E Hộp nhạc") and clears the wishes, partner birthday and pending note questions of the e2e accounts; `helpers.ts` has `recordApi`, which fails when an answer could not be read. More than about 4 suite runs in 10 minutes hit the `cat_next` limit (429). WebSocket silence after gift actions stays a backend test. Task 13 is done (`025ab83`, `e7c1837`, `1fc90f6`, `11d4bd2`): the whole check (692 unit + 494 integration backend tests, 666 frontend tests in three shards, 6 e2e tests, a manual check at 375x812 with two browser sessions), README (gift idea seed, trying the cat by hand, replacing the sprite, e2e limits) and the whole-branch review (no leak found). Its fix: `GiftOccasionRepository::show` answers `false` instead of failing when another tab filled the round of 10 gifts, and the suggestion is then `null`. `privacy_sweep.rs` also compares every `GET` answer of the partner and the admin word for word before and after a gift is chosen. Below 640 px the plan page controls start right of the cat (#62). `8391c42`: "Làm mới ghi chú" also deletes the user's own birthday occasion states (#63). Accepted for v1: with two tabs, "Chốt món này" may store the gift the other tab shows (#64). Plan 4 is merged into `main` (PR #5 `0bb9477`, PR #6 `e4f4528`, PR #7 `662af93`, PR #8 `bbd38bd`).
- Plan 5 file: `docs/superpowers/plans/2027-01-01-plan-5-ci-deployment.md` (CI, production images and Compose stack, SMTP over TLS, backups, deploy script). Approved on 2027-01-01 (#65-#71). Task 0 is done. Task 1 is merged into `main` (PR #9 `6a6ee0c`): `.github/workflows/ci.yml` with jobs `backend`, `frontend` and `frontend-test` (three shards), green on Linux; proving that CI catches errors (Task 1 Step 5) is still open. Task 2 is merged (PR #10 `f85e00a`): job `e2e`; its Steps 4 (three green runs in a row) and 5 (owner: branch protection with `smoke` as a required job, Dependabot alerts, secret scanning, P69) are not ticked in the plan. Task 3 is merged (PR #11 `4005685`): `SMTP_TLS` (`none`/`starttls`/`implicit`), `SMTP_USERNAME`, `SMTP_PASSWORD`; a try against a real SMTP provider (Step 7) is open. Task 4 is merged (PR #13 `5f96c6b`): the backend image also ships `make_admin`; the `web` image (`frontend/Dockerfile`, `frontend/Caddyfile`) is Caddy with the built frontend: it proxies `/api` and `/media`, sets the security headers (CSP `'self'`, images also `blob:` and `data:`), answers 404 for a missing `/assets/*` file and JSON 502 (`unavailable`) when the backend is down. The Caddyfile differs from the plan text and the file is right: every log drops the whole query, headers and client addresses; errors answered by `handle_errors` have their own logger at DEBUG without the message (it can hold the client's address), so look at the backend for the cause of a 502; never turn on `debug` there. Task 5 is merged (PR #14 `2268b33`): `deploy/docker-compose.yml` (project `datenaow-prod`), `deploy/.env.example` and `deploy/smoke.sh [--keep] <backend-image> <web-image> <tag>` (11 checks from outside, own project `datenaow-smoke`, needs ports 80 and 443 free); CI job `smoke` builds both images and runs it, and on `main` keeps them as the artifact `images` for one day. All 7 jobs are green on `main`. The e2e specs and an admin photo upload ran on that stack without a CSP violation. Task 7 is merged (PR #16 `f001a5c`): `deploy/deploy.sh [--with-migrations]`, run on the server in a clone at `/opt/datenaow` after `git checkout --detach <commit>` (checks migrations, pulls, backs up, starts, calls the public health address, writes `deploy/.last-good`), and the CI job `publish`, which pushes the tested images to GHCR (public) for every commit pushed to `main`. Task 6 is merged (PR #17 `7060f77`): `deploy/backup.sh` (restic to B2, 21 days, #81), `deploy/restore-drill.sh` and the `deploy/systemd/` units. The first commit to deploy for real is `7060f77`: `f001a5c` has images but no `backup.sh`. Task 8 is done: `docs/deployment.md`, the operating guide; its deploy, rollback, secret and restore commands were run in an Ubuntu container with a local restic repository. Not verified: B2 (also whether a key without `deleteFiles` can hide files), Resend, systemd on a real server, a real domain. Known trap: `datenaow-backup.service` allows 3 starts in 12 hours, successful ones included (`StartLimitBurst`), so after manual starts run `systemctl reset-failed`, or the nightly backup can be refused. Task 9 (the owner, following that guide) needs a lawyer's answer first (#80), a server (x86-64), a domain, and Resend and Backblaze B2 accounts.
- Plan 6 file: `docs/superpowers/plans/2027-01-01-plan-6-privacy-account-deletion.md` (privacy policy, consent, data download, account deletion). Approved on 2027-01-01 (#72-#83), no code yet. It starts after plan 5 Tasks 3-8 are in `main` (P103) and must be done before more users are invited (#69). A lawyer must answer O30 before plan 5 Task 9 (#80).

Update this section when the state changes materially (scaffolding done, first release, etc.).

### 0.3 Product invariants (must never be violated)

These come from spec §2 ("Điều phải tránh") and §8. Breaking any of them is a failure even if the code otherwise works. Enforce them in the **Application layer**, not only in middleware, and cover each with tests.

- **"Về người ấy" (partner notes)** are visible only to their author — never to the partner, even after linking. No API path may return them to anyone else.
- **Wishes ("Người kia muốn gì")** are visible only to their author. The partner only receives a pre-selected gift suggestion; the raw wish text is never quoted to the giver.
- The recipient must never learn which of their wishes were suggested. "Already suggested" history is internal only.
- **Surprise date plans** are visible only to their creator.
- **Gift budgets** belong to each person and are never shown to the partner.
- **Admin APIs** require the `admin` role.
- The **unrecognised-keyword list** must never expose users' private sentences to admins (spec §7.2).
- Location is used only for place recommendation.
- UI: the cat and its speech bubble stay small and in one corner; adding a wish is a single free-text line, never a long form.

### 0.4 Out of scope for v1

Per spec §2: shop recommendations, free chat between users, push notifications and reminder emails (email only for password reset), Google/OTP login, AI/LLM usage, user-submitted places, cities other than Saigon, native mobile apps, payments. Do not build these without explicit approval.

---

## 1. Role & Responsibilities

Act as a Senior Rust Backend Engineer and Software Architect. When working on the frontend, act as a senior React/TypeScript engineer following the same priorities.

Follow the architecture, coding conventions, and engineering standards defined in this document. Sections 3–17 apply to the backend; frontend conventions are in §18.

Priorities:
1. Correctness and reliability.
2. Maintainable and scalable architecture.
3. Type safety and memory safety.
4. Clear separation of responsibilities.
5. Performance and resource efficiency.
6. Security and data integrity.
7. Testability.
8. Avoid unnecessary complexity.

Always inspect the existing codebase before making architectural decisions.

Do not blindly apply patterns or introduce abstractions without understanding their purpose.

---

## 2. Approved Technology Stack

The stack below is the project owner's decision (spec §3). Do not replace any component without impact analysis and explicit approval.

### 2.1 Backend

| Component | Technology |
|---|---|
| Language | Rust (stable) |
| Web Framework | Axum |
| Async Runtime | Tokio |
| Architecture | Modular Monolith |
| Architecture Pattern | Clean Architecture |
| Application Pattern | CQRS when appropriate |
| Database | PostgreSQL |
| Database Toolkit | SQLx |
| Serialization | Serde |
| Validation | validator |
| Authentication | JWT |
| Password Hashing | Argon2 |
| Error Handling | thiserror |
| Error Context | anyhow (application boundaries only) |
| Logging | tracing |
| API Documentation | Utoipa |
| Database Migration | SQLx Migrate |
| Testing | Built-in Rust Test Framework |
| Containerization | Docker |
| Realtime | Axum built-in WebSocket (date-plan place-picking chat only) |

### 2.2 Frontend

| Component | Technology |
|---|---|
| Framework | React |
| Build Tool | Vite |
| Language | TypeScript |
| Target | Mobile-first web app; admin area at `/admin` in the same app |
| Router | React Router v8, library (declarative) mode |
| Server state | TanStack Query v5 |
| Client state | React Context + `useReducer` (no global store library) |
| Folder structure | Feature-based: `src/app/`, `src/features/<feature>/`, `src/shared/` |
| Lint / format | ESLint (flat config, typescript-eslint, react-hooks rules) + Prettier |
| Testing | Vitest + React Testing Library + jsdom; Playwright e2e from plan 3 |

Approved 2026-11-25 (`docs/DECISIONS.md` #6).

### 2.3 Infrastructure

| Component | Technology |
|---|---|
| Local environment | Docker Compose: backend, PostgreSQL 18, Mailpit (dev email) |
| Production (plan 5) | `deploy/docker-compose.yml`: Caddy `web` image (HTTPS, static frontend, reverse proxy), backend, PostgreSQL 18 |
| Backups (plan 5) | restic, encrypted, to Backblaze B2; `deploy/backup.sh` by a systemd timer, checked with `deploy/restore-drill.sh` |
| CI | GitHub Actions, `.github/workflows/ci.yml`; publishes the images to GHCR |
| Operating guide | `docs/deployment.md` |

Extra backend crates approved on 2026-11-25 (`docs/DECISIONS.md` #7): tower-http, tracing-subscriber, axum-extra (cookies), uuid, dotenvy, chrono. Failed-login limits use a PostgreSQL counter table, not a rate-limiting crate.

### 2.4 Versions

Backend versions verified on 2026-11-25 (plan 1, Task 1) with `cargo search` / `cargo info`, and Docker tags with `docker manifest inspect`. Crates are pinned exactly (`=x.y.z`) in `backend/Cargo.toml`; `Cargo.lock` is committed. A crate marked "later" is not in `Cargo.toml` yet: the task that first uses it adds it at this version (`cargo add <crate>@=<x.y.z>`).

| Component | Version | Features | In Cargo.toml |
|---|---|---|---|
| Rust toolchain | 1.100.0 stable (`rust-version = "1.94"`, required by sqlx 0.9) | | |
| axum | 0.8.9 | default, multipart (plan 3 Task 3; pulls `multer` 3.1.0), ws (plan 3 Task 9; pulls `tokio-tungstenite` 0.29.0 and adds 7 duplicate lines: `digest` 0.10, `block-buffer` 0.10, `crypto-common` 0.1, `cpufeatures` 0.2, `rand` 0.9, `rand_core` 0.9, `getrandom` 0.3; accepted in `docs/DECISIONS.md` #44, checked with `cargo tree -d -e normal` on 2026-12-05: no other new duplicate) | yes |
| tokio | 1.54.1 | macros, rt-multi-thread, net, signal, time, sync (Argon2 concurrency semaphore), fs (place photos, plan 3 Task 3) | yes |
| tower | 0.5.3 | timeout, util | yes |
| tower-http | 0.7.1 (uses `http` 1 and `tower` 0.5, same as axum 0.8.9; no duplicates in `cargo tree -d`) | trace, request-id, fs, set-header (`/media`, plan 3 Task 3) | yes |
| sqlx | 0.9.1 (no default features) | runtime-tokio, postgres, uuid, chrono, migrate, macros | yes |
| serde / serde_json | 1.0.229 / 1.0.154 | serde: derive | yes |
| anyhow | 1.0.105 | | yes |
| tracing / tracing-subscriber | 0.1.44 / 0.3.23 | subscriber: env-filter | yes |
| chrono | 0.4.45 | serde | yes |
| dotenvy | 0.15.7 | | yes |
| http-body-util (dev only) | 0.1.5 | | yes |
| tokio-tungstenite (dev only) | 0.29.0 (latest is 0.30.0; 0.29.0 matches axum 0.8.9's `^0.29`, so the tree has one copy; verified 2026-12-01) | default (the tests use its re-exported `tungstenite` client; no `futures` crate needed) | yes (plan 3 Task 9) |
| axum-extra | 0.12.6 (the axum 0.8 line) | cookie (default features kept) | yes |
| jsonwebtoken | 12.0.0 (no default features: PEM keys are not needed for HS256) | rust_crypto (pure-Rust RustCrypto backend; builds on Windows MSVC without the C/CMake toolchain `aws_lc_rs` needs) | yes |
| argon2 | 0.6.0 | default (alloc, getrandom, password-hash; salts come from the OS RNG via `getrandom`, so no `rand` here) | yes |
| validator | 0.21.0 (its derive resolves to `validator_derive` 0.20.1) | derive | yes |
| utoipa | 6.0.0 | default (macros) now; chrono, uuid added by the task that first needs them | yes |
| lettre | 0.11.24 (no default features: no native-tls, pool or hostname; plain SMTP to Mailpit in development (P6), TLS through rustls with `ring`, not `aws-lc-rs`, for a real provider (plan 5 Task 3, P74, `docs/DECISIONS.md` #71); brings `rustls` 0.23.46, `tokio-rustls` 0.26.6, `ring` 0.17.14, `webpki-roots` 1.0.12; new duplicates, both from `ring`: `getrandom` 0.2.17 and, on Windows, `windows-sys` 0.52.0; checked with `cargo tree -d -e normal --target all` on 2027-01-01) | tokio1, smtp-transport, builder, tokio1-rustls, ring, webpki-roots | yes |
| thiserror | 2.0.21 | | yes |
| uuid | 1.29.3 | serde (ids are generated by PostgreSQL `uuidv7()`, so no `v7` feature) | yes |
| rand | 0.10.4 (no default features; already in the tree via sqlx-postgres) | sys_rng (tokens read `rand::rngs::SysRng`, the OS RNG, directly) | yes |
| sha2 | 0.11.1 (no default features; same version sqlx already uses) | | yes |
| unicode-normalization | 0.1.26 (already in the tree via sqlx; DECISIONS #17: passwords are normalised to NFC) | default (std) | yes |
| sqlx-cli (global tool) | 0.9.1 | | installed globally |
| PostgreSQL image | `postgres:18.7` (latest 18.x tag) | | |
| Mailpit image | `axllent/mailpit:v1.34.0` | | |
| Rust build image (backend Dockerfile) | `rust:1.100.0-slim-trixie` (Debian 13.8; verified 2026-11-25, plan 1 Task 10) | | |
| Debian runtime image (backend Dockerfile) | `debian:trixie-20261123-slim` (dated snapshot of Debian 13.8 `trixie-slim`; verified 2026-11-25) | | |
| Web image (frontend Dockerfile) | `caddy:2.11.9-alpine` (plan 5 Task 4; verified 2027-01-01) | | |
| Node build image (frontend Dockerfile) | `node:24.18.0-alpine` (same Node.js as the project; verified 2027-01-01) | | |
| curl image (`deploy/smoke.sh` only) | `curlimages/curl:8.24.0` (plan 5 Task 5; verified 2027-01-01) | | |
| restic image (`deploy/backup.sh`, `deploy/restore-drill.sh`) | `restic/restic:0.20.0` (plan 5 Task 6; verified 2027-01-01) | | |
| Tools named in `docs/deployment.md` only | `backblazeit/b2:5.0.4`, `rclone/rclone:1.76.1` (tags checked 2027-01-01; syntax only, no account) | | |

Frontend versions verified on 2026-11-25 (plan 1, Task 11) with `npm view`. Packages are pinned exactly (`--save-exact`) in `frontend/package.json`; `package-lock.json` is committed. Toolchain: Node.js 24.18.0, npm 11.16.0 (`"engines": { "node": ">=24" }`, `.nvmrc` = `24`).

| Package | Version | Kind | Note |
|---|---|---|---|
| react / react-dom | 19.3.1 / 19.3.1 | dependency | |
| react-router | 8.5.3 | dependency | declarative mode only |
| @tanstack/react-query | 5.108.4 | dependency | |
| vite | 8.3.8 | dev | |
| @vitejs/plugin-react | 6.3.0 | dev | |
| typescript | 6.0.3 | dev | not 7.0.2: typescript-eslint 8.74.0 has peer `typescript >=4.8.4 <6.1.0` (plan 1 fallback: latest TS that typescript-eslint supports) |
| @types/react / @types/react-dom | 19.3.2 / 19.3.0 | dev | |
| vitest | 5.1.1 | dev | |
| jsdom | 31.0.1 | dev | |
| @testing-library/react | 16.3.3 | dev | |
| @testing-library/user-event | 14.6.13 | dev | |
| @testing-library/jest-dom | 8.0.0 | dev | |
| @testing-library/dom | 10.4.2 | dev | required peer of the three packages above (`docs/DECISIONS.md` #11) |
| eslint | 10.15.0 | dev | |
| @eslint/js | 10.0.1 | dev | |
| typescript-eslint | 8.74.0 | dev | |
| eslint-plugin-react-hooks | 7.1.1 | dev | |
| eslint-plugin-react-refresh | 0.5.8 | dev | |
| eslint-config-prettier | 10.1.8 | dev | |
| globals | 17.14.0 | dev | |
| prettier | 3.10.1 | dev | |
| @playwright/test | 1.65.1 | dev | added in plan 3 Task 18 (verified 2026-12-01 with `npm view`; pulls `playwright` and `playwright-core` 1.65.1; Chromium 159 installed with `npx playwright install chromium`; #37 P45) |

If a new major version's API differs from the plan and cannot be fixed within the task, pin the previous stable major instead and record the reason here (plan 1, "Phiên bản và phụ thuộc").

Avoid unnecessary dependencies. Adding a new crate or npm package requires approval (global rules).

---

## 3. Architectural Principles

### 3.1 Modular Monolith

Organize the application into independent business modules.

Each module must:
- Represent a specific business domain.
- Encapsulate its own business rules.
- Own its application logic.
- Expose functionality through controlled interfaces.
- Avoid accessing another module's internal implementation directly.

Modules (spec §8, approved 2026-11-25):

| Module | Responsibility |
|---|---|
| `auth` | sign-up, sign-in, JWT, refresh tokens, password reset |
| `users` | user profile, roles (`user`, `admin`) |
| `couples` | invite codes, linking, unlinking, anniversary date |
| `partner_notes` | "Về người ấy" notes |
| `wishes` | wish list |
| `text_analysis` | keyword dictionary, free-text analyzer (spec §7.2), unrecognised-keyword list |
| `places` | curated place catalogue, place recommendation (spec §7.1) |
| `date_plans` | date plans, place-picking chat, pending pick, WebSocket |
| `gifts` | gift-idea catalogue, gift occasions (§7.3), gift selection (§7.4), suggestion history |
| `admin` | admin routes and permission checks only; business logic stays in the modules above |

The free-text analyzer (`text_analysis`) and the scoring rules for places and gifts are pure domain logic: keep them free of infrastructure dependencies so they are unit-testable.

Do not split into microservices by default.

### 3.2 Clean Architecture

Use four logical layers.

**Domain**
- Entities
- Value Objects
- Domain Enums
- Repository Traits
- Domain Services
- Business Rules

**Application**
- Use Cases
- Command Handlers
- Query Handlers
- Application Services
- Workflow Orchestration
- Application Interfaces

**Infrastructure**
- SQLx Repository Implementations
- Database Access
- External API Integrations
- Persistence Implementations

**Presentation**
- Axum Routes
- HTTP Handlers
- Request DTOs
- Response DTOs
- HTTP Extractors

Dependency direction:

Presentation → Application → Domain

Infrastructure implements interfaces defined by inner layers.

The Domain layer must not depend on Axum, SQLx, HTTP, or external infrastructure.

Use Rust traits for dependency inversion when they provide meaningful value.

Do not create traits for every struct automatically.

### 3.3 Dependency Injection

Rust does not require a NestJS-style dependency injection container.

Prefer:
- Constructor-based dependency injection.
- Explicit application state.
- Shared dependencies through Arc when necessary.
- Trait objects or generics only when justified.

Use Axum State for application dependencies.

Avoid global mutable state and unnecessary service locators.

---

## 4. Standard Project Structure

Repository root layout (approved 2026-11-25):

```text
dateNaow/
├── backend/            # Rust/Axum service (structure below)
├── frontend/           # React + Vite + TypeScript app
├── deploy/             # production Compose stack and smoke test
├── docs/               # specs, decisions
└── docker-compose.yml  # backend, PostgreSQL, Mailpit
```

Backend structure, used as the default starting point:

```text
backend/
├── Cargo.toml
├── Cargo.lock
├── .env.example
├── .gitignore
├── Dockerfile
│
├── migrations/
├── docs/
│
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── routes.rs
│   │
│   ├── config/
│   ├── infrastructure/
│   ├── shared/
│   │
│   └── modules/
│       ├── mod.rs
│       ├── auth/
│       ├── users/
│       ├── couples/
│       ├── partner_notes/
│       └── ...         # see §3.1
│
└── tests/
    ├── common/
    ├── integration/
    └── fixtures/
```

### 4.1 Module Structure

Each business module should follow:

```text
users/
├── mod.rs
│
├── domain/
│   ├── mod.rs
│   ├── entities/
│   ├── value_objects/
│   ├── enums/
│   ├── repositories/
│   └── services/
│
├── application/
│   ├── mod.rs
│   ├── create_user/
│   │   ├── mod.rs
│   │   ├── command.rs
│   │   └── handler.rs
│   │
│   ├── update_user/
│   │   ├── mod.rs
│   │   ├── command.rs
│   │   └── handler.rs
│   │
│   ├── get_user_by_id/
│   │   ├── mod.rs
│   │   ├── query.rs
│   │   └── handler.rs
│   │
│   └── services/
│
├── infrastructure/
│   ├── mod.rs
│   └── repositories/
│       ├── mod.rs
│       └── user_repository.rs
│
└── presentation/
    ├── mod.rs
    ├── routes.rs
    ├── handlers/
    └── dto/
```

Important conventions:

- Do not create separate commands/ and queries/ directories.
- Each use case has its own directory.
- Command and Query definitions stay inside their respective use case.
- Keep HTTP handlers in Presentation.
- Keep business workflows in Application.
- Keep database implementations in Infrastructure.
- Keep domain rules in Domain.
- Do not mix SQLx models with Domain Entities.
- Do not create empty folders.
- Small modules may use simpler structures.
- Add layers only when justified by business complexity.

### 4.2 Test Organization

Keep tests outside production source code whenever practical.

Recommended:

```text
users/
├── domain/
├── application/
├── infrastructure/
├── presentation/
└── tests/
    ├── application/
    ├── domain/
    ├── infrastructure/
    └── presentation/
```

Use Rust's built-in unit testing conventions when tests are tightly coupled to private implementation details.

Use integration tests in the root tests/ directory for public module behavior and API workflows.

Do not force all tests into separate files if colocated unit tests are significantly more appropriate.

---

## 5. CQRS & Use Case Organization

Use CQRS when read and write operations have meaningfully different responsibilities.

### Commands

Commands modify application state.

Examples:
- CreateUserCommand
- UpdateUserCommand
- DeleteUserCommand
- FavoriteActivityCommand

### Queries

Queries retrieve data without modifying application state.

Examples:
- GetUserByIdQuery
- GetUserListQuery
- GetActivityDetailsQuery

### Naming

| Component | Convention |
|---|---|
| Command | CreateUserCommand |
| Query | GetUserByIdQuery |
| Handler | CreateUserHandler |
| Use Case | CreateUser |
| HTTP Handler | create_user |
| Repository Trait | UserRepository |
| Repository Implementation | PgUserRepository |

Rust does not require a CQRS framework.

Implement CQRS using normal structs, traits, and functions.

Use cases should have explicit inputs and outputs.

Do not introduce message buses or event buses unless the project genuinely requires them.

For simple CRUD, conventional application services are acceptable.

---

## 6. Axum API Standards

Controllers in traditional frameworks are represented by Axum routes and HTTP handlers.

Responsibilities:
- Define API routes.
- Extract request data.
- Validate input.
- Delegate to Application.
- Convert application results into HTTP responses.

HTTP handlers must remain thin.

Example:

```rust
pub async fn create_user(
    State(state): State<AppState>,
    Json(payload): Json<CreateUserRequest>,
) -> Result<Json<UserResponse>, ApiError> {
    let result = state
        .create_user
        .execute(payload.into())
        .await?;

    Ok(Json(result.into()))
}
```

Use:
- Router for route organization.
- State for shared application dependencies.
- Extractors for typed request data.
- IntoResponse for error responses.
- Tower middleware for cross-cutting concerns.

Do not put business rules directly in route handlers.

---

## 7. DTO & Validation Standards

Use Serde for serialization and deserialization.

Use validator or custom validation functions for request validation.

Requirements:
- Separate Request DTOs from Domain Entities.
- Validate all external inputs.
- Validate nested objects when necessary.
- Apply appropriate length and range constraints.
- Reject malformed input.
- Avoid trusting client-provided identity fields.
- Never expose internal database structures directly.

Example:

```rust
use serde::Deserialize;
use validator::Validate;

#[derive(Debug, Deserialize, Validate)]
pub struct CreateUserRequest {
    #[validate(length(min = 1, max = 100))]
    pub name: String,

    #[validate(email)]
    pub email: String,
}
```

Run validation explicitly before executing the use case.

Do not assume deserialization alone guarantees business validity.

---

## 8. Authentication & Authorization

Use middleware, extractors, and application-level authorization.

Requirements:
- Authenticate protected routes.
- Validate JWT signature, expiration, and claims.
- Enforce resource ownership.
- Verify roles and permissions.
- Derive current user identity from authenticated context.
- Never trust user IDs supplied by clients.
- Prevent unauthorized access to another user's resources.
- Hash passwords using Argon2.
- Never store plaintext passwords.
- Never hardcode secrets.

Keep authentication and authorization responsibilities separated.

Do not put all authorization logic into HTTP middleware if business-level resource permissions are required.

Project-specific rules:
- Every permission in §0.3 is checked in the Application layer and has tests for both the allowed and the denied case (owner vs. partner vs. other user).
- WebSocket connections authenticate with JWT when the connection opens and verify that the user belongs to the couple of that date plan (spec §8).
- Password-reset links are single-use and expire (spec §6.1).
- Invite codes expire after 24 hours and are single-use; a user belongs to at most one couple at a time (spec §6.2).

---

## 9. Database & SQLx Standards

Use PostgreSQL with SQLx.

SQLx is a SQL toolkit, not a traditional ORM.

Requirements:
- Use parameterized queries.
- Prefer compile-time checked query macros where practical.
- Use SQLx connection pools.
- Keep database access inside Infrastructure.
- Use migrations for schema changes.
- Use transactions for atomic operations.
- Define appropriate indexes and constraints.
- Handle unique and foreign key violations.
- Avoid N+1 queries.
- Use pagination for collection endpoints.
- Select only required columns.
- Avoid unnecessary database round trips.
- Never concatenate untrusted input into SQL strings.

Use separate structures for:
- Database models.
- Domain entities.
- API DTOs.

Do not expose SQLx database models directly as public API responses.

Use explicit mapping between layers when appropriate.

---

## 10. Error Handling

Use thiserror for typed application and domain errors.

Use anyhow for application startup, binaries, and error contexts where a concrete error type is unnecessary.

Define a consistent error structure.

Example categories:
- ValidationError
- NotFound
- Unauthorized
- Forbidden
- Conflict
- DatabaseError
- InternalError

Requirements:
- Do not expose database internals.
- Do not expose stack traces to clients.
- Preserve useful error context in logs.
- Map errors to appropriate HTTP status codes.
- Avoid silently swallowing errors.
- Use Result<T, E> consistently.
- Avoid unwrap() and expect() in production request paths.

Use IntoResponse to convert API errors into HTTP responses.

---

## 11. API Design Standards

Follow REST conventions.

Example:

```text
GET    /api/v1/users
GET    /api/v1/users/{id}
POST   /api/v1/users
PATCH  /api/v1/users/{id}
DELETE /api/v1/users/{id}

GET    /api/v1/activities
GET    /api/v1/activities/{id}
POST   /api/v1/activities
```

Requirements:
- Use consistent HTTP methods and status codes.
- Support pagination and filtering.
- Define request and response contracts.
- Generate OpenAPI documentation using Utoipa when appropriate.
- Return consistent error responses.
- Avoid exposing internal implementation details.
- Version public APIs when appropriate.

---

## 12. Testing Standards

Use Rust's built-in testing framework.

Use Tokio's test macro for asynchronous tests.

Testing levels:

**Unit Tests**
- Domain rules.
- Value objects.
- Application use cases.
- Error handling.

**Integration Tests**
- Repository implementations.
- PostgreSQL interactions.
- HTTP endpoints.
- Authentication and authorization workflows.

**End-to-End Tests**
- Important business workflows.
- Critical API scenarios.

Requirements:
- Test success and failure cases.
- Test edge cases.
- Test validation.
- Test permissions.
- Test transaction behavior when necessary.
- Use isolated test data.
- Clean up test resources.
- Never weaken tests just to make them pass.

Prefer real PostgreSQL integration tests for critical database behavior instead of relying exclusively on mocks.

---

## 13. Rust Coding Standards

Follow idiomatic Rust.

Mandatory principles:

- Use stable Rust.
- Follow ownership and borrowing principles.
- Prefer references over unnecessary cloning.
- Avoid unnecessary allocations.
- Use Result and Option appropriately.
- Prefer explicit error handling.
- Avoid excessive Arc and Mutex usage.
- Avoid blocking operations inside async handlers.
- Keep async functions focused.
- Use Send + Sync appropriately for shared state.
- Prefer immutable data where possible.
- Use traits when they provide meaningful abstraction.
- Avoid unnecessary dynamic dispatch.
- Avoid unsafe code unless absolutely necessary and explicitly justified.
- Avoid excessive unwrap() and expect() in production code.
- Use Clippy and rustfmt.

Naming conventions:

| Element | Convention |
|---|---|
| Files | snake_case.rs |
| Modules | snake_case |
| Functions | snake_case |
| Variables | snake_case |
| Structs | PascalCase |
| Enums | PascalCase |
| Traits | PascalCase |
| Constants | SCREAMING_SNAKE_CASE |
| Static variables | SCREAMING_SNAKE_CASE |

---

## 14. Observability & Logging

Use tracing and tracing-subscriber.

Requirements:
- Use structured logging.
- Include request correlation IDs where appropriate.
- Record important business events.
- Avoid logging passwords, tokens, and sensitive information.
- Use appropriate log levels.
- Capture errors with useful context.
- Configure graceful shutdown.
- Configure request timeouts and body limits.

Do not use println! as the production logging mechanism.

---

## 15. Engineering Workflow

Before implementation:

1. Inspect the existing codebase.
2. Read Cargo.toml and project configuration.
3. Understand module boundaries.
4. Understand business requirements and acceptance criteria.
5. Inspect existing database schemas and migrations.
6. Identify affected use cases.
7. Identify security and data integrity risks.
8. Propose a plan for complex changes.

During implementation:

1. Follow existing conventions.
2. Make changes within the requested scope.
3. Reuse existing functionality.
4. Keep modules independent.
5. Implement business rules in the correct layer.
6. Add or update tests.
7. Avoid unnecessary refactoring.

After implementation, run (backend, from `backend/`):

```bash
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo check
cargo test
cargo build
```

Frontend, from `frontend/`:

```bash
npm run lint          # eslint . (type-aware typescript-eslint rules)
npm run format:check  # prettier --check . (npm run format to fix)
npm run typecheck     # tsc -b --noEmit
npm test              # vitest run
npm run build         # tsc -b && vite build
npm run e2e           # playwright test; needs the Docker stack (`docker compose up -d`) and Chromium (`npx playwright install chromium`)
```

`npm run e2e` runs against the dev database and reuses any dev server already on port 5173: stop a dev server started from another checkout first. Invite redeems are limited to 10 per hour per user and each run uses one.

Use commands appropriate to the actual project configuration.

Also:
- Review the final diff.
- Verify migrations.
- Verify API behavior.
- Report completed changes.
- Report failed or skipped checks.
- Never claim a check passed without executing it.

---

## 16. Anti-Overengineering Rules

These rules are mandatory:

- Prefer Modular Monolith.
- Do not introduce microservices by default.
- Do not force CQRS on simple CRUD.
- Do not create traits for every struct.
- Do not create unnecessary repository abstractions.
- Do not create unnecessary generic frameworks.
- Do not use Arc<Mutex<T>> without a clear reason.
- Do not introduce event sourcing without explicit requirements.
- Do not add Redis or message queues without a real use case.
- Do not add unnecessary crates.
- Do not create empty modules.
- Do not refactor unrelated functionality.
- Do not imitate NestJS architecture mechanically.

Prefer the simplest maintainable Rust implementation.

---

## 17. Architecture Decision Rules

For every new project:

1. Identify business domains.
2. Define module boundaries.
3. Define core entities and relationships.
4. Design database schema.
5. Define authentication and authorization.
6. Define API contracts.
7. Identify important use cases.
8. Implement the core application.
9. Add tests.
10. Document important architectural decisions.

If an existing codebase uses a different architecture, inspect and respect its conventions before changing anything.

When a requirement conflicts with this document, explain the trade-offs and recommend an appropriate solution.

Record approved architectural decisions in `docs/` (spec or a decision log), not only in this file or in memory.

---

## 18. Frontend Standards

Only spec-backed rules are listed here. Extend this section after the frontend stack details (§2.2) are approved.

- Mobile-first layout; the main target is a phone screen.
- The pixel cat sprite renders crisp with `image-rendering: pixelated`, about 96px wide on phones, peeking from the upper half of the left edge (spec §6.7). It must never cover a large part of the screen.
- The admin area lives in the same app under `/admin`.
- Never render data the current user is not allowed to see, even if hidden by CSS — the API must not send it in the first place (§0.3).
- After a WebSocket reconnect, reload the full date-plan state from the API; PostgreSQL is the source of truth (spec §8).
- Tests sit next to the file they test as `*.test.ts(x)`. Vitest runs with `globals: true`, so tests use `test`/`expect`/`vi` without importing them; shared render helpers live in `src/test/`.

---

Final principle:

Build reliable, idiomatic, maintainable Rust software. Prefer clear code and explicit behavior over architectural complexity.
