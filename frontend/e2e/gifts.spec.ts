import {
  expect,
  test,
  type Browser,
  type Locator,
  type Page,
} from '@playwright/test';
import type { CatBubbleDto, DatePlanDto } from '../src/shared/api/types';
import { AN, BINH } from './accounts';
import {
  apiAs,
  createPlan,
  ensureLinked,
  expectOk,
  isApiCall,
  newPhone,
  recordApi,
  settleNotePrompts,
  signIn,
  vnDay,
} from './helpers';

// These tests count on the global setup of their own run (no wish left, a new
// couple): `--repeat-each` and a second run in UI mode fail.

const WISH = 'rất muốn nến thơm tầm 300k';
/** The gift, as `normalise` leaves it. */
const GIFT = 'nến thơm';
/**
 * Pieces of the wish as Bình wrote it. The line expected here says "rất muốn
 * có nến thơm" and "tầm 300k", so neither piece is a legitimate text.
 */
const WISH_PIECES = ['rất muốn nến thơm', 'nến thơm tầm 300k'];

/** Reminders start this many days before an occasion (P50). */
const REMINDER_DAYS = 7;

/** One spelling for texts that may differ in case or Unicode form. */
function normalise(text: string): string {
  return text.normalize('NFC').toLowerCase();
}

/** The cat's bubble; a live region outside it may repeat its line. */
function catBubble(page: Page): Locator {
  return page.getByRole('dialog', { name: 'Mèo hỏi' });
}

async function press(within: Locator, name: string): Promise<void> {
  await within.getByRole('button', { name, exact: true }).click();
}

/** Presses the page's own "Gợi ý quà", not the one of a reminder. */
async function askForGift(page: Page): Promise<void> {
  await page
    .getByRole('button', { name: 'Gợi ý quà', exact: true })
    .and(page.locator(':not([role="dialog"] *)'))
    .click();
}

/**
 * An and Bình signed in, linked, and with a cat that says nothing by itself:
 * no note question, and "Không" to every occasion near enough for a reminder
 * (which ones depends on the day the test runs).
 */
async function linkQuietly(an: Page, binh: Page): Promise<void> {
  await ensureLinked(an, AN, binh, BINH);
  for (const account of [AN, BINH]) {
    const api = await apiAs(account);
    try {
      await settleNotePrompts(api);
      const listed = await api.get('gifts/occasions');
      expectOk('GET /gifts/occasions', listed);
      const { items } = (await listed.json()) as {
        items: { key: string; days_left: number }[];
      };
      for (const { key } of items.filter((i) => i.days_left <= REMINDER_DAYS)) {
        expectOk(
          'dismiss a near occasion',
          await api.post('gifts/answer', {
            data: { occasion: key, answer: 'dismiss' },
          }),
        );
      }
    } finally {
      await api.dispose();
    }
  }
}

/** Both phones, signed in and linked. */
async function linkedPhones(browser: Browser) {
  const an = await newPhone(browser);
  const binh = await newPhone(browser);
  await signIn(an.page, AN);
  await signIn(binh.page, BINH);
  await linkQuietly(an.page, binh.page);
  return { an, binh };
}

/**
 * Loads the home page and waits until the server has told the cat what to
 * say and the page shows it. Returns that bubble, `null` for nothing.
 */
async function openHome(page: Page): Promise<CatBubbleDto | null> {
  const asked = page.waitForResponse((r) => isApiCall(r, 'POST', '/cat/next'));
  await page.goto('/');
  const response = await asked;
  if (response.status() === 429) {
    throw new Error(
      'The cat was asked too often (60 times per user in 10 minutes); wait before running the suite again',
    );
  }
  expect(response.status()).toBe(200);
  const { bubble } = (await response.json()) as { bubble: CatBubbleDto | null };
  await expect(
    bubble === null
      ? page.getByRole('button', { name: 'Nhờ mèo gợi ý quà' })
      : catBubble(page),
  ).toBeVisible();
  return bubble;
}

/** Loads a plan's page and returns the plan as this user gets it. */
async function openPlan(page: Page, planId: string): Promise<DatePlanDto> {
  // Waiting starts once the old page is gone: it may be loading the plan too.
  await page.goto(`/date-plans/${planId}`, { waitUntil: 'commit' });
  const response = await page.waitForResponse((r) =>
    isApiCall(r, 'GET', `/date-plans/${planId}`),
  );
  expect(response.status()).toBe(200);
  return (await response.json()) as DatePlanDto;
}

/**
 * The collapsed cat stays over the left edge of the page: every control
 * starts right of it (#62), and a button is big enough to tap.
 */
async function expectClearOfCat(
  page: Page,
  controls: { buttons: readonly Locator[]; links: readonly Locator[] },
): Promise<void> {
  const boxOf = async (what: Locator) => {
    const box = await what.boundingBox();
    if (box === null) throw new Error(`Not on the page: ${String(what)}`);
    return box;
  };
  const cat = await boxOf(
    page.getByRole('button', { name: 'Nhờ mèo gợi ý quà' }),
  );
  for (const control of [...controls.buttons, ...controls.links]) {
    const { x } = await boxOf(control);
    expect(x, String(control)).toBeGreaterThanOrEqual(cat.x + cat.width);
  }
  for (const button of controls.buttons) {
    const { height } = await boxOf(button);
    expect(Math.round(height), String(button)).toBeGreaterThanOrEqual(44);
  }
}

/** What Bình gets from `GET {path}`, word for word. */
async function answerForBinh(path: string): Promise<string> {
  const api = await apiAs(BINH);
  try {
    const response = await api.get(path);
    expectOk(`GET /${path}`, response);
    return await response.text();
  } finally {
    await api.dispose();
  }
}

test('a wish becomes a suggestion: the giver never sees it, its author never learns of it', async ({
  browser,
}) => {
  const { an, binh } = await linkedPhones(browser);
  // With no plan at all the cat would not ask which one the gift is for.
  const planId = await createPlan(binh.page, 'together');

  await binh.page.goto('/wishes');
  const addWish = binh.page.getByRole('form', { name: 'Thêm mong muốn' });
  await addWish.getByRole('textbox').fill(WISH);
  await press(addWish, 'Lưu');
  await expect(
    binh.page.getByRole('listitem').getByText(WISH, { exact: true }),
  ).toBeVisible();
  const wishesBefore = await answerForBinh('wishes');
  const { wishes } = JSON.parse(wishesBefore) as {
    wishes: { id: string; body: string }[];
  };
  expect(wishes.map((wish) => wish.body)).toEqual([WISH]);
  const secrets = [...WISH_PIECES, wishes[0].id];

  // An asks for a gift. Nothing An got earlier could hold this wish.
  const anAnswers = recordApi(an.page);
  await openHome(an.page);
  await askForGift(an.page);
  const bubble = catBubble(an.page);
  await press(bubble, 'Date thường');
  await press(bubble, 'Không gắn với buổi hẹn nào');
  await press(bubble, '500k');
  await expect(
    bubble.getByText(
      'Người ấy đang rất muốn có nến thơm đó. Tầm 300k là vừa đẹp!',
      { exact: true },
    ),
  ).toBeVisible();
  // The whole document, so attributes and hidden elements count too.
  const suggested = normalise(await an.page.content());
  expect(suggested).toContain(GIFT);
  for (const secret of secrets) expect(suggested).not.toContain(secret);

  const chosen = an.page.waitForResponse((r) =>
    isApiCall(r, 'POST', '/gifts/answer'),
  );
  await press(bubble, 'Chốt món này');
  expect((await chosen).status()).toBe(204);
  await expect(bubble).toBeHidden();

  const received = await anAnswers();
  // The first one asked for a budget. No field says where the gift is from.
  const suggestion = received.findLast((a) => a.path === '/gifts/suggestion');
  expect(JSON.parse(suggestion?.body ?? 'null')).toEqual({
    suggestion: {
      gift_name: 'Nến thơm',
      price: { min_vnd: 300_000, max_vnd: 300_000 },
      reason: { kind: 'very_wanted', tag: null },
    },
  });
  for (const { method, path, body } of received) {
    for (const secret of secrets) {
      expect(normalise(body), `${method} ${path}`).not.toContain(secret);
    }
  }

  // Bình looks at every page after An has chosen.
  const binhAnswers = recordApi(binh.page);
  await binh.page.goto('/wishes');
  const ownWish = binh.page.getByRole('listitem');
  await expect(ownWish.getByText(WISH, { exact: true })).toBeVisible();
  await expect(ownWish).toHaveCount(1);
  // The visible text here: the box's placeholder is an example with candles.
  const wishesPage = normalise(await binh.page.locator('body').innerText());
  expect(wishesPage.replace(normalise(WISH), '')).not.toContain(GIFT);
  await binhAnswers();

  await openHome(binh.page);
  expect(normalise(await binh.page.content())).not.toContain(GIFT);
  await binhAnswers();

  await binh.page.goto('/date-plans');
  await expect(
    binh.page.locator(`a[href="/date-plans/${planId}"]`),
  ).toBeVisible();
  expect(normalise(await binh.page.content())).not.toContain(GIFT);

  const seen = await binhAnswers();
  // Same ids, text, times, order and fields as before An asked.
  const ownLists = seen.filter((a) => a.path === '/wishes');
  expect(ownLists.length).toBeGreaterThan(0);
  for (const { body } of ownLists) expect(body).toBe(wishesBefore);
  const others = seen.filter((a) => a.path !== '/wishes');
  expect(others.map((a) => a.path)).toEqual(
    expect.arrayContaining(['/cat/next', '/date-plans']),
  );
  for (const { method, path, body } of others) {
    expect(normalise(body), `${method} ${path}`).not.toContain(GIFT);
  }

  await an.context.close();
  await binh.context.close();
});

test('a gift budget set on the plan page stays with its owner', async ({
  browser,
}) => {
  const { an, binh } = await linkedPhones(browser);
  const planId = await createPlan(an.page, 'together');
  const planBefore = await answerForBinh(`date-plans/${planId}`);
  const question = /^Bạn định dành bao nhiêu cho quà buổi hẹn .+ này\?$/;

  await askForGift(an.page);
  const bubble = catBubble(an.page);
  await expect(bubble.getByText(question)).toBeVisible();
  await bubble.getByLabel('Số khác').fill('400k');
  const suggested = an.page.waitForResponse(
    (r) => isApiCall(r, 'POST', '/gifts/suggestion') && r.status() === 200,
  );
  await press(bubble, 'Gửi');
  const { suggestion } = (await (await suggested).json()) as {
    suggestion: { gift_name: string } | null;
  };
  if (suggestion === null) throw new Error('No gift fits 400k');
  await expect(bubble).toContainText(suggestion.gift_name, {
    ignoreCase: true,
  });
  await expect(
    bubble.getByRole('button', { name: 'Chốt món này' }),
  ).toBeVisible();

  // Loaded again: the budget is on the server, so there is one to leak.
  expect((await openPlan(an.page, planId)).my_gift_budget_vnd).toBe(400_000);
  await expect(
    an.page.getByText('Ngân sách quà của bạn: 400k (chỉ mình bạn thấy)'),
  ).toBeVisible();
  await expectClearOfCat(an.page, {
    buttons: [
      an.page.getByRole('button', { name: 'Sửa giờ và ngân sách đi chơi' }),
      an.page.getByRole('button', { name: 'Sửa ngân sách quà' }),
      an.page.getByRole('button', { name: 'Hủy buổi hẹn' }),
    ],
    links: [an.page.getByRole('link', { name: 'Về danh sách buổi hẹn' })],
  });

  const binhAnswers = recordApi(binh.page);
  expect((await openPlan(binh.page, planId)).my_gift_budget_vnd).toBeNull();
  await expect(
    binh.page.getByText('Ngân sách quà của bạn: chưa đặt (chỉ mình bạn thấy)'),
  ).toBeVisible();
  // Bình's own cat has no budget to go by either.
  await askForGift(binh.page);
  await expect(catBubble(binh.page).getByText(question)).toBeVisible();
  await expect(catBubble(binh.page).getByLabel('Số khác')).toHaveValue('');

  expect(await binh.page.content()).not.toMatch(/400k|400[.,\s]?000/i);
  const seen = await binhAnswers();
  expect(seen.map((a) => a.path)).toEqual(
    expect.arrayContaining([`/date-plans/${planId}`, '/gifts/suggestion']),
  );
  for (const { method, path, body } of seen) {
    // The e2e places cost up to 400k, but this page has not asked for any.
    expect(path).not.toMatch(/\/(suggestions|places)$/);
    // A number of its own, not digits inside an id or a time.
    expect(body, `${method} ${path}`).not.toMatch(/(?<![\w.])400000(?!\w)/);
    // Not even a sign that An has set one: same fields, same values.
    if (path === `/date-plans/${planId}`) expect(body).toBe(planBefore);
  }

  await an.context.close();
  await binh.context.close();
});

test('a birthday reminder answered "Không" does not come back', async ({
  browser,
}) => {
  // Linked even though a birthday needs no couple: linking forgets which
  // occasions were answered, in an earlier run on the same day too.
  const { an, binh } = await linkedPhones(browser);
  const birthday = vnDay(5);
  const [, month, day] = birthday.split('-').map(Number);

  await an.page.goto('/partner-notes');
  const form = an.page.getByRole('form', { name: 'Ngày sinh của người ấy' });
  await form.getByLabel('Ngày', { exact: true }).fill(String(day));
  await form.getByLabel('Tháng', { exact: true }).selectOption(String(month));
  await press(form, 'Lưu');
  await expect(form.getByText('Đã lưu ngày sinh.')).toBeVisible();

  await openHome(an.page);
  const bubble = catBubble(an.page);
  await expect(
    bubble.getByText(
      'Còn 5 ngày nữa là sinh nhật người ấy, bạn muốn chuẩn bị gì không?',
      { exact: true },
    ),
  ).toBeVisible();
  const answered = an.page.waitForResponse((r) =>
    isApiCall(r, 'POST', '/gifts/answer'),
  );
  await press(bubble, 'Không');
  const answer = await answered;
  expect(answer.status()).toBe(204);
  // An early reminder shows once in any case; this is what also stops the
  // late one, three days before.
  expect(answer.request().postDataJSON()).toEqual({
    occasion: `birthday-${birthday}`,
    answer: 'dismiss',
  });
  await expect(bubble).toBeHidden();

  // A gift bubble for a plan left by another test may still come.
  const next = await openHome(an.page);
  expect(next?.kind).not.toBe('reminder');
  await expect(an.page.getByText(/sinh nhật/i)).toHaveCount(0);

  await an.context.close();
  await binh.context.close();
});
