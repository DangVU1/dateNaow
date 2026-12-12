import { expect, test, type Page } from '@playwright/test';
import { AN, BINH } from './accounts';
import {
  createPlan,
  ensureLinked,
  isApiCall,
  newPhone,
  signIn,
} from './helpers';

/** Opens `/date-plans` and waits until the upcoming list has loaded. */
async function openPlanList(page: Page): Promise<string> {
  const listed = page.waitForResponse((r) =>
    isApiCall(r, 'GET', '/date-plans'),
  );
  await page.goto('/date-plans');
  const response = await listed;
  expect(response.status()).toBe(200);
  await expect(
    page
      .getByRole('list', { name: 'Danh sách buổi hẹn' })
      .or(page.getByText('Chưa có buổi hẹn nào. Tạo một buổi nhé!')),
  ).toBeVisible();
  return response.text();
}

test('surprise plan: the linked partner can neither list nor open it', async ({
  browser,
}) => {
  const an = await newPhone(browser);
  const binh = await newPhone(browser);
  await signIn(an.page, AN);
  await signIn(binh.page, BINH);
  // Linked, so that Bình not seeing the plan proves something.
  await ensureLinked(an.page, AN, binh.page, BINH);

  const planId = await createPlan(an.page, 'surprise');
  await expect(
    an.page.getByRole('heading', { name: /^Buổi hẹn bất ngờ 🤫/ }),
  ).toBeVisible();
  const planLink = (page: Page) =>
    page.locator(`a[href="/date-plans/${planId}"]`);

  // An's own list shows it, so the check on Bình's list is meaningful.
  await openPlanList(an.page);
  await expect(planLink(an.page)).toBeVisible();

  const binhList = await openPlanList(binh.page);
  expect(binhList).not.toContain(planId);
  await expect(planLink(binh.page)).toHaveCount(0);

  // Opened directly: the same answer as a plan that does not exist.
  const opened = binh.page.waitForResponse((r) =>
    isApiCall(r, 'GET', `/date-plans/${planId}`),
  );
  await binh.page.goto(`/date-plans/${planId}`);
  const response = await opened;
  expect(response.status()).toBe(404);
  expect(await response.text()).not.toContain('starts_at');
  await expect(
    binh.page.getByText('Không tìm thấy buổi hẹn này.'),
  ).toBeVisible();

  await an.context.close();
  await binh.context.close();
});
