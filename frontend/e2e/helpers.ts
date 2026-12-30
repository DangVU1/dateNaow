import {
  devices,
  expect,
  request,
  type APIRequestContext,
  type Browser,
  type BrowserContext,
  type Page,
  type Request,
  type Response,
} from '@playwright/test';
import type { Account } from './accounts';

/** The Vite dev server (its proxy sends `/api` on to the backend). */
export const BASE_URL = 'http://localhost:5173';

/** The phone every context emulates: 412×839, touch, Chrome on Android. */
export const PHONE = devices['Pixel 7'];

/** The backend, reached directly (not through the Vite proxy). */
export const API_URL = 'http://localhost:8080/api/v1/';

/** The catalogue places `global-setup.ts` keeps in the dev database. */
export const E2E_PLACES = {
  cafe: 'E2E Cà phê',
  food: 'E2E Quán ăn',
  rooftop: 'E2E Rooftop',
} as const;

/** The Quận 3 centre of the server's area list (plan 3, appendix A). */
export const DISTRICT_3 = { latitude: 10.784, longitude: 106.684 } as const;

/**
 * A phone of its own: separate cookies, storage and permissions. A context
 * made with `browser.newContext` does not get the config's `use` options,
 * so the device and `baseURL` are given here. The position may be used
 * only when `geolocation` is given.
 */
export async function newPhone(
  browser: Browser,
  options: { geolocation?: { latitude: number; longitude: number } } = {},
): Promise<{ context: BrowserContext; page: Page }> {
  const context = await browser.newContext({
    ...PHONE,
    baseURL: BASE_URL,
    ...(options.geolocation === undefined
      ? {}
      : { permissions: ['geolocation'], geolocation: options.geolocation }),
  });
  const page = await context.newPage();
  return { context, page };
}

/** Signs in through the sign-in page and waits for the home page. */
export async function signIn(page: Page, account: Account): Promise<void> {
  await page.goto('/sign-in');
  await page.getByLabel('Email').fill(account.email);
  await page.getByLabel('Mật khẩu').fill(account.password);
  await page.getByRole('button', { name: 'Đăng nhập' }).click();
  await expect(
    page.getByRole('heading', { name: `Xin chào, ${account.email}` }),
  ).toBeVisible();
}

/**
 * Links the two signed-in users through the app: A creates an invite code
 * on `/couple`, B redeems it on `/link?code=…`. Both must be single.
 */
export async function linkCouple(
  pageA: Page,
  accountA: Account,
  pageB: Page,
  accountB: Account,
): Promise<void> {
  await pageA.goto('/couple');
  // The code is read from the answer: an older open code may still be on
  // the page until the new one replaces it.
  const created = pageA.waitForResponse((r) =>
    isApiCall(r, 'POST', '/couple/invites'),
  );
  await pageA.getByRole('button', { name: 'Tạo mã mời' }).click();
  const { code } = (await (await created).json()) as { code: string };
  await expect(pageA.getByText(code, { exact: true })).toBeVisible();

  await pageB.goto(`/link?code=${encodeURIComponent(code)}`);
  const redeemed = pageB.waitForResponse((r) =>
    isApiCall(r, 'POST', '/couple/redeem'),
  );
  await pageB.getByRole('button', { name: 'Liên kết', exact: true }).click();
  const status = (await redeemed).status();
  if (status === 429) {
    throw new Error(
      `${accountB.email} hit the invite redeem limit (10 per hour); wait before running the suite again`,
    );
  }
  expect(status).toBe(201);
  await expect(
    pageB.getByText(`Bạn đang liên kết với ${accountA.email}`),
  ).toBeVisible();

  await pageA.reload();
  await expect(
    pageA.getByText(`Bạn đang liên kết với ${accountB.email}`),
  ).toBeVisible();
}

/**
 * Links A and B through the app unless they already are (a spec that ran
 * earlier in this run may have linked them). Redeeming is limited to 10
 * per user per hour, so the suite links at most once per run.
 */
export async function ensureLinked(
  pageA: Page,
  accountA: Account,
  pageB: Page,
  accountB: Account,
): Promise<void> {
  await pageA.goto('/couple');
  const linked = pageA.getByText(`Bạn đang liên kết với ${accountB.email}`);
  const single = pageA.getByRole('heading', { name: 'Mã mời của bạn' });
  await expect(linked.or(single)).toBeVisible();
  if (await linked.isVisible()) return;
  await linkCouple(pageA, accountA, pageB, accountB);
}

/** The day `daysAhead` from today in Vietnam time (UTC+7, no DST). */
export function vnDay(daysAhead: number): string {
  const vn = new Date(Date.now() + 7 * 3_600_000 + daysAhead * 86_400_000);
  return vn.toISOString().slice(0, 'YYYY-MM-DD'.length);
}

/**
 * `YYYY-MM-DDT19:00` two days from now in Vietnam time, the value format of
 * the plan form's `datetime-local` box: in the future and well within the
 * 12 months allowed (P31).
 */
export function planStartLocal(daysAhead = 2): string {
  return `${vnDay(daysAhead)}T19:00`;
}

/**
 * Creates a plan through `/date-plans/new` (500k outing budget, no gift
 * budget) and returns its id once its page is open.
 */
export async function createPlan(
  page: Page,
  mode: 'together' | 'surprise',
): Promise<string> {
  await page.goto('/date-plans/new');
  await page.getByLabel('Ngày giờ').fill(planStartLocal());
  await page.getByRole('button', { name: '500k' }).click();
  await page
    .getByLabel(mode === 'together' ? 'Cùng chọn' : 'Bất ngờ', { exact: true })
    .check();
  await page.getByRole('button', { name: 'Tạo buổi hẹn' }).click();
  await page.waitForURL(/\/date-plans\/[0-9a-f-]{36}$/);
  const id = new URL(page.url()).pathname.split('/').pop();
  if (id === undefined) throw new Error('No plan id in the address');
  return id;
}

/** True for the answer to `method` on the API path `path` (no query). */
export function isApiCall(
  response: Response,
  method: string,
  path: string,
): boolean {
  return (
    response.request().method() === method &&
    new URL(response.url()).pathname === `/api/v1${path}`
  );
}

/**
 * Presses "Dùng vị trí hiện tại" on a plan page whose context may use the
 * position, and waits until the plan has it.
 */
export async function shareLocation(page: Page): Promise<void> {
  const saved = page.waitForResponse(
    (r) => r.request().method() === 'PUT' && r.url().endsWith('/my-location'),
  );
  await page.getByRole('button', { name: 'Dùng vị trí hiện tại' }).click();
  expect((await saved).ok()).toBe(true);
  await expect(page.getByText('Đã có vị trí của bạn')).toBeVisible();
}

/** An API client signed in as `account` (a session of its own). */
export async function apiAs(account: Account): Promise<APIRequestContext> {
  const anonymous = await request.newContext({ baseURL: API_URL });
  try {
    const login = await anonymous.post('auth/login', { data: account });
    if (!login.ok()) {
      throw new Error(
        `Sign-in of ${account.email} failed: HTTP ${String(login.status())}`,
      );
    }
    const body = (await login.json()) as { access_token: string };
    return await request.newContext({
      baseURL: API_URL,
      extraHTTPHeaders: { Authorization: `Bearer ${body.access_token}` },
    });
  } finally {
    await anonymous.dispose();
  }
}

/** For calls made to prepare a test: an error names the step that failed. */
export function expectOk(
  what: string,
  response: { ok(): boolean; status(): number },
): void {
  if (!response.ok()) {
    throw new Error(`${what}: HTTP ${String(response.status())}`);
  }
}

/**
 * Answers "Không" to the note questions waiting for the signed-in user.
 * Linking and unlinking ask new ones, and while one waits the cat of the
 * home page says nothing about gifts.
 */
export async function settleNotePrompts(api: APIRequestContext): Promise<void> {
  const waiting = await api.get('note-prompts');
  expectOk('GET /note-prompts', waiting);
  const { prompts } = (await waiting.json()) as { prompts: string[] };
  for (const kind of prompts) {
    expectOk(
      `answer the note question "${kind}"`,
      await api.post(`note-prompts/${kind}/answer`, {
        data: { accept: false },
      }),
    );
  }
}

/** One answer of the API, as the browser received it. */
export interface ApiAnswer {
  method: string;
  /** Without `/api/v1` and the query. */
  path: string;
  body: string;
}

/**
 * Records the answer to every API request `page` makes from now on. The
 * returned function waits until none is on its way and gives them all. Call it
 * before leaving a page: the browser drops the body of an answer cut off by a
 * navigation, and a body that could not be read fails the test instead of
 * going unchecked.
 */
export function recordApi(page: Page): () => Promise<ApiAnswer[]> {
  const answers: ApiAnswer[] = [];
  const unread: string[] = [];
  const running = new Set<Request>();

  page.on('request', (request) => {
    if (new URL(request.url()).pathname.startsWith('/api/')) {
      running.add(request);
    }
  });
  page.on('response', (response) => {
    const request = response.request();
    if (!running.has(request)) return;
    const method = request.method();
    const path = new URL(response.url()).pathname.replace(/^\/api\/v1/, '');
    void response
      .text()
      .then(
        (body) => {
          // Chromium may give a dropped body as an empty one. Only a 204 has
          // none, and an empty text would pass every "does not contain".
          if (body === '' && response.status() !== 204) {
            unread.push(`${method} ${path}`);
          } else {
            answers.push({ method, path, body });
          }
        },
        () => unread.push(`${method} ${path}`),
      )
      .finally(() => running.delete(request));
  });
  page.on('requestfailed', (request) => {
    if (!running.has(request)) return;
    const path = new URL(request.url()).pathname.replace(/^\/api\/v1/, '');
    void request.response().then(
      (response) => {
        // Cut off after it started: what was read of it may be a part only.
        if (response !== null) unread.push(`${request.method()} ${path}`);
        running.delete(request);
      },
      // The page is gone, so nobody asks for the answers any more.
      () => running.delete(request),
    );
  });

  return async () => {
    await expect
      .poll(() => running.size, { message: 'API requests still running' })
      .toBe(0);
    expect(unread, 'API answers that could not be read').toEqual([]);
    return [...answers];
  };
}
