import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type {
  ChatItemDto,
  ConfirmPlaceInput,
  DatePlanDto,
  UpdateDatePlanInput,
} from '../../shared/api/types';
import {
  callsTo,
  chatItem,
  datePlan,
  never,
  NOW,
  PLAN_PATH,
  placeCard,
  placeItem,
  serve,
} from '../../test/datePlans';
import { FakeWebSocket } from '../../test/fakeWebSocket';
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

const TITLE = 'Buổi hẹn bất ngờ 🤫 · Buổi hẹn tối thứ 7';
const PRIVATE_LINE =
  'Chỉ mình bạn thấy buổi hẹn này. Muốn báo trước thì bạn tự nhắn người ấy nhé.';
const CONFIRM = 'Chốt chỗ này';
const CHANGE = 'Đổi chỗ';
const AREA_LABEL = 'Người ấy ở khu nào?';
const SAVE_AREA = 'Lưu khu của người ấy';
const SEARCH_LABEL = 'Tìm theo tên, địa chỉ hoặc quận';
const NAME_LABEL = 'Tên chỗ';
const ADDRESS_LABEL = 'Địa chỉ';
const SUGGESTIONS_PATH = `GET ${PLAN_PATH}/suggestions`;
const CONFIRM_PATH = `POST ${PLAN_PATH}/confirm`;

const SUGGESTED = placeCard({ id: 'place-1', name: 'Cà phê Mây' });
const FOUND = placeCard({ id: 'place-9', name: 'Bún chả Hà Nội' });

function surprisePlan(overrides: Partial<DatePlanDto> = {}): DatePlanDto {
  return datePlan({
    mode: 'surprise',
    partner_label: null,
    partner_location_set: null,
    ...overrides,
  });
}

/**
 * A surprise plan behind a fake API. `POST confirm` adds the place line
 * and makes it the confirmed place, `PATCH` stores `partner_area`, as the
 * server would.
 */
function servePlan(
  initial: DatePlanDto,
  routes: Record<string, (call: { json: unknown }) => unknown> = {},
) {
  const state = { plan: initial };
  serve({
    [`GET ${PLAN_PATH}`]: () => state.plan,
    [SUGGESTIONS_PATH]: () => ({ items: [SUGGESTED] }),
    'GET /places': () => ({ items: [FOUND], page: 1, per_page: 50, total: 1 }),
    'GET /areas': () => ['Quận 1', 'Quận 3'],
    [CONFIRM_PATH]: ({ json }) => {
      const input = json as ConfirmPlaceInput;
      const seq = state.plan.items.length + 1;
      const item: ChatItemDto =
        'custom_name' in input
          ? chatItem(seq, {
              kind: 'place',
              custom: {
                name: input.custom_name,
                address: input.custom_address,
              },
            })
          : chatItem(seq, {
              kind: 'place',
              place: {
                ...(input.place_id === FOUND.id ? FOUND : SUGGESTED),
                available: true,
              },
            });
      state.plan = {
        ...state.plan,
        items: [...state.plan.items, item],
        confirmed_item_id: item.id,
      };
      return state.plan;
    },
    [`PATCH ${PLAN_PATH}`]: ({ json }) => {
      const input = json as UpdateDatePlanInput;
      state.plan = {
        ...state.plan,
        partner_area: input.partner_area ?? null,
      };
      return state.plan;
    },
    ...routes,
  });
  return state;
}

async function findHeading() {
  return screen.findByRole('heading', { level: 1, name: TITLE });
}

function chooser() {
  return screen.getByRole('tablist', { name: 'Chọn chỗ' });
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

test('surprise plan explains that only you can see it', async () => {
  servePlan(surprisePlan({ my_gift_budget_vnd: 300000 }));
  renderApp(PLAN_PATH);

  expect(await findHeading()).toBeInTheDocument();
  expect(screen.getByText(PRIVATE_LINE)).toBeInTheDocument();
  expect(screen.getByText('26/12 19:30')).toBeInTheDocument();
  expect(
    screen.getByText('Ngân sách quà của bạn: 300k (chỉ mình bạn thấy)'),
  ).toBeInTheDocument();
  // No chat, no quick replies, no "+ Thêm chỗ" (P35, P36).
  expect(
    screen.queryByRole('list', { name: 'Khung chat' }),
  ).not.toBeInTheDocument();
  expect(
    screen.queryByRole('group', { name: 'Câu nhắn nhanh' }),
  ).not.toBeInTheDocument();
  expect(
    screen.queryByRole('button', { name: '+ Thêm chỗ' }),
  ).not.toBeInTheDocument();
  // Nothing is said about the partner's location.
  expect(screen.queryByText(/Người ấy chưa chia sẻ/)).not.toBeInTheDocument();
  // The chooser is open while no place is chosen.
  expect(chooser()).toBeInTheDocument();
  expect(
    await screen.findByRole('article', { name: 'Cà phê Mây' }),
  ).toBeInTheDocument();
});

test(
  'confirming a suggestion shows it as the chosen place',
  async () => {
    const user = userEvent.setup();
    servePlan(surprisePlan());
    renderApp(PLAN_PATH);

    const suggested = await screen.findByRole('article', {
      name: 'Cà phê Mây',
    });
    await user.click(within(suggested).getByRole('button', { name: CONFIRM }));

    const change = await screen.findByRole('button', { name: CHANGE });
    expect(callsTo(CONFIRM_PATH).map((call) => call.json)).toEqual([
      { place_id: 'place-1' },
    ]);
    const chosen = screen.getByRole('article', { name: 'Cà phê Mây' });
    expect(within(chosen).getByText('Đã chốt')).toBeInTheDocument();
    // The chooser is hidden once a place is chosen; focus moves to the
    // button that brings it back.
    expect(screen.queryByRole('tablist')).not.toBeInTheDocument();
    expect(change).toHaveAttribute('aria-expanded', 'false');
    expect(change).toHaveFocus();
    expect(screen.getByText('Đã chốt Cà phê Mây')).toHaveAttribute(
      'role',
      'status',
    );
    // The plan list shows the confirmed place: it is reloaded.
    await waitFor(() => {
      expect(callsTo(`GET ${PLAN_PATH}`).length).toBeGreaterThan(1);
    });
  },
  LONG_TEST_MS,
);

test('surprise plan never opens a websocket', async () => {
  const user = userEvent.setup();
  servePlan(surprisePlan());
  renderApp(PLAN_PATH);

  const suggested = await screen.findByRole('article', { name: 'Cà phê Mây' });
  await user.click(within(suggested).getByRole('button', { name: CONFIRM }));
  await screen.findByRole('button', { name: CHANGE });

  expect(FakeWebSocket.instances).toHaveLength(0);
});

test(
  'Đổi chỗ reopens the chooser and a searched place replaces the chosen one',
  async () => {
    const user = userEvent.setup();
    const custom = chatItem(1, {
      kind: 'place',
      custom: { name: 'Nhà bạn Lan', address: '5 Hai Bà Trưng' },
    });
    servePlan(surprisePlan({ items: [custom], confirmed_item_id: custom.id }));
    renderApp(PLAN_PATH);

    const chosen = await screen.findByRole('article', { name: 'Nhà bạn Lan' });
    expect(within(chosen).getByText('Đã chốt')).toBeInTheDocument();
    expect(within(chosen).getByText('Tự nhập')).toBeInTheDocument();
    expect(chosen).toHaveTextContent('5 Hai Bà Trưng');
    // Hidden by default while a place is chosen: no suggestions asked for.
    expect(screen.queryByRole('tablist')).not.toBeInTheDocument();
    expect(screen.queryByLabelText(AREA_LABEL)).not.toBeInTheDocument();
    expect(callsTo(SUGGESTIONS_PATH)).toHaveLength(0);

    const change = screen.getByRole('button', { name: CHANGE });
    await user.click(change);
    expect(change).toHaveAttribute('aria-expanded', 'true');
    expect(chooser()).toBeInTheDocument();
    expect(
      await screen.findByRole('article', { name: 'Cà phê Mây' }),
    ).toBeInTheDocument();

    await user.click(screen.getByRole('tab', { name: 'Tìm trong kho' }));
    await user.type(screen.getByLabelText(SEARCH_LABEL), 'bún');
    const found = await screen.findByRole('article', {
      name: 'Bún chả Hà Nội',
    });
    await user.click(within(found).getByRole('button', { name: CONFIRM }));

    await waitFor(() => {
      expect(screen.queryByRole('tablist')).not.toBeInTheDocument();
    });
    expect(callsTo(CONFIRM_PATH).map((call) => call.json)).toEqual([
      { place_id: 'place-9' },
    ]);
    const now = screen.getByRole('article', { name: 'Bún chả Hà Nội' });
    expect(within(now).getByText('Đã chốt')).toBeInTheDocument();
    expect(
      screen.queryByRole('article', { name: 'Nhà bạn Lan' }),
    ).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: CHANGE })).toHaveFocus();

    // Pressed again, the chooser closes without choosing.
    await user.click(screen.getByRole('button', { name: CHANGE }));
    expect(chooser()).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: CHANGE }));
    expect(screen.queryByRole('tablist')).not.toBeInTheDocument();
  },
  LONG_TEST_MS,
);

test(
  'a custom place is checked here, then confirmed',
  async () => {
    const user = userEvent.setup();
    servePlan(surprisePlan());
    renderApp(PLAN_PATH);

    await findHeading();
    await user.click(screen.getByRole('tab', { name: 'Tự nhập' }));
    const form = screen.getByRole('form', { name: 'Tự nhập chỗ' });
    await user.click(within(form).getByRole('button', { name: CONFIRM }));
    expect(screen.getByText('Bạn nhập tên chỗ nhé.')).toBeInTheDocument();
    expect(callsTo(CONFIRM_PATH)).toHaveLength(0);

    await user.type(screen.getByLabelText(NAME_LABEL), ' Nhà bạn Lan ');
    await user.type(screen.getByLabelText(ADDRESS_LABEL), '5 Hai Bà Trưng');
    await user.click(within(form).getByRole('button', { name: CONFIRM }));

    const chosen = await screen.findByRole('article', { name: 'Nhà bạn Lan' });
    expect(within(chosen).getByText('Đã chốt')).toBeInTheDocument();
    expect(within(chosen).getByText('Tự nhập')).toBeInTheDocument();
    expect(callsTo(CONFIRM_PATH).map((call) => call.json)).toEqual([
      { custom_name: 'Nhà bạn Lan', custom_address: '5 Hai Bà Trưng' },
    ]);
  },
  LONG_TEST_MS,
);

test(
  'changing the partner area saves it and asks for suggestions again',
  async () => {
    const user = userEvent.setup();
    servePlan(surprisePlan({ partner_area: 'Quận 1' }));
    renderApp(PLAN_PATH);

    const select = await screen.findByLabelText(AREA_LABEL);
    expect(select).toHaveValue('Quận 1');
    await screen.findByRole('article', { name: 'Cà phê Mây' });
    expect(callsTo(SUGGESTIONS_PATH)).toHaveLength(1);
    // Nothing changed yet: nothing to save.
    const save = screen.getByRole('button', { name: SAVE_AREA });
    expect(save).toHaveAttribute('aria-disabled', 'true');

    await user.selectOptions(select, 'Quận 3');
    await user.click(save);
    expect(await screen.findByText('Đã lưu.')).toBeInTheDocument();
    expect(callsTo(`PATCH ${PLAN_PATH}`).map((call) => call.json)).toEqual([
      { partner_area: 'Quận 3' },
    ]);
    await waitFor(() => {
      expect(callsTo(SUGGESTIONS_PATH)).toHaveLength(2);
    });

    // "Chưa chọn" clears it.
    await user.selectOptions(select, '');
    expect(screen.queryByText('Đã lưu.')).not.toBeInTheDocument();
    await user.click(save);
    await waitFor(() => {
      expect(callsTo(`PATCH ${PLAN_PATH}`)).toHaveLength(2);
    });
    expect(callsTo(`PATCH ${PLAN_PATH}`)[1].json).toEqual({
      partner_area: null,
    });
    await waitFor(() => {
      expect(callsTo(SUGGESTIONS_PATH)).toHaveLength(3);
    });
    expect(select).toHaveValue('');
  },
  LONG_TEST_MS,
);

test('a partner area the server refuses shows its message', async () => {
  const user = userEvent.setup();
  servePlan(surprisePlan(), {
    [`PATCH ${PLAN_PATH}`]: () => {
      throw new ApiError(422, 'validation_error', undefined, {
        fields: { partner_area: ['invalid_choice'] },
      });
    },
  });
  renderApp(PLAN_PATH);

  await user.selectOptions(await screen.findByLabelText(AREA_LABEL), 'Quận 3');
  await user.click(screen.getByRole('button', { name: SAVE_AREA }));
  expect(
    await screen.findByText('Bạn chọn một quận trong danh sách nhé.'),
  ).toBeInTheDocument();
  expect(screen.getByLabelText(AREA_LABEL)).toHaveFocus();
});

test('without my location the suggestions wait for it', async () => {
  servePlan(surprisePlan({ my_location_set: false }));
  renderApp(PLAN_PATH);

  await findHeading();
  expect(
    screen.getByText('Cho mèo biết bạn đang ở đâu để gợi ý chỗ gần cả hai.'),
  ).toBeInTheDocument();
  expect(
    screen.getByRole('button', { name: 'Dùng vị trí hiện tại' }),
  ).toBeInTheDocument();
  expect(
    within(screen.getByRole('tabpanel')).getByText(
      'Cho mèo biết bạn đang ở đâu trước nhé.',
    ),
  ).toBeInTheDocument();
  expect(callsTo(SUGGESTIONS_PATH)).toHaveLength(0);
});

test('location_required from the server shows the location prompt', async () => {
  servePlan(surprisePlan(), {
    [SUGGESTIONS_PATH]: () => {
      throw new ApiError(409, 'location_required');
    },
  });
  renderApp(PLAN_PATH);

  expect(
    await screen.findByRole('button', { name: 'Dùng vị trí hiện tại' }),
  ).toBeInTheDocument();
  expect(
    within(screen.getByRole('tabpanel')).getByText(
      'Cho mèo biết bạn đang ở đâu trước nhé.',
    ),
  ).toBeInTheDocument();
  // Asked once: each call counts against the limit (P44).
  expect(callsTo(SUGGESTIONS_PATH)).toHaveLength(1);
});

test('while confirming, every choose button is locked and it sends once', async () => {
  const user = userEvent.setup();
  servePlan(surprisePlan(), {
    [SUGGESTIONS_PATH]: () => ({ items: [SUGGESTED, FOUND] }),
    [CONFIRM_PATH]: () => never(),
  });
  renderApp(PLAN_PATH);

  const first = await screen.findByRole('article', { name: 'Cà phê Mây' });
  const button = within(first).getByRole('button', { name: CONFIRM });
  await user.click(button);
  expect(button).toHaveAttribute('aria-disabled', 'true');
  expect(button).toHaveFocus();
  await user.click(button);
  const second = screen.getByRole('article', { name: 'Bún chả Hà Nội' });
  await user.click(within(second).getByRole('button', { name: CONFIRM }));

  expect(callsTo(CONFIRM_PATH)).toHaveLength(1);
});

test('a place hidden meanwhile says so and reloads the plan', async () => {
  const user = userEvent.setup();
  servePlan(surprisePlan(), {
    [CONFIRM_PATH]: () => {
      throw new ApiError(409, 'place_unavailable');
    },
  });
  renderApp(PLAN_PATH);

  const suggested = await screen.findByRole('article', { name: 'Cà phê Mây' });
  await user.click(within(suggested).getByRole('button', { name: CONFIRM }));
  expect(
    await screen.findByText('Chỗ này tạm ngưng, bạn chọn chỗ khác nhé.'),
  ).toBeInTheDocument();
  await waitFor(() => {
    expect(callsTo(`GET ${PLAN_PATH}`)).toHaveLength(2);
  });
  // Still choosing.
  expect(chooser()).toBeInTheDocument();
  // Reloading the plan does not ask for suggestions again (#46).
  expect(callsTo(SUGGESTIONS_PATH)).toHaveLength(1);
});

test(
  'Đổi chỗ is locked while a new choice is being sent',
  async () => {
    const user = userEvent.setup();
    const chosen = placeItem(1, { name: 'Bún chả Hà Nội' });
    servePlan(surprisePlan({ items: [chosen], confirmed_item_id: chosen.id }), {
      [CONFIRM_PATH]: () => never(),
    });
    renderApp(PLAN_PATH);

    const change = await screen.findByRole('button', { name: CHANGE });
    await user.click(change);
    const suggested = await screen.findByRole('article', {
      name: 'Cà phê Mây',
    });
    await user.click(within(suggested).getByRole('button', { name: CONFIRM }));
    // The chooser cannot be closed under the choice on its way.
    expect(change).toHaveAttribute('aria-disabled', 'true');
    await user.click(change);
    expect(chooser()).toBeInTheDocument();
    expect(change).toHaveAttribute('aria-expanded', 'true');
  },
  LONG_TEST_MS,
);

test(
  'reopening the chooser drops the error of an earlier choice',
  async () => {
    const user = userEvent.setup();
    const chosen = placeItem(1, { name: 'Bún chả Hà Nội' });
    servePlan(surprisePlan({ items: [chosen], confirmed_item_id: chosen.id }), {
      [CONFIRM_PATH]: () => {
        throw new ApiError(409, 'place_unavailable');
      },
    });
    renderApp(PLAN_PATH);

    const change = await screen.findByRole('button', { name: CHANGE });
    await user.click(change);
    const suggested = await screen.findByRole('article', {
      name: 'Cà phê Mây',
    });
    await user.click(within(suggested).getByRole('button', { name: CONFIRM }));
    const message = 'Chỗ này tạm ngưng, bạn chọn chỗ khác nhé.';
    expect(await screen.findByText(message)).toBeInTheDocument();

    await user.click(change);
    expect(screen.queryByRole('tablist')).not.toBeInTheDocument();
    await user.click(change);
    expect(chooser()).toBeInTheDocument();
    expect(screen.queryByText(message)).not.toBeInTheDocument();
  },
  LONG_TEST_MS,
);

test('cancelling a surprise plan does not mention the partner', async () => {
  const user = userEvent.setup();
  const state = servePlan(surprisePlan(), {
    [`DELETE ${PLAN_PATH}`]: () => {
      state.plan = {
        ...state.plan,
        status: 'cancelled',
        cancel_reason: 'by_user',
      };
      return undefined;
    },
  });
  renderApp(PLAN_PATH);

  await user.click(await screen.findByRole('button', { name: 'Hủy buổi hẹn' }));
  const dialog = screen.getByRole('alertdialog');
  expect(dialog).toHaveAccessibleName('Hủy buổi hẹn này?');
  expect(dialog).not.toHaveTextContent(/Người ấy/);
  expect(within(dialog).getByRole('button', { name: 'Thôi' })).toHaveFocus();

  await user.click(
    within(dialog).getByRole('button', { name: 'Hủy buổi hẹn' }),
  );
  expect(await screen.findByText('Đã hủy')).toHaveFocus();
  expect(screen.queryByRole('tablist')).not.toBeInTheDocument();
  expect(screen.queryAllByRole('button')).toHaveLength(0);
});

test('a past surprise plan shows the chosen place and no action', async () => {
  const chosen = placeItem(1, { name: 'Bún chả Hà Nội' });
  servePlan(
    surprisePlan({
      starts_at: '2026-12-01T12:30:00Z',
      items: [chosen],
      confirmed_item_id: chosen.id,
      my_location_set: false,
    }),
  );
  renderApp(PLAN_PATH);

  expect(await screen.findByText('Buổi hẹn này đã qua.')).toBeInTheDocument();
  const card = screen.getByRole('article', { name: 'Bún chả Hà Nội' });
  expect(within(card).getByText('Đã chốt')).toBeInTheDocument();
  expect(screen.queryAllByRole('button')).toHaveLength(0);
  expect(screen.queryByRole('tablist')).not.toBeInTheDocument();
  expect(screen.queryByLabelText(AREA_LABEL)).not.toBeInTheDocument();
  expect(
    screen.queryByText(/Cho mèo biết bạn đang ở đâu/),
  ).not.toBeInTheDocument();
  expect(callsTo(SUGGESTIONS_PATH)).toHaveLength(0);
});

test('a cancelled surprise plan without a place has no action', async () => {
  servePlan(surprisePlan({ status: 'cancelled', cancel_reason: 'by_user' }));
  renderApp(PLAN_PATH);

  expect(await screen.findByText('Đã hủy')).toBeInTheDocument();
  expect(screen.getByText(PRIVATE_LINE)).toBeInTheDocument();
  expect(screen.queryAllByRole('button')).toHaveLength(0);
  expect(screen.queryByRole('combobox')).not.toBeInTheDocument();
});

test('the area select ignores changes while saving', async () => {
  const user = userEvent.setup();
  servePlan(surprisePlan(), {
    [`PATCH ${PLAN_PATH}`]: () => never(),
  });
  renderApp(PLAN_PATH);

  const select = await screen.findByLabelText(AREA_LABEL);
  await user.selectOptions(select, 'Quận 3');
  const save = screen.getByRole('button', { name: SAVE_AREA });
  await user.click(save);
  expect(save).toHaveAttribute('aria-disabled', 'true');
  expect(select).toHaveAttribute('aria-disabled', 'true');
  fireEvent.change(select, { target: { value: 'Quận 1' } });
  await user.click(save);

  expect(select).toHaveValue('Quận 3');
  expect(callsTo(`PATCH ${PLAN_PATH}`)).toHaveLength(1);
});
