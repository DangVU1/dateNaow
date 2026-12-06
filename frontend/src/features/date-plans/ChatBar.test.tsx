import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { DatePlanDto } from '../../shared/api/types';
import {
  callsTo,
  datePlan,
  never,
  NOW,
  PLAN_PATH,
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

const EDIT_PLAN = 'Sửa giờ và ngân sách đi chơi';
const EDIT_GIFT = 'Sửa ngân sách quà';
const DATE_LABEL = 'Ngày giờ';
const OUTING_LABEL = 'Ngân sách đi chơi (cho cả hai)';
const GIFT_LABEL = 'Ngân sách quà của bạn';
const QUESTION = 'Hủy buổi hẹn này? Người ấy cũng sẽ thấy buổi hẹn bị hủy.';

/**
 * Serves the plan from a variable the handlers may change, as the server
 * would: `GET` answers the current state.
 */
function servePlan(
  initial: DatePlanDto,
  routes: Record<string, (call: { json: unknown }) => unknown> = {},
) {
  const state = { plan: initial };
  serve({ [`GET ${PLAN_PATH}`]: () => state.plan, ...routes });
  return state;
}

async function findChatBar(name: RegExp | string) {
  return screen.findByRole('heading', { level: 1, name });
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
  'chat bar shows nickname or Người ấy, title and budget',
  async () => {
    servePlan(
      datePlan({ partner_label: 'Bé Mây', outing_budget_vnd: 1500000 }),
    );
    const view = renderApp(PLAN_PATH);
    expect(
      await findChatBar('Bé Mây · Buổi hẹn tối thứ 7 · ngân sách 1,5tr'),
    ).toBeInTheDocument();
    view.unmount();

    servePlan(datePlan());
    renderApp(PLAN_PATH);
    expect(
      await findChatBar('Người ấy · Buổi hẹn tối thứ 7 · ngân sách 500k'),
    ).toBeInTheDocument();
  },
  LONG_TEST_MS,
);

test(
  'editing sends only the changed fields',
  async () => {
    const user = userEvent.setup();
    const state = servePlan(datePlan(), {
      [`PATCH ${PLAN_PATH}`]: ({ json }) => {
        const input = json as {
          starts_at?: string;
          outing_budget_vnd?: number;
        };
        state.plan = {
          ...state.plan,
          ...(input.outing_budget_vnd !== undefined && {
            outing_budget_vnd: input.outing_budget_vnd,
          }),
          ...(input.starts_at !== undefined && {
            starts_at: '2026-12-27T13:00:00Z',
          }),
        };
        return state.plan;
      },
    });
    renderApp(PLAN_PATH);
    await findChatBar(/ngân sách 500k$/);

    // Budget only.
    await user.click(screen.getByRole('button', { name: EDIT_PLAN }));
    expect(screen.getByLabelText(DATE_LABEL)).toHaveValue('2026-12-26T19:30');
    const outing = screen.getByLabelText(OUTING_LABEL);
    expect(outing).toHaveValue('500000');
    await user.clear(outing);
    await user.type(outing, '700000');
    await user.click(screen.getByRole('button', { name: 'Lưu' }));
    expect(await findChatBar(/ngân sách 700k$/)).toBeInTheDocument();
    expect(callsTo(`PATCH ${PLAN_PATH}`).map((c) => c.json)).toEqual([
      { outing_budget_vnd: 700000 },
    ]);
    // The form closed and focus went back to its button.
    expect(screen.queryByLabelText(OUTING_LABEL)).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: EDIT_PLAN })).toHaveFocus();

    // Time only.
    await user.click(screen.getByRole('button', { name: EDIT_PLAN }));
    fireEvent.change(screen.getByLabelText(DATE_LABEL), {
      target: { value: '2026-12-27T20:00' },
    });
    await user.click(screen.getByRole('button', { name: 'Lưu' }));
    expect(await findChatBar(/chủ nhật/)).toBeInTheDocument();
    expect(callsTo(`PATCH ${PLAN_PATH}`).map((c) => c.json)).toEqual([
      { outing_budget_vnd: 700000 },
      { starts_at: '2026-12-27T20:00:00+07:00' },
    ]);

    // Nothing changed: no request, the form just closes.
    await user.click(screen.getByRole('button', { name: EDIT_PLAN }));
    await user.click(screen.getByRole('button', { name: 'Lưu' }));
    expect(screen.queryByLabelText(OUTING_LABEL)).not.toBeInTheDocument();
    expect(callsTo(`PATCH ${PLAN_PATH}`)).toHaveLength(2);
  },
  LONG_TEST_MS,
);

test('editing checks the time and budget before sending', async () => {
  const user = userEvent.setup();
  servePlan(datePlan());
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: EDIT_PLAN }));
  // The current minute (17:00 in Vietnam) is already too early.
  fireEvent.change(screen.getByLabelText(DATE_LABEL), {
    target: { value: '2026-12-06T17:00' },
  });
  const outing = screen.getByLabelText(OUTING_LABEL);
  await user.clear(outing);
  await user.type(outing, '40000');
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  expect(
    screen.getByText('Chọn thời gian sau bây giờ và không quá 1 năm tới.'),
  ).toBeInTheDocument();
  expect(
    screen.getByText('Ngân sách đi chơi từ 50k đến 100tr.'),
  ).toBeInTheDocument();
  expect(screen.getByLabelText(DATE_LABEL)).toHaveFocus();
  expect(callsTo(`PATCH ${PLAN_PATH}`)).toHaveLength(0);
});

test('edit inputs are read-only while saving', async () => {
  const user = userEvent.setup();
  servePlan(datePlan(), { [`PATCH ${PLAN_PATH}`]: () => never() });
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: EDIT_PLAN }));
  const outing = screen.getByLabelText(OUTING_LABEL);
  await user.clear(outing);
  await user.type(outing, '600000');
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  await waitFor(() => {
    expect(outing).toHaveAttribute('readonly');
  });
  expect(screen.getByLabelText(DATE_LABEL)).toHaveAttribute('readonly');
  const save = screen.getByRole('button', { name: 'Lưu' });
  expect(save).toHaveAttribute('aria-disabled', 'true');
  await user.click(save);
  expect(callsTo(`PATCH ${PLAN_PATH}`)).toHaveLength(1);
});

test(
  'gift budget can be set and cleared, and says only you see it',
  async () => {
    const user = userEvent.setup();
    const state = servePlan(datePlan({ my_gift_budget_vnd: null }), {
      [`PUT ${PLAN_PATH}/my-gift-budget`]: ({ json }) => {
        const saved = json as { amount_vnd: number | null };
        state.plan = { ...state.plan, my_gift_budget_vnd: saved.amount_vnd };
        return saved;
      },
    });
    renderApp(PLAN_PATH);
    expect(
      await screen.findByText(
        'Ngân sách quà của bạn: chưa đặt (chỉ mình bạn thấy)',
      ),
    ).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: EDIT_GIFT }));
    await user.type(screen.getByLabelText(GIFT_LABEL), '300000');
    await user.click(screen.getByRole('button', { name: 'Lưu' }));
    expect(
      await screen.findByText(
        'Ngân sách quà của bạn: 300k (chỉ mình bạn thấy)',
      ),
    ).toBeInTheDocument();
    expect(screen.getByRole('button', { name: EDIT_GIFT })).toHaveFocus();

    await user.click(screen.getByRole('button', { name: EDIT_GIFT }));
    const input = screen.getByLabelText(GIFT_LABEL);
    expect(input).toHaveValue('300000');
    await user.clear(input);
    await user.click(screen.getByRole('button', { name: 'Lưu' }));
    expect(
      await screen.findByText(
        'Ngân sách quà của bạn: chưa đặt (chỉ mình bạn thấy)',
      ),
    ).toBeInTheDocument();
    expect(
      callsTo(`PUT ${PLAN_PATH}/my-gift-budget`).map((c) => c.json),
    ).toEqual([{ amount_vnd: 300000 }, { amount_vnd: null }]);
  },
  LONG_TEST_MS,
);

test('gift budget is checked before sending', async () => {
  const user = userEvent.setup();
  servePlan(datePlan());
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: EDIT_GIFT }));
  await user.type(screen.getByLabelText(GIFT_LABEL), '200000000');
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  expect(screen.getByText('Ngân sách quà từ 0 đến 100tr.')).toBeInTheDocument();
  expect(callsTo(`PUT ${PLAN_PATH}/my-gift-budget`)).toHaveLength(0);
});

test('cancel asks first; Escape keeps the plan and returns focus', async () => {
  const user = userEvent.setup();
  servePlan(datePlan());
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: 'Hủy buổi hẹn' }));
  const dialog = screen.getByRole('alertdialog', { name: QUESTION });
  expect(within(dialog).getByRole('button', { name: 'Thôi' })).toHaveFocus();
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Hủy buổi hẹn' })).toHaveFocus();
  expect(callsTo(`DELETE ${PLAN_PATH}`)).toHaveLength(0);
});

test('cancelling makes the plan read-only', async () => {
  const user = userEvent.setup();
  const state = servePlan(datePlan(), {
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
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', {
      name: 'Hủy buổi hẹn',
    }),
  );
  const status = await screen.findByText('Đã hủy');
  expect(status).toHaveFocus();
  expect(screen.queryAllByRole('button')).toHaveLength(0);
});

test('a 404 on cancel counts as cancelled', async () => {
  const user = userEvent.setup();
  const state = servePlan(datePlan(), {
    [`DELETE ${PLAN_PATH}`]: () => {
      state.plan = {
        ...state.plan,
        status: 'cancelled',
        cancel_reason: 'by_user',
      };
      throw new ApiError(404, 'not_found');
    },
  });
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: 'Hủy buổi hẹn' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', {
      name: 'Hủy buổi hẹn',
    }),
  );
  expect(await screen.findByText('Đã hủy')).toBeInTheDocument();
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  for (const alert of screen.queryAllByRole('alert')) {
    expect(alert).toBeEmptyDOMElement();
  }
});

test('the cancel dialog cannot be dismissed while cancelling', async () => {
  const user = userEvent.setup();
  servePlan(datePlan(), { [`DELETE ${PLAN_PATH}`]: () => never() });
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: 'Hủy buổi hẹn' }));
  const dialog = screen.getByRole('alertdialog');
  const confirm = within(dialog).getByRole('button', { name: 'Hủy buổi hẹn' });
  await user.click(confirm);
  await waitFor(() => {
    expect(confirm).toHaveAttribute('aria-disabled', 'true');
  });
  expect(within(dialog).getByRole('button', { name: 'Thôi' })).toHaveAttribute(
    'aria-disabled',
    'true',
  );
  await user.keyboard('{Escape}');
  await user.click(confirm);
  expect(screen.getByRole('alertdialog')).toBeInTheDocument();
  expect(callsTo(`DELETE ${PLAN_PATH}`)).toHaveLength(1);
});

test('an open gift budget form closes when the plan turns read-only', async () => {
  const user = userEvent.setup();
  const state = servePlan(datePlan(), {
    // The partner cancelled meanwhile: the reload finds the plan closed.
    [`PUT ${PLAN_PATH}/my-gift-budget`]: () => {
      state.plan = {
        ...state.plan,
        status: 'cancelled',
        cancel_reason: 'by_user',
      };
      throw new ApiError(409, 'plan_closed');
    },
  });
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: EDIT_GIFT }));
  await user.type(screen.getByLabelText(GIFT_LABEL), '100000');
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  expect(await screen.findByText('Đã hủy')).toBeInTheDocument();
  expect(screen.queryByLabelText(GIFT_LABEL)).not.toBeInTheDocument();
  expect(screen.queryAllByRole('button')).toHaveLength(0);
  expect(
    screen.getByText('Ngân sách quà của bạn: chưa đặt (chỉ mình bạn thấy)'),
  ).toBeInTheDocument();
});

test(
  "editing keeps the partner's change made while the form was open",
  async () => {
    const user = userEvent.setup();
    const state = servePlan(datePlan(), {
      [`PUT ${PLAN_PATH}/my-gift-budget`]: ({ json }) => json,
      [`PATCH ${PLAN_PATH}`]: () => state.plan,
    });
    renderApp(PLAN_PATH);
    await user.click(await screen.findByRole('button', { name: EDIT_PLAN }));
    const planForm = screen.getByRole('form', { name: EDIT_PLAN });
    expect(within(planForm).getByLabelText(OUTING_LABEL)).toHaveValue('500000');

    // Bình raises the budget; a reload (here after the gift budget is saved)
    // brings it into the page while An's form is still open.
    state.plan = { ...state.plan, outing_budget_vnd: 800000 };
    await user.click(screen.getByRole('button', { name: EDIT_GIFT }));
    await user.type(screen.getByLabelText(GIFT_LABEL), '100000');
    await user.click(
      within(screen.getByRole('form', { name: EDIT_GIFT })).getByRole(
        'button',
        {
          name: 'Lưu',
        },
      ),
    );
    expect(await findChatBar(/ngân sách 800k$/)).toBeInTheDocument();

    // An changes only the time.
    fireEvent.change(within(planForm).getByLabelText(DATE_LABEL), {
      target: { value: '2026-12-27T20:00' },
    });
    await user.click(within(planForm).getByRole('button', { name: 'Lưu' }));
    await waitFor(() => {
      expect(callsTo(`PATCH ${PLAN_PATH}`).map((c) => c.json)).toEqual([
        { starts_at: '2026-12-27T20:00:00+07:00' },
      ]);
    });
  },
  LONG_TEST_MS,
);

test('the same gift budget error twice moves focus back to the box', async () => {
  const user = userEvent.setup();
  servePlan(datePlan());
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: EDIT_GIFT }));
  const input = screen.getByLabelText(GIFT_LABEL);
  await user.type(input, 'abc');
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  expect(input).toHaveFocus();
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  expect(input).toHaveFocus();
});
