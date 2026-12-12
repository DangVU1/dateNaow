import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { apiFetch, refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { DatePlanSummaryDto, Paged } from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import { currentLocation, renderApp } from '../../test/renderApp';

vi.mock('../auth/api', () => ({
  login: vi.fn(),
  register: vi.fn(),
  logout: vi.fn(),
}));

// Every request of the page goes through `apiFetch` (date-plans/api.ts).
vi.mock('../../shared/api/client', () => ({
  apiFetch: vi.fn(),
  refreshAccessToken: vi.fn(),
  onSessionExpired: vi.fn(() => () => {}),
  waitForPendingRefresh: vi.fn(() => Promise.resolve()),
}));

function plan(
  id: string,
  overrides: Partial<DatePlanSummaryDto> = {},
): DatePlanSummaryDto {
  return {
    id,
    mode: 'together',
    // Saturday 26/12/2026 19:30 in Vietnam.
    starts_at: '2026-12-26T12:30:00Z',
    outing_budget_vnd: 500000,
    status: 'active',
    cancel_reason: null,
    confirmed_place_name: null,
    ...overrides,
  };
}

function paged(
  items: DatePlanSummaryDto[],
  page = 1,
  total = items.length,
): Paged<DatePlanSummaryDto> {
  return { items, page, per_page: 20, total };
}

/** Answers `GET /date-plans?…` by scope and page. */
function serveLists(lists: Partial<Record<string, Paged<DatePlanSummaryDto>>>) {
  vi.mocked(apiFetch).mockImplementation((path: string) => {
    const url = new URL(path, 'http://test');
    const key = `${url.searchParams.get('scope') ?? ''}:${url.searchParams.get('page') ?? ''}`;
    const list = lists[key];
    return list === undefined
      ? Promise.reject(new Error(`unexpected ${path}`))
      : Promise.resolve(list);
  });
}

async function findList() {
  return screen.findByRole('list', { name: 'Danh sách buổi hẹn' });
}

beforeEach(() => {
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValue(authResponse());
});

afterEach(() => {
  vi.clearAllMocks();
});

test('lists upcoming and past plans with surprise and cancelled labels', async () => {
  serveLists({
    'upcoming:1': paged([
      plan('p1', { confirmed_place_name: 'Cà phê Mây' }),
      plan('p2', {
        mode: 'surprise',
        // Sunday 27/12 09:00 in Vietnam.
        starts_at: '2026-12-27T02:00:00Z',
        outing_budget_vnd: 1500000,
      }),
    ]),
    'past:1': paged([
      plan('p3', {
        status: 'cancelled',
        cancel_reason: 'by_user',
        starts_at: '2026-12-05T12:30:00Z',
      }),
      plan('p4', { starts_at: '2026-12-01T05:00:00Z' }),
    ]),
  });
  const user = userEvent.setup();
  renderApp('/date-plans');

  const upcomingTab = await screen.findByRole('tab', { name: 'Sắp tới' });
  expect(upcomingTab).toHaveAttribute('aria-selected', 'true');
  const [first, second] = within(await findList()).getAllByRole('listitem');
  expect(within(first).getByText('Buổi hẹn tối thứ 7')).toBeInTheDocument();
  expect(within(first).getByText('26/12 19:30')).toBeInTheDocument();
  expect(within(first).getByText('Cùng chọn')).toBeInTheDocument();
  expect(within(first).getByText('Ngân sách 500k')).toBeInTheDocument();
  expect(within(first).getByText('Đã chốt: Cà phê Mây')).toBeInTheDocument();
  expect(within(first).queryByText(/Đã hủy/)).not.toBeInTheDocument();
  expect(within(first).getByRole('link')).toHaveAttribute(
    'href',
    '/date-plans/p1',
  );

  expect(
    within(second).getByText('Buổi hẹn sáng chủ nhật'),
  ).toBeInTheDocument();
  expect(within(second).getByText('27/12 09:00')).toBeInTheDocument();
  expect(within(second).getByText('Bất ngờ 🤫')).toBeInTheDocument();
  expect(within(second).getByText('Ngân sách 1,5tr')).toBeInTheDocument();
  expect(within(second).queryByText(/Đã chốt/)).not.toBeInTheDocument();
  expect(apiFetch).toHaveBeenCalledWith(
    '/date-plans?scope=upcoming&page=1&per_page=20',
  );

  await user.click(screen.getByRole('tab', { name: 'Đã qua' }));
  expect(screen.getByRole('tab', { name: 'Đã qua' })).toHaveAttribute(
    'aria-selected',
    'true',
  );
  await screen.findByText('05/12 19:30');
  const [cancelled, done] = within(await findList()).getAllByRole('listitem');
  expect(within(cancelled).getByText('Đã hủy')).toBeInTheDocument();
  expect(
    within(cancelled).queryByText(/vì đã hủy liên kết/),
  ).not.toBeInTheDocument();
  expect(within(cancelled).getByRole('link')).toHaveAttribute(
    'href',
    '/date-plans/p3',
  );
  expect(within(done).queryByText(/Đã hủy/)).not.toBeInTheDocument();
  expect(apiFetch).toHaveBeenCalledWith(
    '/date-plans?scope=past&page=1&per_page=20',
  );
  // The tab is kept in the address, so Back from a plan returns to it.
  expect(currentLocation()).toBe('/date-plans?scope=past');
});

test('cancelled by unlinking says so in the list', async () => {
  serveLists({
    'past:1': paged([
      plan('p5', { status: 'cancelled', cancel_reason: 'unlinked' }),
    ]),
  });
  renderApp('/date-plans?scope=past');

  const [row] = within(await findList()).getAllByRole('listitem');
  expect(
    within(row).getByText('Đã hủy vì đã hủy liên kết'),
  ).toBeInTheDocument();
});

test('an empty list invites creating a plan', async () => {
  serveLists({ 'upcoming:1': paged([]) });
  const user = userEvent.setup();
  renderApp('/date-plans');

  expect(
    await screen.findByText('Chưa có buổi hẹn nào. Tạo một buổi nhé!'),
  ).toBeInTheDocument();
  expect(screen.queryByRole('navigation', { name: 'Phân trang' })).toBeNull();
  await user.click(screen.getByRole('link', { name: 'Tạo buổi hẹn' }));
  expect(currentLocation()).toBe('/date-plans/new');
});

test('pages through the list 20 at a time', async () => {
  const firstPage = Array.from({ length: 20 }, (_, i) => plan(`a${String(i)}`));
  serveLists({
    'upcoming:1': paged(firstPage, 1, 21),
    'upcoming:2': paged([plan('b0', { outing_budget_vnd: 300000 })], 2, 21),
  });
  const user = userEvent.setup();
  renderApp('/date-plans');

  expect(within(await findList()).getAllByRole('listitem')).toHaveLength(20);
  expect(screen.getByText('Trang 1 / 2')).toBeInTheDocument();
  await user.click(screen.getByRole('button', { name: 'Trang sau' }));

  expect(await screen.findByText('Ngân sách 300k')).toBeInTheDocument();
  expect(within(await findList()).getAllByRole('listitem')).toHaveLength(1);
  expect(screen.getByText('Trang 2 / 2')).toBeInTheDocument();
  expect(apiFetch).toHaveBeenCalledWith(
    '/date-plans?scope=upcoming&page=2&per_page=20',
  );
});

test('arrow keys move between the tabs', async () => {
  serveLists({ 'upcoming:1': paged([]), 'past:1': paged([]) });
  const user = userEvent.setup();
  renderApp('/date-plans');

  const upcoming = await screen.findByRole('tab', { name: 'Sắp tới' });
  await user.click(upcoming);
  await user.keyboard('{ArrowRight}');
  const past = screen.getByRole('tab', { name: 'Đã qua' });
  expect(past).toHaveFocus();
  expect(past).toHaveAttribute('aria-selected', 'true');
  expect(upcoming).toHaveAttribute('tabindex', '-1');
});

test('a page past the last one moves to the last page', async () => {
  // 21 upcoming plans: page 2 holds one. `?page=99` is past the end.
  serveLists({
    'upcoming:99': paged([], 99, 21),
    'upcoming:2': paged([plan('b0', { outing_budget_vnd: 300000 })], 2, 21),
  });
  renderApp('/date-plans?page=99');

  expect(await screen.findByText('Ngân sách 300k')).toBeInTheDocument();
  expect(currentLocation()).toBe('/date-plans?page=2');
  expect(screen.getByText('Trang 2 / 2')).toBeInTheDocument();
  expect(
    screen.queryByText('Chưa có buổi hẹn nào. Tạo một buổi nhé!'),
  ).toBeNull();
});

test('an emptied last page steps back to page 1', async () => {
  // The only plan of page 2 was cancelled elsewhere: 20 remain.
  serveLists({
    'past:2': paged([], 2, 20),
    'past:1': paged(
      Array.from({ length: 20 }, (_, i) => plan(`a${String(i)}`)),
      1,
      20,
    ),
  });
  renderApp('/date-plans?scope=past&page=2');

  expect(within(await findList()).getAllByRole('listitem')).toHaveLength(20);
  expect(currentLocation()).toBe('/date-plans?scope=past');
  expect(
    screen.queryByText('Chưa có buổi hẹn nào. Tạo một buổi nhé!'),
  ).toBeNull();
  // One page only: no page buttons.
  expect(screen.queryByRole('navigation', { name: 'Phân trang' })).toBeNull();
});

test('unknown scope and page values fall back to upcoming, page 1', async () => {
  serveLists({ 'upcoming:1': paged([plan('p1')]) });
  for (const search of ['?scope=xyz', '?page=abc', '?page=0', '?page=-1']) {
    const { unmount } = renderApp(`/date-plans${search}`);
    expect(within(await findList()).getAllByRole('listitem')).toHaveLength(1);
    expect(screen.getByRole('tab', { name: 'Sắp tới' })).toHaveAttribute(
      'aria-selected',
      'true',
    );
    unmount();
  }
  const paths = vi.mocked(apiFetch).mock.calls.map(([path]) => path);
  expect(new Set(paths)).toEqual(
    new Set(['/date-plans?scope=upcoming&page=1&per_page=20']),
  );
});

test('shows an error when the list cannot be loaded', async () => {
  vi.mocked(apiFetch).mockRejectedValue(new ApiError(500, 'internal_error'));
  renderApp('/date-plans');

  expect(
    await screen.findByRole('alert', {}, { timeout: 4000 }),
  ).toHaveTextContent('Đã có lỗi, bạn thử lại sau nhé.');
  expect(screen.queryByRole('list', { name: 'Danh sách buổi hẹn' })).toBeNull();
  expect(
    screen.queryByText('Chưa có buổi hẹn nào. Tạo một buổi nhé!'),
  ).toBeNull();
});
