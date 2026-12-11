import { expect, test } from '@playwright/test';
import { CHI } from './accounts';
import { createPlan, E2E_PLACES, isApiCall, newPhone, signIn } from './helpers';

test('without the location permission the user picks a district and gets suggestions', async ({
  browser,
}) => {
  // No `geolocation` permission: the browser refuses the position.
  const chi = await newPhone(browser);
  const { page } = chi;
  await signIn(page, CHI);
  // A surprise plan needs no couple.
  const planId = await createPlan(page, 'surprise');

  await page.getByRole('button', { name: 'Dùng vị trí hiện tại' }).click();
  await expect(
    page.getByText('Không lấy được vị trí. Bạn chọn quận nhé.'),
  ).toBeVisible();
  await page.getByLabel('Bạn đang ở quận nào?').selectOption('Quận 3');

  const saved = page.waitForResponse((r) =>
    isApiCall(r, 'PUT', `/date-plans/${planId}/my-location`),
  );
  const suggested = page.waitForResponse((r) =>
    isApiCall(r, 'GET', `/date-plans/${planId}/suggestions`),
  );
  await page.getByRole('button', { name: 'Lưu', exact: true }).click();
  expect((await saved).status()).toBe(204);
  expect((await suggested).status()).toBe(200);

  await expect(page.getByText('Đã có vị trí của bạn')).toBeVisible();
  const suggestions = page.getByRole('list', { name: 'Gợi ý của mèo' });
  for (const name of Object.values(E2E_PLACES)) {
    await expect(
      suggestions.getByRole('article', { name, exact: true }),
    ).toBeVisible();
  }

  await chi.context.close();
});
