// Runs once before the end-to-end suite, against the shared Docker dev stack
// (`docker compose up -d`): makes sure the fixed accounts, catalogue places
// and gift ideas exist, that nobody is linked and that no wish, partner
// birthday or note question is left, so every run starts the same way.
import { request, type APIRequestContext } from '@playwright/test';
import { execFile } from 'node:child_process';
import { writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { ADMIN, ALL_ACCOUNTS, AN, BINH, CHI, type Account } from './accounts';
import {
  API_URL,
  apiAs,
  DISTRICT_3,
  E2E_PLACES,
  expectOk,
  settleNotePrompts,
} from './helpers';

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

/** What `POST /admin/gift-ideas` takes. */
interface GiftIdeaInput {
  name: string;
  gift_type: string | null;
  price_min_vnd: number;
  price_max_vnd: number;
  tags: string[];
  occasions: string[];
}

/**
 * Both fit the 400k gift budget of `gifts.spec.ts`, so a suggestion exists
 * even in a database without the sample ideas. Nothing here may be about
 * "nến thơm": that spec looks for traces of a wish for it.
 */
const GIFT_IDEAS: readonly GiftIdeaInput[] = [
  {
    name: 'E2E Khung ảnh',
    gift_type: null,
    price_min_vnd: 150_000,
    price_max_vnd: 350_000,
    tags: [],
    occasions: [],
  },
  {
    name: 'E2E Hộp nhạc',
    gift_type: null,
    price_min_vnd: 200_000,
    price_max_vnd: 400_000,
    tags: [],
    occasions: [],
  },
];

/** The fields read from a row of either admin catalogue. */
interface CatalogueRow {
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

/**
 * Ends the account's couple, if any, cancels its upcoming plans, and removes
 * what a gift suggestion or a reminder of an earlier run was made from.
 */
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
    const wishes = await api.get('wishes');
    expectOk(`GET /wishes as ${account.email}`, wishes);
    for (const wish of ((await wishes.json()) as { wishes: { id: string }[] })
      .wishes) {
      expectOk(
        `delete a wish of ${account.email}`,
        await api.delete(`wishes/${wish.id}`),
      );
    }
    expectOk(
      `clear the partner birthday of ${account.email}`,
      await api.delete('partner-notes/birthday'),
    );
    // Last: the unlinking above asks one.
    await settleNotePrompts(api);
  } finally {
    await api.dispose();
  }
}

/**
 * Finds each e2e row of an admin catalogue by name; creates or unhides it
 * when needed. Returns their ids in the order of `rows`.
 */
async function ensureCatalogue(
  admin: APIRequestContext,
  path: 'admin/places' | 'admin/gift-ideas',
  rows: readonly (PlaceInput | GiftIdeaInput)[],
): Promise<string[]> {
  const found = await admin.get(path, { params: { q: 'E2E', per_page: 100 } });
  expectOk(`GET /${path}`, found);
  const { items } = (await found.json()) as { items: CatalogueRow[] };
  const ids: string[] = [];
  for (const row of rows) {
    const existing = items.find((item) => item.name === row.name);
    if (existing === undefined) {
      const created = await admin.post(path, { data: row });
      expectOk(`create ${row.name}`, created);
      ids.push(((await created.json()) as CatalogueRow).id);
      continue;
    }
    if (existing.hidden) {
      expectOk(
        `unhide ${row.name}`,
        await admin.post(`${path}/${existing.id}/unhide`),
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
    await ensureCatalogue(admin, 'admin/gift-ideas', GIFT_IDEAS);
    const ids = await ensureCatalogue(admin, 'admin/places', PLACES);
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
