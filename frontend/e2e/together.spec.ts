import { expect, test, type Page } from '@playwright/test';
import { AN, BINH } from './accounts';
import {
  createPlan,
  DISTRICT_3,
  E2E_PLACES,
  ensureLinked,
  isApiCall,
  newPhone,
  shareLocation,
  signIn,
} from './helpers';

const PICK_QUESTION = 'Người ấy muốn đi chỗ này 💕';

/** The chat card of the place `name`. */
function chatCard(page: Page, name: string) {
  return page
    .getByRole('list', { name: 'Khung chat' })
    .getByRole('article', { name, exact: true });
}

/** Adds the suggested place `name` to the chat through "+ Thêm chỗ". */
async function addSuggestion(page: Page, name: string): Promise<void> {
  await page.getByRole('button', { name: '+ Thêm chỗ' }).click();
  const sheet = page.getByRole('dialog', { name: 'Thêm chỗ' });
  await sheet
    .getByRole('list', { name: 'Gợi ý của mèo' })
    .getByRole('article', { name, exact: true })
    .getByRole('button', { name: 'Thêm vào chat' })
    .click();
  await expect(sheet).toBeHidden();
  await expect(chatCard(page, name)).toBeVisible();
}

/** Proposes the chat card `name` and waits until the server has the pick. */
async function pick(page: Page, planId: string, name: string): Promise<void> {
  const proposed = page.waitForResponse((r) =>
    isApiCall(r, 'POST', `/date-plans/${planId}/picks`),
  );
  await chatCard(page, name)
    .getByRole('button', { name: 'Chọn chỗ này' })
    .click();
  expect((await proposed).status()).toBe(201);
  await expect(
    chatCard(page, name).getByText('Đang chờ người ấy…'),
  ).toBeVisible();
}

test('together plan: a pick is answered live, then after reopening the page', async ({
  browser,
}) => {
  const an = await newPhone(browser, { geolocation: DISTRICT_3 });
  const binh = await newPhone(browser, {
    geolocation: { latitude: 10.79, longitude: 106.69 },
  });
  await signIn(an.page, AN);
  await signIn(binh.page, BINH);
  await ensureLinked(an.page, AN, binh.page, BINH);

  const planId = await createPlan(an.page, 'together');
  await binh.page.goto(`/date-plans/${planId}`);
  await shareLocation(an.page);
  await shareLocation(binh.page);

  // Round one: Bình has the plan open when An picks.
  await addSuggestion(an.page, E2E_PLACES.cafe);
  await pick(an.page, planId, E2E_PLACES.cafe);

  const question = binh.page.getByRole('alertdialog', { name: PICK_QUESTION });
  await expect(question).toBeVisible();
  await expect(
    question.getByRole('article', { name: E2E_PLACES.cafe, exact: true }),
  ).toBeVisible();
  await question.getByRole('button', { name: '♥ Chọn' }).click();

  // "Chốt kèo! 🎉" shows for about 2 s on both phones: watched together.
  await Promise.all(
    [an.page, binh.page].map((page) =>
      expect(
        page.locator('[data-celebration]').getByText('Chốt kèo! 🎉'),
      ).toBeVisible(),
    ),
  );
  for (const page of [an.page, binh.page]) {
    await expect(
      chatCard(page, E2E_PLACES.cafe).getByText('Đã chốt', { exact: true }),
    ).toBeVisible();
  }
  await expect(question).toBeHidden();

  // Round two (Review Focus 4): Bình is away when An picks again.
  await binh.page.close();
  await addSuggestion(an.page, E2E_PLACES.food);
  await pick(an.page, planId, E2E_PLACES.food);

  const binhLater = await binh.context.newPage();
  await binhLater.goto(`/date-plans/${planId}`);
  const questionLater = binhLater.getByRole('alertdialog', {
    name: PICK_QUESTION,
  });
  await expect(questionLater).toBeVisible();
  await expect(
    questionLater.getByRole('article', { name: E2E_PLACES.food, exact: true }),
  ).toBeVisible();
  await questionLater.getByRole('button', { name: '✕ Không' }).click();
  await expect(questionLater).toBeHidden();

  await expect(
    an.page
      .getByRole('list', { name: 'Khung chat' })
      .getByText('Người ấy muốn xem chỗ khác', { exact: true }),
  ).toBeVisible();
  // The earlier match stands; the declined place is not chosen.
  await expect(
    chatCard(an.page, E2E_PLACES.cafe).getByText('Đã chốt', { exact: true }),
  ).toBeVisible();
  await expect(
    chatCard(an.page, E2E_PLACES.food).getByText('Đã chốt', { exact: true }),
  ).toHaveCount(0);
  await expect(
    chatCard(an.page, E2E_PLACES.food).getByRole('button', {
      name: 'Chọn chỗ này',
    }),
  ).toBeVisible();

  await an.context.close();
  await binh.context.close();
});
