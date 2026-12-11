// Runs once before the end-to-end suite, against the shared Docker dev stack
// (`docker compose up -d`): makes sure the fixed accounts and catalogue
// places exist and that nobody is linked, so every spec starts the same way.
import { request, type APIRequestContext } from '@playwright/test';
import { execFile } from 'node:child_process';
import { writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { ADMIN, ALL_ACCOUNTS, AN, BINH, CHI, type Account } from './accounts';
import { API_URL, apiAs, DISTRICT_3, E2E_PLACES } from './helpers';

const BACKEND_DOWN =
  'Backend không chạy ở http://localhost:8080. Chạy `docker compose up -d` trước.';

/** What `POST /admin/places` takes; no opening hours: always open. */
interface PlaceInput {
  name: string;
  address: string;
  district: string;
  lat: number;
  lng: number;
  price_min_vnd: number;
  price_max_vnd: number;
  rating: number;
  category: 'food' | 'cafe' | 'bar' | 'activity' | 'other';
  tags: string[];
}

/**
 * Next to the Quận 3 centre, rated 4.0★ or more, and `price_min × 2` fits
 * the 500k outing budget the specs use, so they are suggested there.
 * `min + max` = 500k gives them the best price score as well.
 */
const PLACES: readonly PlaceInput[] = [
  {
    name: E2E_PLACES.cafe,
    address: '1 Đường E2E, Phường Võ Thị Sáu',
    district: 'Quận 3',
    lat: DISTRICT_3.latitude + 0.0005,
    lng: DISTRICT_3.longitude,
    price_min_vnd: 100_000,
    price_max_vnd: 400_000,
    rating: 5.0,
    category: 'cafe',
    tags: ['yên tĩnh'],
  },
  {
    name: E2E_PLACES.food,
    address: '2 Đường E2E, Phường Võ Thị Sáu',
    district: 'Quận 3',
    lat: DISTRICT_3.latitude,
    lng: DISTRICT_3.longitude + 0.0005,
    price_min_vnd: 100_000,
    price_max_vnd: 400_000,
    rating: 4.9,
    category: 'food',
    tags: ['lãng mạn'],
  },
  {
    name: E2E_PLACES.rooftop,
    address: '3 Đường E2E, Phường Võ Thị Sáu',
    district: 'Quận 3',
    lat: DISTRICT_3.latitude - 0.0005,
    lng: DISTRICT_3.longitude,
    price_min_vnd: 100_000,
    price_max_vnd: 400_000,
    rating: 4.8,
    category: 'bar',
    tags: ['lãng mạn', 'yên tĩnh'],
  },
];

interface AdminPlace {
  id: string;
  name: string;
  hidden: boolean;
}

async function checkBackend(): Promise<void> {
  const api = await request.newContext({ baseURL: API_URL });
  try {
    const health = await api.get('health', { timeout: 5_000 });
    if (!health.ok()) throw new Error(BACKEND_DOWN);
  } catch {
    throw new Error(BACKEND_DOWN);
  } finally {
    await api.dispose();
  }
}

/**
 * Signs in; registers the account only when it does not exist yet, so only
 * the very first run counts against the 10 sign-ups per IP per hour.
 */
async function ensureAccount(account: Account): Promise<void> {
  const api = await request.newContext({ baseURL: API_URL });
  try {
    const login = await api.post('auth/login', { data: account });
    if (login.ok()) return;
    if (login.status() !== 401) {
      throw new Error(
        `Sign-in of ${account.email}: HTTP ${String(login.status())}`,
      );
    }
    const register = await api.post('auth/register', { data: account });
    if (!register.ok()) {
      throw new Error(
        `Sign-up of ${account.email}: HTTP ${String(register.status())}` +
          (register.status() === 409
            ? ' (the account exists with another password)'
            : ''),
      );
    }
  } finally {
    await api.dispose();
  }
}

/**
 * Grants `admin` with the prebuilt `make_admin`. It runs in `backend/`, so
 * it reads `backend/.env` itself (DATABASE_URL and the rest of its config);
 * nothing of that file passes through here. dotenvy never overrides a
 * variable that is already set, so the shell's own `DATABASE_URL` (one set
 * for `sqlx`, say) is dropped: the role always changes in the dev database
 * the backend uses.
 */
function makeAdmin(email: string): Promise<void> {
  const backend = fileURLToPath(new URL('../../backend/', import.meta.url));
  const binary = `${backend}target/debug/make_admin${process.platform === 'win32' ? '.exe' : ''}`;
  return new Promise((resolve, reject) => {
    execFile(
      binary,
      [email],
      {
        cwd: backend,
        env: withoutDatabaseUrl(),
        timeout: 30_000,
        windowsHide: true,
      },
      (error, _stdout, stderr) => {
        if (error === null) {
          resolve();
          return;
        }
        reject(
          new Error(
            `make_admin failed (build it once with \`cargo build --bin make_admin\` in backend/): ${error.message} ${stderr}`,
          ),
        );
      },
    );
  });
}

/** This process's environment minus `DATABASE_URL` (any case: Windows). */
function withoutDatabaseUrl(): Record<string, string | undefined> {
  return Object.fromEntries(
    Object.entries(process.env).filter(
      ([name]) => name.toUpperCase() !== 'DATABASE_URL',
    ),
  );
}

function expectOk(
  what: string,
  response: { ok(): boolean; status(): number },
): void {
  if (!response.ok()) {
    throw new Error(`${what}: HTTP ${String(response.status())}`);
  }
}

/** Ends the account's couple, if any, and cancels its upcoming plans. */
async function resetAccount(account: Account): Promise<void> {
  const api = await apiAs(account);
  try {
    const couple = await api.get('couple');
    expectOk(`GET /couple as ${account.email}`, couple);
    if (((await couple.json()) as { status: string }).status === 'linked') {
      // Also cancels the couple's upcoming plans (plan 3 Task 8).
      expectOk(`unlink ${account.email}`, await api.delete('couple'));
    }
    // Surprise plans made while single stay upcoming otherwise.
    const plans = await api.get('date-plans', {
      params: { scope: 'upcoming', per_page: 100 },
    });
    expectOk(`GET /date-plans as ${account.email}`, plans);
    const { items } = (await plans.json()) as { items: { id: string }[] };
    for (const plan of items) {
      expectOk(
        `cancel a plan of ${account.email}`,
        await api.delete(`date-plans/${plan.id}`),
      );
    }
  } finally {
    await api.dispose();
  }
}

/** Finds each e2e place by name; creates or unhides it when needed. */
async function ensurePlaces(admin: APIRequestContext): Promise<string[]> {
  const found = await admin.get('admin/places', {
    params: { q: 'E2E', per_page: 100 },
  });
  expectOk('GET /admin/places', found);
  const { items } = (await found.json()) as { items: AdminPlace[] };
  const ids: string[] = [];
  for (const place of PLACES) {
    const existing = items.find((item) => item.name === place.name);
    if (existing === undefined) {
      const created = await admin.post('admin/places', { data: place });
      expectOk(`create ${place.name}`, created);
      ids.push(((await created.json()) as AdminPlace).id);
      continue;
    }
    if (existing.hidden) {
      expectOk(
        `unhide ${place.name}`,
        await admin.post(`admin/places/${existing.id}/unhide`),
      );
    }
    ids.push(existing.id);
  }
  return ids;
}

export default async function globalSetup(): Promise<void> {
  await checkBackend();
  for (const account of ALL_ACCOUNTS) await ensureAccount(account);
  await makeAdmin(ADMIN.email);
  for (const account of [AN, BINH, CHI]) await resetAccount(account);

  const admin = await apiAs(ADMIN);
  try {
    const ids = await ensurePlaces(admin);
    const state = Object.fromEntries(
      PLACES.map((place, index) => [place.name, ids[index]]),
    );
    await writeFile(
      fileURLToPath(new URL('./.state.json', import.meta.url)),
      `${JSON.stringify({ places: state }, null, 2)}\n`,
      'utf8',
    );
  } finally {
    await admin.dispose();
  }
}
