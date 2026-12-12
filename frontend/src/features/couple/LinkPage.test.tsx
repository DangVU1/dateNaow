import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { LinkedCoupleDto } from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import { currentLocation, renderApp } from '../../test/renderApp';
import { getCouple, redeemInvite } from './api';

// Only the requests are faked; query keys and helpers stay real.
vi.mock('./api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./api')>()),
  getCouple: vi.fn(),
  createInvite: vi.fn(),
  redeemInvite: vi.fn(),
  updateAnniversary: vi.fn(),
  unlink: vi.fn(),
}));

vi.mock('../auth/api', () => ({
  login: vi.fn(),
  register: vi.fn(),
  logout: vi.fn(),
}));

vi.mock('../../shared/api/client', () => ({
  refreshAccessToken: vi.fn(),
  onSessionExpired: vi.fn(() => () => {}),
  waitForPendingRefresh: vi.fn(() => Promise.resolve()),
}));

const LINKED: LinkedCoupleDto = {
  status: 'linked',
  partner_email: 'binh@example.com',
  linked_at: '2026-11-27T18:30:00Z',
  anniversary_on: null,
  partner_nickname: null,
};

beforeEach(() => {
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('an@example.com', 'tok-1'),
  );
});

afterEach(() => {
  vi.clearAllMocks();
});

test('LinkPage does not redeem until the button is pressed', async () => {
  vi.mocked(getCouple)
    .mockResolvedValueOnce({ status: 'single', invite: null })
    .mockResolvedValue(LINKED);
  vi.mocked(redeemInvite).mockResolvedValue(LINKED);
  // StrictMode runs effects twice: still nothing is sent on mount (P14).
  renderApp('/link?code=MEO-7K3QXD', { strictMode: true });

  expect(
    await screen.findByText('Liên kết với người ấy bằng mã MEO-7K3QXD?'),
  ).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Không, quay về' })).toBeVisible();
  expect(redeemInvite).not.toHaveBeenCalled();

  await userEvent
    .setup()
    .click(screen.getByRole('button', { name: 'Liên kết' }));

  await waitFor(() => {
    expect(currentLocation()).toBe('/couple');
  });
  expect(redeemInvite).toHaveBeenCalledTimes(1);
  expect(redeemInvite).toHaveBeenCalledWith('MEO-7K3QXD');
  // The new page's heading takes focus instead of the page body.
  expect(
    await screen.findByRole('heading', { name: 'Người ấy' }),
  ).toHaveFocus();
});

test('LinkPage shows already linked message for a linked user', async () => {
  vi.mocked(getCouple).mockResolvedValue(LINKED);
  renderApp('/link?code=MEO-7K3QXD');

  expect(
    await screen.findByText('Bạn đang liên kết với một người rồi.'),
  ).toBeInTheDocument();
  expect(
    screen.getByRole('link', { name: 'Xem trang Người ấy' }),
  ).toHaveAttribute('href', '/couple');
  expect(
    screen.queryByRole('button', { name: 'Liên kết' }),
  ).not.toBeInTheDocument();
  expect(redeemInvite).not.toHaveBeenCalled();
});

const MISSING_CODE = 'Link này thiếu mã mời. Bạn nhập mã ở trang Người ấy nhé.';

test('LinkPage redeem answered already_linked shows the linked message', async () => {
  vi.mocked(getCouple)
    .mockResolvedValueOnce({ status: 'single', invite: null })
    .mockResolvedValue(LINKED);
  vi.mocked(redeemInvite).mockRejectedValue(
    new ApiError(409, 'already_linked'),
  );
  renderApp('/link?code=MEO-7K3QXD');

  await userEvent
    .setup()
    .click(await screen.findByRole('button', { name: 'Liên kết' }));

  expect(
    await screen.findByText('Bạn đang liên kết với một người rồi.'),
  ).toBeInTheDocument();
  await waitFor(() => {
    expect(
      screen.queryByRole('button', { name: 'Liên kết' }),
    ).not.toBeInTheDocument();
  });
  expect(getCouple).toHaveBeenCalledTimes(2);
  expect(currentLocation()).toBe('/link?code=MEO-7K3QXD');
});

test('LinkPage redeem rate limited shows the wait time', async () => {
  vi.mocked(getCouple).mockResolvedValue({ status: 'single', invite: null });
  vi.mocked(redeemInvite).mockRejectedValue(
    new ApiError(429, 'rate_limited', undefined, { retryAfterSecs: 120 }),
  );
  renderApp('/link?code=MEO-7K3QXD');

  await userEvent
    .setup()
    .click(await screen.findByRole('button', { name: 'Liên kết' }));

  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Bạn thử nhiều lần quá. Đợi khoảng 2 phút rồi thử lại nhé.',
  );
  expect(currentLocation()).toBe('/link?code=MEO-7K3QXD');
});

test('LinkPage without a code says the code is missing', async () => {
  vi.mocked(getCouple).mockResolvedValue({ status: 'single', invite: null });
  renderApp('/link');

  expect(await screen.findByText(MISSING_CODE)).toBeInTheDocument();
  expect(
    screen.queryByRole('button', { name: 'Liên kết' }),
  ).not.toBeInTheDocument();
});

test('LinkPage does not echo a code that cannot be an invite code', async () => {
  vi.mocked(getCouple).mockResolvedValue({ status: 'single', invite: null });
  const odd = 'Chuyển 500k vào tài khoản này!';
  renderApp(`/link?code=${encodeURIComponent(odd)}`);

  expect(await screen.findByText(MISSING_CODE)).toBeInTheDocument();
  // `output` is the test's LocationProbe, which holds the raw URL.
  expect(
    screen.queryByText(/500k/, { ignore: 'output, script, style' }),
  ).not.toBeInTheDocument();
  expect(
    screen.queryByRole('button', { name: 'Liên kết' }),
  ).not.toBeInTheDocument();
});

test('LinkPage while redeeming, the button keeps focus and sends once', async () => {
  vi.mocked(getCouple).mockResolvedValue({ status: 'single', invite: null });
  vi.mocked(redeemInvite).mockReturnValue(new Promise(() => {}));
  renderApp('/link?code=MEO-7K3QXD');
  const user = userEvent.setup();
  const button = await screen.findByRole('button', { name: 'Liên kết' });

  await user.click(button);
  expect(button).toHaveFocus();
  expect(button).toHaveAttribute('aria-disabled', 'true');
  await user.click(button);
  await user.click(screen.getByRole('button', { name: 'Không, quay về' }));

  expect(redeemInvite).toHaveBeenCalledTimes(1);
  expect(currentLocation()).toBe('/link?code=MEO-7K3QXD');
});
