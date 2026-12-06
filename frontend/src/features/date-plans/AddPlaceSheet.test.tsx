import {
  act,
  fireEvent,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type {
  AddChatItemInput,
  ChatItemDto,
  DatePlanDto,
} from '../../shared/api/types';
import {
  callsTo,
  chatItem,
  datePlan,
  fetchCalls,
  never,
  NOW,
  PLAN_PATH,
  placeCard,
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

/** For tests with many steps: the full suite runs files in parallel. */
const LONG_TEST_MS = 15_000;

const ADD = '+ Thêm chỗ';
const ADD_TO_CHAT = 'Thêm vào chat';
const SEARCH_LABEL = 'Tìm theo tên, địa chỉ hoặc quận';
const NAME_LABEL = 'Tên chỗ';
const ADDRESS_LABEL = 'Địa chỉ';

const SUGGESTED = placeCard({ id: 'place-1', name: 'Cà phê Mây' });
const FOUND = placeCard({ id: 'place-9', name: 'Bún chả Hà Nội' });

/**
 * `POST items` answers the new line built from the body, with the next
 * `seq`, as the server would.
 */
function servePlan(
  initial: DatePlanDto,
  routes: Record<
    string,
    (call: { json: unknown; path: string }) => unknown
  > = {},
) {
  const state = { plan: initial };
  /** Stores a new line, as the server would. */
  const stored = (item: ChatItemDto) => {
    state.plan = { ...state.plan, items: [...state.plan.items, item] };
    return item;
  };
  let seq = initial.items.length;
  serve({
    [`GET ${PLAN_PATH}`]: () => state.plan,
    [`GET ${PLAN_PATH}/suggestions`]: () => ({ items: [SUGGESTED] }),
    'GET /places': () => ({ items: [FOUND], page: 1, per_page: 50, total: 1 }),
    'GET /areas': () => ['Quận 1'],
    [`POST ${PLAN_PATH}/items`]: ({ json }) => {
      seq += 1;
      const input = json as AddChatItemInput;
      if ('custom_name' in input) {
        return stored(
          chatItem(seq, {
            kind: 'place',
            custom: { name: input.custom_name, address: input.custom_address },
          }),
        );
      }
      if ('place_id' in input) {
        const place = input.place_id === FOUND.id ? FOUND : SUGGESTED;
        return stored(
          chatItem(seq, {
            kind: 'place',
            place: { ...place, available: true },
          }),
        );
      }
      return stored(chatItem(seq, { quick_code: input.quick_code }));
    },
    ...routes,
  });
}

async function openSheet(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole('button', { name: ADD }));
  return screen.getByRole('dialog', { name: 'Thêm chỗ' });
}

function chat() {
  return screen.getByRole('list', { name: 'Khung chat' });
}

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

test(
  'add sheet adds a suggestion, a search result and a custom place',
  async () => {
    const user = userEvent.setup();
    servePlan(datePlan());
    renderApp(PLAN_PATH);

    // A suggestion.
    let sheet = await openSheet(user);
    expect(sheet).toHaveAttribute('aria-modal', 'true');
    expect(within(sheet).getByRole('tab', { name: 'Gợi ý' })).toHaveAttribute(
      'aria-selected',
      'true',
    );
    const suggested = await within(sheet).findByRole('article', {
      name: 'Cà phê Mây',
    });
    await user.click(
      within(suggested).getByRole('button', { name: ADD_TO_CHAT }),
    );
    expect(
      await within(chat()).findByRole('article', { name: 'Cà phê Mây' }),
    ).toBeInTheDocument();
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: ADD })).toHaveFocus();

    // A search result.
    sheet = await openSheet(user);
    await user.click(within(sheet).getByRole('tab', { name: 'Tìm trong kho' }));
    await user.type(within(sheet).getByLabelText(SEARCH_LABEL), 'bún');
    const found = await within(sheet).findByRole('article', {
      name: 'Bún chả Hà Nội',
    });
    expect(callsTo('GET /places?q=b%C3%BAn&page=1')).toHaveLength(1);
    await user.click(within(found).getByRole('button', { name: ADD_TO_CHAT }));
    expect(
      await within(chat()).findByRole('article', { name: 'Bún chả Hà Nội' }),
    ).toBeInTheDocument();

    // A custom place.
    sheet = await openSheet(user);
    await user.click(within(sheet).getByRole('tab', { name: 'Tự nhập' }));
    await user.type(within(sheet).getByLabelText(NAME_LABEL), 'Nhà bạn Lan');
    await user.type(
      within(sheet).getByLabelText(ADDRESS_LABEL),
      '5 Hai Bà Trưng',
    );
    await user.click(within(sheet).getByRole('button', { name: ADD_TO_CHAT }));
    expect(
      await within(chat()).findByRole('article', { name: 'Nhà bạn Lan' }),
    ).toBeInTheDocument();

    expect(callsTo(`POST ${PLAN_PATH}/items`).map((c) => c.json)).toEqual([
      { place_id: 'place-1' },
      { place_id: 'place-9' },
      { custom_name: 'Nhà bạn Lan', custom_address: '5 Hai Bà Trưng' },
    ]);
  },
  LONG_TEST_MS,
);

test('search waits 300 ms after the last key', async () => {
  const user = userEvent.setup();
  servePlan(datePlan());
  renderApp(PLAN_PATH);
  const sheet = await openSheet(user);
  await user.click(within(sheet).getByRole('tab', { name: 'Tìm trong kho' }));
  const input = within(sheet).getByLabelText(SEARCH_LABEL);

  vi.useFakeTimers({ toFake: ['Date', 'setTimeout', 'clearTimeout'] });
  vi.setSystemTime(NOW);
  fireEvent.change(input, { target: { value: 'b' } });
  act(() => {
    vi.advanceTimersByTime(200);
  });
  fireEvent.change(input, { target: { value: 'bún' } });
  act(() => {
    vi.advanceTimersByTime(299);
  });
  expect(callsTo('GET /places?q=b&page=1')).toHaveLength(0);
  expect(fetchCalls().filter((c) => c.path.startsWith('/places'))).toHaveLength(
    0,
  );
  act(() => {
    // The debounce ends; the extra time lets queued notifications run.
    vi.advanceTimersByTime(50);
  });
  vi.useRealTimers();
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(NOW);

  await waitFor(() => {
    expect(fetchCalls().filter((c) => c.path.startsWith('/places'))).toEqual([
      { method: 'GET', path: '/places?q=b%C3%BAn&page=1', json: undefined },
    ]);
  });
  expect(
    await within(sheet).findByRole('article', { name: 'Bún chả Hà Nội' }),
  ).toBeInTheDocument();
});

test('a search with nothing found says so', async () => {
  const user = userEvent.setup();
  servePlan(datePlan(), {
    'GET /places': () => ({ items: [], page: 1, per_page: 50, total: 0 }),
  });
  renderApp(PLAN_PATH);
  const sheet = await openSheet(user);
  await user.click(within(sheet).getByRole('tab', { name: 'Tìm trong kho' }));
  await user.type(within(sheet).getByLabelText(SEARCH_LABEL), 'xyz');
  expect(
    await within(sheet).findByText('Không tìm thấy chỗ nào.'),
  ).toBeInTheDocument();
});

test('suggestions are not asked for until the Gợi ý tab is shown', async () => {
  const user = userEvent.setup();
  servePlan(datePlan());
  renderApp(PLAN_PATH);
  await screen.findByRole('button', { name: ADD });
  expect(callsTo(`GET ${PLAN_PATH}/suggestions`)).toHaveLength(0);
  const sheet = await openSheet(user);
  await within(sheet).findByRole('article', { name: 'Cà phê Mây' });
  expect(callsTo(`GET ${PLAN_PATH}/suggestions`)).toHaveLength(1);
  // Other tabs do not ask again.
  await user.click(within(sheet).getByRole('tab', { name: 'Tự nhập' }));
  await user.click(within(sheet).getByRole('tab', { name: 'Gợi ý' }));
  await within(sheet).findByRole('article', { name: 'Cà phê Mây' });
  expect(callsTo(`GET ${PLAN_PATH}/suggestions`)).toHaveLength(1);
});

test('without my location the Gợi ý tab asks for it instead', async () => {
  const user = userEvent.setup();
  servePlan(datePlan({ my_location_set: false }));
  renderApp(PLAN_PATH);
  const sheet = await openSheet(user);
  expect(
    within(sheet).getByText(
      'Cho mèo biết bạn đang ở đâu để gợi ý chỗ gần cả hai.',
    ),
  ).toBeInTheDocument();
  expect(callsTo(`GET ${PLAN_PATH}/suggestions`)).toHaveLength(0);
});

test('location_required from the server shows the location prompt', async () => {
  const user = userEvent.setup();
  servePlan(datePlan({ my_location_set: true }), {
    [`GET ${PLAN_PATH}/suggestions`]: () => {
      throw new ApiError(409, 'location_required');
    },
  });
  renderApp(PLAN_PATH);
  const sheet = await openSheet(user);
  expect(
    await within(sheet).findByText(
      'Cho mèo biết bạn đang ở đâu để gợi ý chỗ gần cả hai.',
    ),
  ).toBeInTheDocument();
  expect(
    within(sheet).getByRole('button', { name: 'Dùng vị trí hiện tại' }),
  ).toBeInTheDocument();
});

test('the sheet takes focus, moves between tabs with arrows and closes with Escape', async () => {
  const user = userEvent.setup();
  servePlan(datePlan());
  renderApp(PLAN_PATH);
  const sheet = await openSheet(user);
  const suggestTab = within(sheet).getByRole('tab', { name: 'Gợi ý' });
  expect(suggestTab).toHaveFocus();
  await user.keyboard('{ArrowRight}');
  const searchTab = within(sheet).getByRole('tab', { name: 'Tìm trong kho' });
  expect(searchTab).toHaveFocus();
  expect(searchTab).toHaveAttribute('aria-selected', 'true');
  await user.keyboard('{End}');
  expect(within(sheet).getByRole('tab', { name: 'Tự nhập' })).toHaveFocus();
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  expect(screen.getByRole('button', { name: ADD })).toHaveFocus();
});

test('a custom place is checked here and by the server', async () => {
  const user = userEvent.setup();
  servePlan(datePlan(), {
    [`POST ${PLAN_PATH}/items`]: () => {
      throw new ApiError(422, 'validation_error', undefined, {
        fields: { custom_address: ['too_long'] },
      });
    },
  });
  renderApp(PLAN_PATH);
  const sheet = await openSheet(user);
  await user.click(within(sheet).getByRole('tab', { name: 'Tự nhập' }));
  await user.click(within(sheet).getByRole('button', { name: ADD_TO_CHAT }));
  expect(within(sheet).getByText('Bạn nhập tên chỗ nhé.')).toBeInTheDocument();
  expect(within(sheet).getByText('Bạn nhập địa chỉ nhé.')).toBeInTheDocument();
  expect(within(sheet).getByLabelText(NAME_LABEL)).toHaveFocus();
  expect(callsTo(`POST ${PLAN_PATH}/items`)).toHaveLength(0);

  await user.type(within(sheet).getByLabelText(NAME_LABEL), 'Nhà bạn Lan');
  await user.type(within(sheet).getByLabelText(ADDRESS_LABEL), 'Đường dài');
  await user.click(within(sheet).getByRole('button', { name: ADD_TO_CHAT }));
  expect(
    await within(sheet).findByText('Địa chỉ dài tối đa 200 ký tự.'),
  ).toBeInTheDocument();
  expect(screen.getByRole('dialog')).toBeInTheDocument();
});

test('inputs are read-only while a place is being added', async () => {
  const user = userEvent.setup();
  servePlan(datePlan(), { [`POST ${PLAN_PATH}/items`]: () => never() });
  renderApp(PLAN_PATH);
  const sheet = await openSheet(user);
  await user.click(within(sheet).getByRole('tab', { name: 'Tự nhập' }));
  await user.type(within(sheet).getByLabelText(NAME_LABEL), 'Nhà bạn Lan');
  await user.type(
    within(sheet).getByLabelText(ADDRESS_LABEL),
    '5 Hai Bà Trưng',
  );
  const submit = within(sheet).getByRole('button', { name: ADD_TO_CHAT });
  await user.click(submit);
  await waitFor(() => {
    expect(within(sheet).getByLabelText(NAME_LABEL)).toHaveAttribute(
      'readonly',
    );
  });
  expect(within(sheet).getByLabelText(ADDRESS_LABEL)).toHaveAttribute(
    'readonly',
  );
  expect(submit).toHaveAttribute('aria-disabled', 'true');
  await user.click(submit);
  expect(callsTo(`POST ${PLAN_PATH}/items`)).toHaveLength(1);
});

test('a closed plan error reloads the plan', async () => {
  const user = userEvent.setup();
  servePlan(datePlan(), {
    [`POST ${PLAN_PATH}/items`]: () => {
      throw new ApiError(409, 'plan_closed');
    },
  });
  renderApp(PLAN_PATH);
  const sheet = await openSheet(user);
  const suggested = await within(sheet).findByRole('article', {
    name: 'Cà phê Mây',
  });
  await user.click(
    within(suggested).getByRole('button', { name: ADD_TO_CHAT }),
  );
  expect(
    await within(sheet).findByText('Buổi hẹn này đã qua hoặc đã hủy.'),
  ).toBeInTheDocument();
  await waitFor(() => {
    expect(callsTo(`GET ${PLAN_PATH}`)).toHaveLength(2);
  });
});
