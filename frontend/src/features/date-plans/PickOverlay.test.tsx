import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { DatePlanDto } from '../../shared/api/types';
import {
  callsTo,
  chatItem,
  datePlan,
  never,
  NOW,
  PLAN_PATH,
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

const ASKS = 'Người ấy muốn đi chỗ này 💕';
const NO = '✕ Không';
const YES = '♥ Chọn';
const RESPOND = `POST ${PLAN_PATH}/picks/pick-1/respond`;

const items = [
  placeItem(1, { name: 'Cà phê Mây' }),
  placeItem(2, { name: 'Bún chả' }, { author: 'partner' }),
];
const partnerPick = { id: 'pick-1', item_id: 'item-2', proposed_by: 'partner' };
const asked = datePlan({
  items,
  pending_pick: { ...partnerPick, proposed_by: 'partner' },
});

function servePlan(
  initial: DatePlanDto,
  routes: Record<string, (call: { json: unknown }) => unknown> = {},
) {
  const state = { plan: initial };
  serve({ [`GET ${PLAN_PATH}`]: () => state.plan, ...routes });
  return state;
}

function findDialog() {
  return screen.findByRole('alertdialog', { name: ASKS });
}

function queryDialog() {
  return screen.queryByRole('alertdialog');
}

async function chatCard(name: string) {
  const chat = await screen.findByRole('list', { name: 'Khung chat' });
  return within(chat).getByRole('article', { name });
}

function liveRegion() {
  const region = document.querySelector('[aria-live="polite"]');
  if (region === null) throw new Error('no live region');
  return region;
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(NOW);
  setAccessToken('token');
  vi.mocked(refreshAccessToken).mockResolvedValue(authResponse());
});

afterEach(() => {
  vi.useRealTimers();
  vi.clearAllMocks();
  setAccessToken(null);
});

test('partner pending pick shows the overlay on first load', async () => {
  servePlan(asked);
  renderApp(PLAN_PATH);
  const dialog = await findDialog();
  expect(dialog).toHaveAttribute('aria-modal', 'true');
  expect(dialog).toHaveAccessibleDescription('Bún chả');
  expect(
    within(dialog).getByRole('article', { name: 'Bún chả' }),
  ).toBeInTheDocument();
  expect(within(dialog).getByRole('button', { name: NO })).toBeInTheDocument();
  expect(within(dialog).getByRole('button', { name: YES })).toBeInTheDocument();
});

test('no overlay for my own pick or on a read-only plan', async () => {
  servePlan(
    datePlan({
      items,
      pending_pick: { ...partnerPick, proposed_by: 'me' },
    }),
  );
  const view = renderApp(PLAN_PATH);
  await chatCard('Bún chả');
  expect(queryDialog()).not.toBeInTheDocument();
  view.unmount();

  servePlan(
    datePlan({ ...asked, status: 'cancelled', cancel_reason: 'by_user' }),
  );
  renderApp(PLAN_PATH);
  await chatCard('Bún chả');
  expect(queryDialog()).not.toBeInTheDocument();
});

test(
  'overlay focuses the safe button and Escape does not answer',
  async () => {
    const user = userEvent.setup();
    servePlan(asked);
    renderApp(PLAN_PATH);
    const dialog = await findDialog();
    const no = within(dialog).getByRole('button', { name: NO });
    const yes = within(dialog).getByRole('button', { name: YES });
    await waitFor(() => {
      expect(no).toHaveFocus();
    });
    // Tab stays inside the dialog.
    await user.tab();
    expect(yes).toHaveFocus();
    await user.tab();
    expect(no).toHaveFocus();
    await user.tab({ shift: true });
    expect(yes).toHaveFocus();

    await user.keyboard('{Escape}');
    expect(queryDialog()).not.toBeInTheDocument();
    expect(callsTo(RESPOND)).toHaveLength(0);
    const card = await chatCard('Bún chả');
    expect(within(card).getByText('Bạn chưa trả lời')).toBeInTheDocument();

    // "Xem lại" opens it again; closing gives focus back to it.
    const review = within(card).getByRole('button', { name: 'Xem lại' });
    await user.click(review);
    const again = await findDialog();
    await waitFor(() => {
      expect(within(again).getByRole('button', { name: NO })).toHaveFocus();
    });
    await user.keyboard('{Escape}');
    expect(queryDialog()).not.toBeInTheDocument();
    expect(review).toHaveFocus();
    expect(callsTo(RESPOND)).toHaveLength(0);
  },
  LONG_TEST_MS,
);

test(
  'heart accepts and both sides see the celebration',
  async () => {
    const user = userEvent.setup();
    const matched = datePlan({
      items: [
        ...items,
        chatItem(3, { kind: 'system', author: null, system_code: 'confirmed' }),
      ],
      confirmed_item_id: 'item-2',
    });
    const state = servePlan(asked, {
      [RESPOND]: () => {
        state.plan = matched;
        return matched;
      },
    });
    const view = renderApp(PLAN_PATH);
    const dialog = await findDialog();
    await user.click(within(dialog).getByRole('button', { name: YES }));
    await waitFor(() => {
      expect(queryDialog()).not.toBeInTheDocument();
    });
    expect(callsTo(RESPOND).map((c) => c.json)).toEqual([{ accept: true }]);
    expect(liveRegion()).toHaveTextContent('Đã chốt Bún chả');
    expect(document.querySelector('[data-celebration]')).toHaveTextContent(
      'Chốt kèo! 🎉',
    );
    expect(document.querySelectorAll('[data-heart]')).toHaveLength(8);
    expect(
      within(await chatCard('Bún chả')).getByText('Đã chốt'),
    ).toBeInTheDocument();
    view.unmount();

    // The proposer's phone learns it from the socket.
    const proposer = servePlan(
      datePlan({ items, pending_pick: { ...partnerPick, proposed_by: 'me' } }),
    );
    renderApp(PLAN_PATH);
    await chatCard('Bún chả');
    expect(document.querySelector('[data-celebration]')).toBeNull();
    await act(async () => {
      FakeWebSocket.latest().open();
      await Promise.resolve();
    });
    expect(FakeWebSocket.latest().sent).toHaveLength(1);
    proposer.plan = matched;
    act(() => {
      FakeWebSocket.latest().receive({ type: 'changed' });
    });
    await waitFor(() => {
      expect(liveRegion()).toHaveTextContent('Đã chốt Bún chả');
    });
    expect(document.querySelectorAll('[data-heart]')).toHaveLength(8);
  },
  LONG_TEST_MS,
);

test('cross declines and the overlay closes', async () => {
  const user = userEvent.setup();
  const declined = datePlan({
    items: [
      ...items,
      chatItem(3, {
        kind: 'system',
        author: 'me',
        system_code: 'pick_declined',
      }),
    ],
  });
  const state = servePlan(asked, {
    [RESPOND]: () => {
      state.plan = declined;
      return declined;
    },
  });
  renderApp(PLAN_PATH);
  const dialog = await findDialog();
  await user.click(within(dialog).getByRole('button', { name: NO }));
  await waitFor(() => {
    expect(queryDialog()).not.toBeInTheDocument();
  });
  expect(callsTo(RESPOND).map((c) => c.json)).toEqual([{ accept: false }]);
  expect(await screen.findByText('Bạn muốn xem chỗ khác')).toBeInTheDocument();
  expect(document.querySelector('[data-celebration]')).toBeNull();
  expect(liveRegion().textContent).toBe('');
});

test('answer buttons wait for the answer to be sent', async () => {
  const user = userEvent.setup();
  servePlan(asked, { [RESPOND]: () => never() });
  renderApp(PLAN_PATH);
  const dialog = await findDialog();
  const yes = within(dialog).getByRole('button', { name: YES });
  const no = within(dialog).getByRole('button', { name: NO });
  await user.click(yes);
  await waitFor(() => {
    expect(yes).toHaveAttribute('aria-disabled', 'true');
  });
  expect(no).toHaveAttribute('aria-disabled', 'true');
  await user.click(no);
  await user.click(yes);
  expect(callsTo(RESPOND)).toHaveLength(1);
  expect(dialog).toBeInTheDocument();
});

test(
  'a place hidden meanwhile keeps the pick pending and only ✕ is left',
  async () => {
    const user = userEvent.setup();
    const hidden = datePlan({
      items: [
        items[0],
        placeItem(
          2,
          { name: 'Bún chả', available: false },
          { author: 'partner' },
        ),
      ],
      pending_pick: asked.pending_pick,
    });
    const state = servePlan(asked, {
      [RESPOND]: ({ json }) => {
        if ((json as { accept: boolean }).accept) {
          state.plan = hidden;
          throw new ApiError(409, 'place_unavailable');
        }
        state.plan = datePlan({ items: hidden.items });
        return state.plan;
      },
    });
    renderApp(PLAN_PATH);
    const dialog = await findDialog();
    await user.click(within(dialog).getByRole('button', { name: YES }));
    expect(
      await within(dialog).findByText(
        'Chỗ này tạm ngưng, bạn chọn chỗ khác nhé.',
      ),
    ).toBeInTheDocument();
    // Reloaded: the place is paused, so ♥ is gone; the dialog stays.
    await waitFor(() => {
      expect(
        within(dialog).queryByRole('button', { name: YES }),
      ).not.toBeInTheDocument();
    });
    expect(callsTo(`GET ${PLAN_PATH}`).length).toBeGreaterThanOrEqual(2);
    expect(within(dialog).getByText('Chỗ này tạm ngưng')).toBeInTheDocument();
    expect(screen.getByRole('alertdialog')).toBe(dialog);

    await user.click(within(dialog).getByRole('button', { name: NO }));
    await waitFor(() => {
      expect(queryDialog()).not.toBeInTheDocument();
    });
    expect(callsTo(RESPOND).map((c) => c.json)).toEqual([
      { accept: true },
      { accept: false },
    ]);
  },
  LONG_TEST_MS,
);

test('unavailable pending card offers no ♥ on first load', async () => {
  servePlan(
    datePlan({
      items: [
        placeItem(
          2,
          { name: 'Bún chả', available: false },
          { author: 'partner' },
        ),
      ],
      pending_pick: asked.pending_pick,
    }),
  );
  renderApp(PLAN_PATH);
  const dialog = await findDialog();
  expect(
    within(dialog).queryByRole('button', { name: YES }),
  ).not.toBeInTheDocument();
  expect(within(dialog).getByText('Chỗ này tạm ngưng')).toBeInTheDocument();
  await waitFor(() => {
    expect(within(dialog).getByRole('button', { name: NO })).toHaveFocus();
  });
});

test('a plan closed meanwhile (409 plan_closed) closes the overlay', async () => {
  const user = userEvent.setup();
  const state = servePlan(asked, {
    [RESPOND]: () => {
      state.plan = datePlan({
        items,
        status: 'cancelled',
        cancel_reason: 'unlinked',
      });
      throw new ApiError(409, 'plan_closed');
    },
  });
  renderApp(PLAN_PATH);
  const dialog = await findDialog();
  await user.click(within(dialog).getByRole('button', { name: YES }));
  await waitFor(() => {
    expect(queryDialog()).not.toBeInTheDocument();
  });
  expect(
    await screen.findByText('Đã hủy vì đã hủy liên kết'),
  ).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: 'Xem lại' })).toBeNull();
});

test('404 on answering closes without an error and reloads', async () => {
  const user = userEvent.setup();
  const state = servePlan(asked, {
    [RESPOND]: () => {
      // The partner withdrew it a moment ago.
      state.plan = datePlan({ items });
      throw new ApiError(404, 'not_found');
    },
  });
  renderApp(PLAN_PATH);
  const dialog = await findDialog();
  await user.click(within(dialog).getByRole('button', { name: YES }));
  await waitFor(() => {
    expect(queryDialog()).not.toBeInTheDocument();
  });
  await waitFor(() => {
    expect(callsTo(`GET ${PLAN_PATH}`)).toHaveLength(2);
  });
  const card = await chatCard('Bún chả');
  expect(within(card).queryByText('Bạn chưa trả lời')).toBeNull();
  expect(
    within(card).getByRole('button', { name: 'Chọn chỗ này' }),
  ).toBeInTheDocument();
  for (const alert of screen.queryAllByRole('alert')) {
    expect(alert.textContent).toBe('');
  }
});

test('another error is shown in the dialog, which stays open', async () => {
  const user = userEvent.setup();
  servePlan(asked, {
    [RESPOND]: () => {
      throw new ApiError(0, 'network_error');
    },
  });
  renderApp(PLAN_PATH);
  const dialog = await findDialog();
  await user.click(within(dialog).getByRole('button', { name: YES }));
  const alert = within(dialog).getByRole('alert');
  await waitFor(() => {
    expect(alert.textContent).not.toBe('');
  });
  expect(screen.getByRole('alertdialog')).toBe(dialog);
  expect(within(dialog).getByRole('button', { name: YES })).toHaveAttribute(
    'aria-disabled',
    'false',
  );
});

test(
  'a new pick of the partner opens the overlay again after Escape',
  async () => {
    const user = userEvent.setup();
    const state = servePlan(asked);
    renderApp(PLAN_PATH);
    await findDialog();
    await user.keyboard('{Escape}');
    expect(queryDialog()).not.toBeInTheDocument();

    await act(async () => {
      FakeWebSocket.latest().open();
      await Promise.resolve();
    });
    // The partner withdrew and proposed again (a new pick id).
    state.plan = datePlan({
      items,
      pending_pick: { ...partnerPick, id: 'pick-2', proposed_by: 'partner' },
    });
    act(() => {
      FakeWebSocket.latest().receive({ type: 'changed' });
    });
    expect(await findDialog()).toBeInTheDocument();
  },
  LONG_TEST_MS,
);

test('Escape is ignored while the answer is being sent', async () => {
  const user = userEvent.setup();
  servePlan(asked, { [RESPOND]: () => never() });
  renderApp(PLAN_PATH);
  const dialog = await findDialog();
  await user.click(within(dialog).getByRole('button', { name: YES }));
  await user.keyboard('{Escape}');
  expect(screen.getByRole('alertdialog')).toBe(dialog);
  expect(callsTo(RESPOND)).toHaveLength(1);
});

test('focus cannot leave the dialog', async () => {
  const user = userEvent.setup();
  servePlan(asked);
  renderApp(PLAN_PATH);
  const dialog = await findDialog();
  const no = within(dialog).getByRole('button', { name: NO });
  await waitFor(() => {
    expect(no).toHaveFocus();
  });
  // A tap on the dialog's text keeps focus in the dialog, so Tab and
  // Escape still work.
  await user.click(within(dialog).getByText(ASKS));
  expect(dialog).toHaveFocus();
  await user.tab();
  expect(dialog).toContainElement(document.activeElement as HTMLElement);
  await user.click(within(dialog).getByText(ASKS));
  await user.tab({ shift: true });
  expect(dialog).toContainElement(document.activeElement as HTMLElement);
  // Focus moved outside by other means comes back to ✕.
  act(() => {
    screen.getByRole('button', { name: '+ Thêm chỗ' }).focus();
  });
  expect(no).toHaveFocus();
  await user.click(within(dialog).getByText(ASKS));
  await user.keyboard('{Escape}');
  expect(queryDialog()).not.toBeInTheDocument();
});

test('closing a dialog opened on load puts focus on the card', async () => {
  const user = userEvent.setup();
  servePlan(asked);
  renderApp(PLAN_PATH);
  await findDialog();
  await user.keyboard('{Escape}');
  const card = await chatCard('Bún chả');
  expect(within(card).getByRole('button', { name: 'Xem lại' })).toHaveFocus();
});

test('after ♥ focus goes to "+ Thêm chỗ" when the card has no button', async () => {
  const user = userEvent.setup();
  const matched = datePlan({ items, confirmed_item_id: 'item-2' });
  const state = servePlan(asked, {
    [RESPOND]: () => {
      state.plan = matched;
      return matched;
    },
  });
  renderApp(PLAN_PATH);
  const dialog = await findDialog();
  await user.click(within(dialog).getByRole('button', { name: YES }));
  await waitFor(() => {
    expect(queryDialog()).not.toBeInTheDocument();
  });
  expect(screen.getByRole('button', { name: '+ Thêm chỗ' })).toHaveFocus();
});

test('after ✕ focus goes to the card, which can be picked again', async () => {
  const user = userEvent.setup();
  const declined = datePlan({ items });
  const state = servePlan(asked, {
    [RESPOND]: () => {
      state.plan = declined;
      return declined;
    },
  });
  renderApp(PLAN_PATH);
  const dialog = await findDialog();
  await user.click(within(dialog).getByRole('button', { name: NO }));
  await waitFor(() => {
    expect(queryDialog()).not.toBeInTheDocument();
  });
  const card = await chatCard('Bún chả');
  expect(
    within(card).getByRole('button', { name: 'Chọn chỗ này' }),
  ).toHaveFocus();
});
