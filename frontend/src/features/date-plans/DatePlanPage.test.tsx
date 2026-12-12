import { act, screen, within } from '@testing-library/react';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import {
  callsTo,
  datePlan,
  NOW,
  PLAN_PATH,
  placeItem,
  serve,
} from '../../test/datePlans';
import { authResponse } from '../../test/fixtures';
import { renderApp } from '../../test/renderApp';

vi.mock('../auth/api', () => ({
  login: vi.fn(),
  register: vi.fn(),
  logout: vi.fn(),
}));

vi.mock('../../shared/api/client', () => ({
  apiFetch: vi.fn(),
  refreshAccessToken: vi.fn(),
  onSessionExpired: vi.fn(() => () => {}),
  waitForPendingRefresh: vi.fn(() => Promise.resolve()),
}));

const NOT_FOUND = 'Không tìm thấy buổi hẹn này.';

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(NOW);
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValue(authResponse());
});

afterEach(() => {
  vi.useRealTimers();
  vi.clearAllMocks();
});

test('not found shows the same message for any id', async () => {
  const notFound = () => {
    throw new ApiError(404, 'not_found');
  };
  serve({
    'GET /date-plans/0193aaaa-0000-7000-8000-000000000001': notFound,
    'GET /date-plans/not-a-uuid': notFound,
  });
  const first = renderApp('/date-plans/0193aaaa-0000-7000-8000-000000000001');
  expect(await screen.findByText(NOT_FOUND)).toBeInTheDocument();
  // The page itself, without the test's location probe.
  const pageText = () => document.querySelector('section')?.textContent;
  const firstText = pageText();
  first.unmount();

  renderApp('/date-plans/not-a-uuid');
  expect(await screen.findByText(NOT_FOUND)).toBeInTheDocument();
  expect(pageText()).toBe(firstText);
  // A 404 is final: asked once, not retried.
  expect(callsTo('GET /date-plans/not-a-uuid')).toHaveLength(1);
  expect(
    screen.getByRole('link', { name: 'Về danh sách buổi hẹn' }),
  ).toHaveAttribute('href', '/date-plans');
});

test('another error shows its message', async () => {
  serve({
    [`GET ${PLAN_PATH}`]: () => {
      throw new ApiError(429, 'rate_limited', undefined, {
        retryAfterSecs: 60,
      });
    },
  });
  renderApp(PLAN_PATH);
  expect(await screen.findByRole('alert')).toHaveTextContent(/thử lại/i);
  expect(screen.queryByText(NOT_FOUND)).not.toBeInTheDocument();
});

test('past plan is read-only', async () => {
  serve({
    [`GET ${PLAN_PATH}`]: () =>
      datePlan({
        starts_at: '2026-12-01T12:30:00Z',
        my_location_set: false,
        partner_location_set: false,
        items: [placeItem(1)],
      }),
  });
  renderApp(PLAN_PATH);
  expect(await screen.findByText('Buổi hẹn này đã qua.')).toBeInTheDocument();
  // The chat is still there to read.
  expect(
    within(screen.getByRole('list', { name: 'Khung chat' })).getByRole(
      'article',
      { name: 'Cà phê Mây' },
    ),
  ).toBeInTheDocument();
  // No edit, gift budget, cancel, pick, quick reply, add place or
  // location button: nothing on the page can be pressed.
  expect(screen.queryAllByRole('button')).toHaveLength(0);
  expect(
    screen.queryByText(/Cho mèo biết bạn đang ở đâu/),
  ).not.toBeInTheDocument();
});

test('cancelled plan says so and is read-only', async () => {
  serve({
    [`GET ${PLAN_PATH}`]: () =>
      datePlan({
        status: 'cancelled',
        cancel_reason: 'by_user',
        items: [placeItem(1)],
      }),
  });
  renderApp(PLAN_PATH);
  expect(await screen.findByText('Đã hủy')).toBeInTheDocument();
  expect(screen.queryAllByRole('button')).toHaveLength(0);
});

test('cancelled by unlinking says so', async () => {
  serve({
    [`GET ${PLAN_PATH}`]: () =>
      datePlan({ status: 'cancelled', cancel_reason: 'unlinked' }),
  });
  renderApp(PLAN_PATH);
  expect(
    await screen.findByText('Đã hủy vì đã hủy liên kết'),
  ).toBeInTheDocument();
});

test('a surprise plan shows its own page, without the chat', async () => {
  serve({
    [`GET ${PLAN_PATH}`]: () =>
      datePlan({
        mode: 'surprise',
        partner_location_set: null,
        my_location_set: false,
      }),
    'GET /areas': () => ['Quận 1'],
  });
  renderApp(PLAN_PATH);
  expect(
    await screen.findByRole('heading', {
      level: 1,
      name: 'Buổi hẹn bất ngờ 🤫 · Buổi hẹn tối thứ 7',
    }),
  ).toBeInTheDocument();
  expect(
    screen.queryByRole('list', { name: 'Khung chat' }),
  ).not.toBeInTheDocument();
});

test('shows the date and time under the chat bar', async () => {
  serve({ [`GET ${PLAN_PATH}`]: () => datePlan() });
  renderApp(PLAN_PATH);
  expect(
    await screen.findByRole('heading', {
      level: 1,
      name: 'Người ấy · Buổi hẹn tối thứ 7 · ngân sách 500k',
    }),
  ).toBeInTheDocument();
  expect(screen.getByText('26/12 19:30')).toBeInTheDocument();
});

test('an open plan turns read-only at its start time', async () => {
  // Timers run with real time as well, so the page loads; the test then
  // jumps past the start.
  vi.useFakeTimers({
    toFake: ['Date', 'setTimeout', 'clearTimeout'],
    shouldAdvanceTime: true,
  });
  vi.setSystemTime(NOW);
  serve({
    [`GET ${PLAN_PATH}`]: () =>
      datePlan({ starts_at: new Date(NOW.getTime() + 60_000).toISOString() }),
  });
  renderApp(PLAN_PATH);
  expect(
    await screen.findByRole('button', { name: 'Hủy buổi hẹn' }),
  ).toBeInTheDocument();
  expect(screen.queryByText('Buổi hẹn này đã qua.')).not.toBeInTheDocument();

  act(() => {
    vi.advanceTimersByTime(61_000);
  });
  expect(screen.getByText('Buổi hẹn này đã qua.')).toBeInTheDocument();
  expect(screen.queryAllByRole('button')).toHaveLength(0);
});
