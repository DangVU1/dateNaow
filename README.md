# dateNaow

Mobile-first web app for couples in Saigon: where to go on a date and what to gift.
Backend: Rust (Axum, SQLx, PostgreSQL 18). Frontend: React + Vite + TypeScript.
Product spec: `docs/superpowers/specs/2026-11-23-datenaow-design.md`.
Engineering conventions and pinned versions: `.claude/CLAUDE.md`.

## Prerequisites

- Docker with Docker Compose v2
- Node.js 24 and npm 11 (see `frontend/.nvmrc`)
- Rust stable ≥ 1.94 and `sqlx-cli` 0.9.1, only for running the backend outside Docker or regenerating `backend/.sqlx`

## Run locally

```sh
cp backend/.env.example backend/.env        # dev-only values; never commit .env
docker compose up --build -d                # backend :8080, PostgreSQL :5432, Mailpit :8025
cd frontend
npm ci
npm run dev                                 # http://localhost:5173, proxies /api and /media to :8080
```

- Already have a `backend/.env` from before plan 2? Add the new required variable
  `KEYWORD_USER_SECRET` (copy its line from `backend/.env.example`); the backend does not
  start without it. To rotate it later, run `TRUNCATE unrecognized_keywords CASCADE;` in the
  same deploy, or old and new keys add up and one person counts twice.
- Plan 3 adds only optional variables, so an existing `backend/.env` needs nothing new (the
  commented lines in `backend/.env.example` show the defaults):

  | Variable | Default | What it sets |
  |---|---|---|
  | `UPLOAD_DIR` | `./uploads` (`/app/uploads` in Docker) | Where place photos are stored; served at `/media/places/…` |
  | `PLACE_WEIGHT_RATING`, `_TAGS`, `_DISTANCE`, `_PRICE`, `_DISLIKE` | 4, 3, 2, 1, 3 | Weights of the place suggestion score, each 0-100 |
  | `WS_AUTH_TIMEOUT_SECS` | 5 | Seconds a date-plan WebSocket may wait before its `auth` message |

  In Docker the photos live in the `uploads` volume, so they survive `docker compose down`
  (`docker compose down -v` deletes them together with the database).
- Password-reset emails arrive in Mailpit: http://localhost:8025
- API description: http://127.0.0.1:8080/api/v1/openapi.json
- Make a user an admin (PostgreSQL must be up; run from `backend/`):
  `cargo run --bin make_admin -- <email>`, then sign out and in again.

Pages (open http://localhost:5173 and sign in):

| Page | What it does |
|---|---|
| `/couple` | Invite code and link, linking, anniversary date, your nickname for the partner, unlinking |
| `/link?code=…` | Invite link; signing in keeps the code, and nothing links until "Liên kết" is pressed |
| `/partner-notes` | "Về người ấy": private notes and the partner's birthday (only the author sees them) |
| `/wishes` | One-line wishes (only the author sees them) |
| `/date-plans` | Your date plans, upcoming and past |
| `/date-plans/new` | New date plan: together (both pick the place) or surprise (only you see it) |
| `/date-plans/:id` | One date plan: place suggestions, the place-picking chat (live over WebSocket), your own gift budget |
| `/admin/keywords` | Admin only: keyword dictionary (filter, search, add, edit, delete) |
| `/admin/unrecognized-keywords` | Admin only: phrases written by at least 3 users that the dictionary does not know |
| `/admin/places` | Admin only: place catalogue (search, hide, unhide; places are never deleted) |
| `/admin/places/new`, `/admin/places/:id` | Admin only: add or edit a place, its opening hours and photo |

The placeholder cat on the home page asks about refreshing or updating notes after an
unlink or a new link.

### Sample places

The catalogue starts empty. For manual testing, load 12 made-up places (marked "(mẫu)", in
Quận 1, Quận 3, Bình Thạnh and Phú Nhuận) from `backend/seeds/dev_places.sql`. Dev databases
only, never production; nothing loads it automatically. With the stack running, from the
repository root:

```sh
# bash, zsh, cmd
docker compose exec -T postgres psql -U datenaow -d datenaow -v ON_ERROR_STOP=1 < backend/seeds/dev_places.sql

# PowerShell or cmd (Windows PowerShell re-encodes piped text and breaks the Vietnamese).
# In Git Bash use the line above, or prefix these two with MSYS_NO_PATHCONV=1:
# Git Bash rewrites /tmp/... into a Windows path.
docker compose cp backend/seeds/dev_places.sql postgres:/tmp/dev_places.sql
docker compose exec -T postgres psql -U datenaow -d datenaow -v ON_ERROR_STOP=1 -f /tmp/dev_places.sql
```

Loading it again changes nothing: existing places, and an admin's edits to them, are kept.
Hide a sample place in `/admin/places` to take it out of suggestions.

### Testing on a phone

The dev server listens on `localhost` only, so a phone cannot open `http://<LAN IP>:5173`
unless you start it with `npm run dev -- --host`. Even then it half works: browsers allow geolocation only on
`https://` or `localhost`, so "Dùng vị trí hiện tại" fails and you pick a district instead;
and the backend refuses the date-plan WebSocket because the page origin is not `APP_BASE_URL`,
so pages do not update by themselves. Use USB port forwarding instead (Chrome on Android:
`chrome://inspect` → Port forwarding → `5173` to `localhost:5173`, then open
`http://localhost:5173` on the phone). An HTTPS tunnel to port 5173 also works, but then
`APP_BASE_URL` in `backend/.env` must be the tunnel's origin (apply it with
`docker compose up -d backend`; `docker compose restart` does not reread `.env`) and Vite must allow its host
name (`server.allowedHosts`).

Docker Compose is for local development only. Behind its published port every client
appears to the backend with the same IP, so the per-IP limits are shared and the
per-(email, IP) limits act like per-email limits (one person can lock out another); a real
deployment needs a reverse proxy that appends the client address and `TRUST_PROXY=true`.
That proxy serves the frontend and forwards both `/api` (with WebSocket upgrade, for
`/api/v1/date-plans/{id}/ws`) and `/media` (place photos) to the backend, as the Vite dev
server does in `frontend/vite.config.ts`.

To run the backend with `cargo run` instead of Docker, start only the services it needs
(`docker compose up -d postgres mailpit`), then `cd backend && cargo run`.

## Checks

Backend, from `backend/` (PostgreSQL must be running for the tests):

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
cargo build
cargo sqlx prepare --check -- --all-targets   # offline query data used by the Docker build
```

Frontend, from `frontend/`:

```sh
npm run lint
npm run format:check
npm run typecheck
npm test
npm run build
```

End-to-end tests (Playwright, Chromium with a Pixel 7 viewport) run against the Docker dev
stack and its database:

```sh
docker compose up --build -d                  # from the repository root
cd backend && cargo build --bin make_admin    # the setup grants admin with it
cd ../frontend
npm ci
npx playwright install chromium               # once; a few hundred MB
npm run e2e                                   # starts `npm run dev` if nothing is on :5173
```

- Playwright reuses any server already on port 5173, even a dev server started from another
  checkout or worktree, and the backend on 8080 is whatever the running stack was built
  from. Stop other dev servers and rebuild the stack from the checkout under test. The port
  cannot move: `http://localhost:5173` is the WebSocket origin in `APP_BASE_URL`.
- The tests use fixed accounts `e2e-*@example.test` that stay in the dev database (the
  setup signs them in, or signs them up on the first run, and unlinks them).
- Each run links two of them once, and redeeming an invite is limited to 10 per user per
  hour: the 11th run within an hour fails with "hit the invite redeem limit (10 per hour)".
  Wait and run again.
- The setup creates (or unhides) three places, `E2E Cà phê`, `E2E Quán ăn` and
  `E2E Rooftop`, next to the Quận 3 centre. They stay in the dev catalogue and top the
  suggestions there; hide them in `/admin/places` for manual testing (the next e2e run
  unhides them).

## Third-party data

The backend embeds the SecLists `10k-most-common.txt` password list (MIT licence,
Copyright (c) 2018 Daniel Miessler) to reject common passwords; see
`backend/src/modules/auth/domain/value_objects/common_passwords/SECLISTS_LICENSE`.
