import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { ChatItemDto, DatePlanDto } from '../../shared/api/types';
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

const PICK = 'Chọn chỗ này';
const WAITING = 'Đang chờ người ấy…';

function servePlan(
  initial: DatePlanDto,
  routes: Record<string, (call: { json: unknown }) => unknown> = {},
) {
  const state = { plan: initial };
  serve({ [`GET ${PLAN_PATH}`]: () => state.plan, ...routes });
  return state;
}

async function findChat() {
  return screen.findByRole('list', { name: 'Khung chat' });
}

function card(name: string) {
  return screen.getByRole('article', { name });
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

test('renders my, partner and system items in order', async () => {
  const items: ChatItemDto[] = [
    placeItem(1, { name: 'Cà phê Mây' }),
    chatItem(2, { author: 'partner', quick_code: 'too_far' }),
    chatItem(3, {
      kind: 'system',
      author: 'partner',
      system_code: 'time_changed',
    }),
    chatItem(4, {
      kind: 'place',
      author: 'partner',
      custom: { name: 'Nhà sách Phương Nam', address: '2 Nguyễn Huệ' },
    }),
    // Not shown: a code this app does not know, and a place line with
    // neither a place nor a custom place.
    chatItem(5, { quick_code: 'brand_new_code' }),
    chatItem(6, { kind: 'system', system_code: 'brand_new_event' }),
    chatItem(7, { kind: 'place' }),
    chatItem(8, { kind: 'system', author: 'me', system_code: 'pick_declined' }),
  ];
  // Out of order on purpose: lines are shown by `seq`.
  servePlan(datePlan({ items: [...items].reverse() }));
  renderApp(PLAN_PATH);
  const lines = within(await findChat()).getAllByRole('listitem');
  expect(lines.map((line) => line.dataset.author)).toEqual([
    'me',
    'partner',
    'system',
    'partner',
    'system',
  ]);
  expect(lines[0]).toHaveTextContent(/^Bạn:.*Cà phê Mây/);
  expect(lines[1]).toHaveTextContent('Người ấy: Chỗ này xa quá');
  expect(lines[2]).toHaveTextContent('Người ấy đã đổi giờ hẹn');
  expect(lines[3]).toHaveTextContent(/Nhà sách Phương Nam.*2 Nguyễn Huệ/);
  expect(within(lines[3]).getByText('Tự nhập')).toBeInTheDocument();
  expect(lines[4]).toHaveTextContent('Bạn muốn xem chỗ khác');
});

test('quick reply sends only its code', async () => {
  const user = userEvent.setup();
  const state = servePlan(datePlan(), {
    [`POST ${PLAN_PATH}/items`]: () => {
      const item = chatItem(1, { author: 'me', quick_code: 'too_far' });
      state.plan = { ...state.plan, items: [item] };
      return item;
    },
  });
  renderApp(PLAN_PATH);
  await findChat();
  await user.click(screen.getByRole('button', { name: 'Chỗ này xa quá' }));
  expect(
    await within(await findChat()).findByText('Chỗ này xa quá'),
  ).toBeInTheDocument();
  expect(callsTo(`POST ${PLAN_PATH}/items`).map((c) => c.json)).toEqual([
    { quick_code: 'too_far' },
  ]);
});

test('quick replies wait for the previous one to be sent', async () => {
  const user = userEvent.setup();
  servePlan(datePlan(), { [`POST ${PLAN_PATH}/items`]: () => never() });
  renderApp(PLAN_PATH);
  await findChat();
  await user.click(screen.getByRole('button', { name: 'Chỗ này xa quá' }));
  const other = screen.getByRole('button', { name: 'Đắt quá nè' });
  await waitFor(() => {
    expect(other).toHaveAttribute('aria-disabled', 'true');
  });
  await user.click(other);
  expect(callsTo(`POST ${PLAN_PATH}/items`)).toHaveLength(1);
});

test('proposing a pick locks every pick button', async () => {
  const user = userEvent.setup();
  const state = servePlan(
    datePlan({
      items: [
        placeItem(1, { name: 'Cà phê Mây' }),
        placeItem(2, { name: 'Bún chả' }),
      ],
    }),
    {
      [`POST ${PLAN_PATH}/picks`]: () => {
        const pending = {
          id: 'pick-1',
          item_id: 'item-2',
          proposed_by: 'me' as const,
        };
        state.plan = { ...state.plan, pending_pick: pending };
        return pending;
      },
    },
  );
  renderApp(PLAN_PATH);
  await findChat();
  await user.click(within(card('Bún chả')).getByRole('button', { name: PICK }));
  await waitFor(() => {
    expect(screen.getAllByRole('button', { name: WAITING })).toHaveLength(2);
  });
  expect(callsTo(`POST ${PLAN_PATH}/picks`).map((c) => c.json)).toEqual([
    { item_id: 'item-2' },
  ]);
  expect(
    within(card('Bún chả')).getByText('Bạn đã chọn chỗ này'),
  ).toBeInTheDocument();
});

test('pick button is locked with a waiting label while a pick is pending', async () => {
  const user = userEvent.setup();
  servePlan(
    datePlan({
      items: [
        placeItem(1, { name: 'Cà phê Mây' }),
        placeItem(2, { name: 'Bún chả' }),
      ],
      pending_pick: { id: 'pick-1', item_id: 'item-1', proposed_by: 'me' },
    }),
  );
  renderApp(PLAN_PATH);
  await findChat();
  expect(screen.queryByRole('button', { name: PICK })).not.toBeInTheDocument();
  const buttons = screen.getAllByRole('button', { name: WAITING });
  expect(buttons).toHaveLength(2);
  for (const button of buttons) {
    expect(button).toHaveAttribute('aria-disabled', 'true');
    await user.click(button);
  }
  expect(callsTo(`POST ${PLAN_PATH}/picks`)).toHaveLength(0);
});

test('a pick of the partner also locks the pick buttons', async () => {
  servePlan(
    datePlan({
      items: [
        placeItem(1, { name: 'Cà phê Mây' }),
        placeItem(2, { name: 'Bún chả' }),
      ],
      pending_pick: { id: 'pick-1', item_id: 'item-2', proposed_by: 'partner' },
    }),
  );
  renderApp(PLAN_PATH);
  await findChat();
  expect(screen.queryByRole('button', { name: PICK })).not.toBeInTheDocument();
  expect(
    within(card('Bún chả')).getByText('Người ấy muốn đi chỗ này 💕'),
  ).toBeInTheDocument();
});

test('picking while busy is held until the request ends', async () => {
  const user = userEvent.setup();
  servePlan(datePlan({ items: [placeItem(1, { name: 'Cà phê Mây' })] }), {
    [`POST ${PLAN_PATH}/picks`]: () => never(),
  });
  renderApp(PLAN_PATH);
  await findChat();
  const button = within(card('Cà phê Mây')).getByRole('button', { name: PICK });
  await user.click(button);
  await waitFor(() => {
    expect(button).toHaveAttribute('aria-disabled', 'true');
  });
  await user.click(button);
  expect(callsTo(`POST ${PLAN_PATH}/picks`)).toHaveLength(1);
});

test('unavailable place card cannot be picked', async () => {
  servePlan(
    datePlan({
      items: [
        placeItem(1, { name: 'Quán đóng', available: false }),
        placeItem(2, { name: 'Bún chả' }),
      ],
    }),
  );
  renderApp(PLAN_PATH);
  await findChat();
  const closed = card('Quán đóng');
  expect(within(closed).getByText('Chỗ này tạm ngưng')).toBeInTheDocument();
  expect(within(closed).queryByRole('button')).not.toBeInTheDocument();
  expect(
    within(card('Bún chả')).getByRole('button', { name: PICK }),
  ).toBeInTheDocument();
});

test('confirmed card is labelled and only the last confirmed line names it', async () => {
  servePlan(
    datePlan({
      items: [
        placeItem(1, { name: 'Cà phê Mây' }),
        placeItem(2, { name: 'Bún chả' }),
        chatItem(3, { kind: 'system', author: null, system_code: 'confirmed' }),
        chatItem(4, { kind: 'system', author: null, system_code: 'confirmed' }),
      ],
      confirmed_item_id: 'item-2',
    }),
  );
  renderApp(PLAN_PATH);
  const lines = within(await findChat()).getAllByRole('listitem');
  expect(lines[2]).toHaveTextContent(/^Chốt kèo! 🎉$/);
  expect(lines[3]).toHaveTextContent('Chốt kèo! 🎉 Bún chả');
  const chosen = card('Bún chả');
  expect(within(chosen).getByText('Đã chốt')).toBeInTheDocument();
  expect(within(chosen).queryByRole('button')).not.toBeInTheDocument();
  // Another card can still be picked ("chọn lại").
  expect(
    within(card('Cà phê Mây')).getByRole('button', { name: PICK }),
  ).toBeInTheDocument();
});

test('a pick that lost the race says so and reloads the plan', async () => {
  const user = userEvent.setup();
  servePlan(datePlan({ items: [placeItem(1, { name: 'Cà phê Mây' })] }), {
    [`POST ${PLAN_PATH}/picks`]: () => {
      throw new ApiError(409, 'pick_pending');
    },
  });
  renderApp(PLAN_PATH);
  await findChat();
  expect(callsTo(`GET ${PLAN_PATH}`)).toHaveLength(1);
  await user.click(
    within(card('Cà phê Mây')).getByRole('button', { name: PICK }),
  );
  expect(
    await screen.findByText('Người ấy vừa chọn một chỗ, bạn xem nhé.'),
  ).toBeInTheDocument();
  await waitFor(() => {
    expect(callsTo(`GET ${PLAN_PATH}`)).toHaveLength(2);
  });
});

test(
  'suggestions reload only after the time or outing budget changes',
  async () => {
    const user = userEvent.setup();
    const state = servePlan(datePlan(), {
      [`GET ${PLAN_PATH}/suggestions`]: () => ({ items: [placeCard()] }),
      [`PUT ${PLAN_PATH}/my-gift-budget`]: ({ json }) => {
        const saved = json as { amount_vnd: number | null };
        state.plan = { ...state.plan, my_gift_budget_vnd: saved.amount_vnd };
        return saved;
      },
      [`POST ${PLAN_PATH}/items`]: () => {
        const item = chatItem(1, { author: 'me', quick_code: 'too_far' });
        state.plan = { ...state.plan, items: [item] };
        return item;
      },
      [`PATCH ${PLAN_PATH}`]: () => {
        state.plan = { ...state.plan, outing_budget_vnd: 800000 };
        return state.plan;
      },
    });
    renderApp(PLAN_PATH);
    await findChat();
    const suggestionCalls = () =>
      callsTo(`GET ${PLAN_PATH}/suggestions`).length;
    // Nothing asks for suggestions until the sheet opens on "Gợi ý".
    expect(suggestionCalls()).toBe(0);

    const openAndClose = async () => {
      await user.click(screen.getByRole('button', { name: '+ Thêm chỗ' }));
      const sheet = screen.getByRole('dialog', { name: 'Thêm chỗ' });
      await within(sheet).findByRole('article', { name: 'Cà phê Mây' });
      await user.click(within(sheet).getByRole('button', { name: 'Đóng' }));
    };
    await openAndClose();
    expect(suggestionCalls()).toBe(1);

    // Gift budget: suggestions stay.
    await user.click(screen.getByRole('button', { name: 'Sửa ngân sách quà' }));
    await user.type(screen.getByLabelText('Ngân sách quà của bạn'), '100000');
    await user.click(screen.getByRole('button', { name: 'Lưu' }));
    await screen.findByText(/Ngân sách quà của bạn: 100k/);
    // A quick reply: suggestions stay.
    await user.click(screen.getByRole('button', { name: 'Chỗ này xa quá' }));
    await within(await findChat()).findByText('Chỗ này xa quá');
    await openAndClose();
    expect(suggestionCalls()).toBe(1);

    // Outing budget: suggestions are fetched again.
    await user.click(
      screen.getByRole('button', { name: 'Sửa giờ và ngân sách đi chơi' }),
    );
    const outing = screen.getByLabelText('Ngân sách đi chơi (cho cả hai)');
    await user.clear(outing);
    await user.type(outing, '800000');
    await user.click(screen.getByRole('button', { name: 'Lưu' }));
    await screen.findByRole('heading', { level: 1, name: /ngân sách 800k$/ });
    await openAndClose();
    await waitFor(() => {
      expect(suggestionCalls()).toBe(2);
    });
  },
  LONG_TEST_MS,
);
