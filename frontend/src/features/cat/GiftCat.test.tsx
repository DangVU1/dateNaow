import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import {
  BIRTHDAY_KEY,
  findBubble,
  gift,
  giftBubble,
  giftButton,
  IDLE_CAT,
  idleCat,
  occasionItem,
  PLAN_KEY,
  PLANS_PATH,
  planRow,
  plansPage,
  queryBubble,
  reminder,
  serveHome,
  VALENTINE,
  VALENTINE_KEY,
  WAITING_CAT,
} from '../../test/cat';
import {
  callsTo,
  datePlan,
  fetchCalls,
  never,
  NOW,
  PLAN_PATH,
  serve,
} from '../../test/datePlans';
import { authResponse } from '../../test/fixtures';
import {
  currentLocation,
  currentLocationState,
  renderApp,
} from '../../test/renderApp';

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

const SUGGESTION = 'POST /gifts/suggestion';
const BUDGET = 'PUT /gifts/budget';
const ANSWER = 'POST /gifts/answer';

const VERY_WANTED =
  'Người ấy đang rất muốn có nến thơm đó. Tầm 300k là vừa đẹp!';
const ASK_KIND = 'Quà này cho dịp lễ hay đi date thường?';
const PLAN_BUDGET_QUESTION =
  'Bạn định dành bao nhiêu cho quà buổi hẹn tối thứ 7 này?';
const EXHAUSTED = 'Mèo hết ý rồi. Bạn thử đổi ngân sách hoặc tự lo quà nhé.';
const RETRY_TEXT = 'Mèo chưa làm được, bạn thử lại nhé.';
const TIRED = 'Mèo hơi mệt, bạn thử lại sau ít phút nhé.';
const PLAN_GONE = 'Buổi hẹn này đã qua hoặc đã hủy.';
const OCCASION_GONE = 'Dịp này không còn nữa, bạn chọn lại nhé.';
const BUDGET_ERROR = 'Bạn nhập từ 0 đến 100tr, ví dụ 500k hoặc 1,5tr nhé.';

async function bubbleButton(name: string) {
  return within(await findBubble()).findByRole('button', { name });
}

function buttonNames() {
  return within(screen.getByRole('dialog', { name: 'Mèo hỏi' }))
    .getAllByRole('button')
    .map((button) => button.textContent);
}

async function press(user: UserEvent, name: string) {
  await user.click(await bubbleButton(name));
}

function bodies(route: string) {
  return callsTo(route).map((call) => call.json);
}

function fail(status: number, code: string) {
  return () => {
    throw new ApiError(status, code);
  };
}

/** A together plan page whose cat has nothing to say by itself. */
function servePlan(
  routes: Parameters<typeof serve>[0] = {},
  budget: number | null = 500_000,
) {
  const state = { plan: datePlan({ my_gift_budget_vnd: budget }) };
  serve({
    [`GET ${PLAN_PATH}`]: () => state.plan,
    'POST /cat/next': () => ({ bubble: null }),
    [SUGGESTION]: () => ({ suggestion: gift() }),
    [ANSWER]: () => undefined,
    ...routes,
  });
  return state;
}

/** Opens the plan page and asks for a gift with its button. */
async function askOnPlan(user: UserEvent) {
  renderApp(PLAN_PATH);
  await user.click(await giftButton());
  return findBubble();
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(NOW);
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValue(authResponse());
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.clearAllMocks();
});

test('early reminder offers create plan, suggest gift and no', async () => {
  serveHome(reminder(), { [ANSWER]: () => undefined });
  const user = userEvent.setup();
  renderApp('/');
  const bubble = await findBubble();
  expect(
    within(bubble).getByText(
      'Còn 5 ngày nữa là sinh nhật người ấy, bạn muốn chuẩn bị gì không?',
    ),
  ).toBeVisible();
  expect(buttonNames()).toEqual(['Tạo buổi hẹn', 'Gợi ý quà', 'Không']);

  await press(user, 'Không');
  expect(await idleCat()).toHaveFocus();
  expect(bodies(ANSWER)).toEqual([
    { occasion: BIRTHDAY_KEY, answer: 'dismiss' },
  ]);
});

test('late reminder with nothing prepared has the same buttons', async () => {
  serveHome(reminder({ stage: 'late', days_left: 3 }));
  renderApp('/');
  expect(
    within(await findBubble()).getByText(
      'Chỉ còn 3 ngày nữa thôi, bạn chưa chuẩn bị gì nè!',
    ),
  ).toBeVisible();
  expect(buttonNames()).toEqual(['Tạo buổi hẹn', 'Gợi ý quà', 'Không']);
});

test('create plan opens the new plan page with the occasion date', async () => {
  serveHome(reminder(), {
    'GET /couple': () => ({ status: 'single', invite: null }),
    'GET /areas': () => [],
  });
  const user = userEvent.setup();
  renderApp('/');
  await press(user, 'Tạo buổi hẹn');
  expect(await screen.findByLabelText('Ngày giờ')).toHaveValue(
    '2026-12-11T19:00',
  );
  expect(currentLocation()).toBe('/date-plans/new');
  expect(currentLocationState()).toEqual({ date: '2026-12-11' });
});

test('late reminder for a prepared occasion asks if you are ready', async () => {
  serveHome(
    reminder({
      stage: 'late',
      days_left: 2,
      prepared: true,
      occasion: VALENTINE,
    }),
    { [ANSWER]: () => undefined },
  );
  const user = userEvent.setup();
  renderApp('/');
  expect(
    within(await findBubble()).getByText(
      'Còn 2 ngày nữa là Valentine, bạn đã sẵn sàng chưa?',
    ),
  ).toBeVisible();
  expect(buttonNames()).toEqual(['Gợi ý quà', 'Sẵn sàng rồi']);
  await press(user, 'Sẵn sàng rồi');
  expect(await idleCat()).toBeVisible();
  expect(bodies(ANSWER)).toEqual([
    { occasion: VALENTINE_KEY, answer: 'ready' },
  ]);
});

test('suggest gift from a reminder is about that occasion', async () => {
  serveHome(reminder(), { [SUGGESTION]: () => ({ suggestion: gift() }) });
  const user = userEvent.setup();
  renderApp('/');
  await press(user, 'Gợi ý quà');
  expect(
    await within(await findBubble()).findByText(VERY_WANTED),
  ).toBeVisible();
  expect(bodies(SUGGESTION)).toEqual([
    { occasion: BIRTHDAY_KEY, restart: true },
  ]);
});

test('first plan bubble asks the budget then shows a suggestion', async () => {
  const state = servePlan(
    {
      'POST /cat/next': () => ({
        bubble: giftBubble({ budget_required: true, suggestion: null }),
      }),
      [BUDGET]: () => {
        state.plan = { ...state.plan, my_gift_budget_vnd: 500_000 };
        return { amount_vnd: 500_000 };
      },
    },
    null,
  );
  const user = userEvent.setup();
  renderApp(PLAN_PATH);
  const bubble = await findBubble();
  expect(within(bubble).getByText(PLAN_BUDGET_QUESTION)).toBeVisible();
  expect(within(bubble).getByText('Chỉ mình bạn thấy')).toBeVisible();
  expect(buttonNames().slice(0, 3)).toEqual(['200k', '500k', '1tr']);

  await press(user, '500k');
  expect(await within(bubble).findByText(VERY_WANTED)).toBeVisible();
  expect(bodies(BUDGET)).toEqual([{ occasion: PLAN_KEY, amount_vnd: 500_000 }]);
  expect(bodies(SUGGESTION)).toEqual([{ occasion: PLAN_KEY, restart: true }]);
  expect(bubble).toContainElement(document.activeElement as HTMLElement);
  // The plan page's own "Ngân sách quà của bạn" follows.
  expect(
    await screen.findByText(/Ngân sách quà của bạn: 500k/),
  ).toBeInTheDocument();
  expect(callsTo(`GET ${PLAN_PATH}`).length).toBeGreaterThan(1);
});

test(
  'the budget box takes short amounts and refuses the rest',
  async () => {
    servePlan(
      {
        [SUGGESTION]: () => {
          if (callsTo(BUDGET).length === 0) fail(409, 'budget_required')();
          return { suggestion: null };
        },
        [BUDGET]: () => ({ amount_vnd: 1_500_000 }),
      },
      null,
    );
    const user = userEvent.setup();
    await askOnPlan(user);
    const box = await screen.findByRole('textbox', { name: 'Số khác' });
    for (const bad of ['', 'abc', '1.5tr', '101tr', '1000000000']) {
      await user.clear(box);
      if (bad !== '') await user.type(box, bad);
      await press(user, 'Gửi');
      expect(box).toHaveAccessibleDescription(BUDGET_ERROR);
      expect(box).toHaveFocus();
    }
    expect(callsTo(BUDGET)).toHaveLength(0);

    await user.clear(box);
    expect(box).not.toHaveAccessibleDescription(BUDGET_ERROR);
    await user.type(box, '1,5tr{Enter}');
    expect(
      await screen.findByText(
        'Mèo chưa tìm được món nào vừa 1,5tr. Bạn thử đổi ngân sách nhé.',
      ),
    ).toBeVisible();
    expect(bodies(BUDGET)).toEqual([
      { occasion: PLAN_KEY, amount_vnd: 1_500_000 },
    ]);
    expect(buttonNames()).toEqual([
      'Đổi ngân sách',
      'Mình tự lo quà rồi',
      'Không tặng quà lần này',
    ]);
  },
  LONG_TEST_MS,
);

test('the budget box is read-only while sending and sends once', async () => {
  servePlan(
    { [SUGGESTION]: fail(409, 'budget_required'), [BUDGET]: () => never() },
    null,
  );
  const user = userEvent.setup();
  await askOnPlan(user);
  const quick = await bubbleButton('200k');
  await user.dblClick(quick);
  await press(user, '1tr');
  expect(bodies(BUDGET)).toEqual([{ occasion: PLAN_KEY, amount_vnd: 200_000 }]);
  expect(quick).toHaveAttribute('aria-disabled', 'true');
  expect(screen.getByRole('textbox', { name: 'Số khác' })).toHaveAttribute(
    'readonly',
  );
});

test('a failed budget keeps the question and what was typed', async () => {
  servePlan(
    {
      [SUGGESTION]: fail(409, 'budget_required'),
      [BUDGET]: fail(500, 'internal'),
    },
    null,
  );
  const user = userEvent.setup();
  const bubble = await askOnPlan(user);
  const box = await screen.findByRole('textbox', { name: 'Số khác' });
  await user.type(box, '300k{Enter}');
  await waitFor(() => {
    expect(within(bubble).getByRole('alert')).toHaveTextContent(RETRY_TEXT);
  });
  expect(within(bubble).getByText(PLAN_BUDGET_QUESTION)).toBeVisible();
  expect(box).toHaveValue('300k');
});

test('suggestion line uses the reason template and never other text', async () => {
  // Fields the server never sends must not reach the page either.
  const leaky = {
    ...gift({
      price: { min_vnd: 200_000, max_vnd: 300_000 },
      reason: { kind: 'liked_tag', tag: 'thư giãn' },
    }),
    wish_text: 'CANARYWISH rất muốn nến thơm',
    wish_id: 'canary-id',
  };
  servePlan({ [SUGGESTION]: () => ({ suggestion: leaky }) });
  const user = userEvent.setup();
  const bubble = await askOnPlan(user);
  expect(
    await within(bubble).findByText(
      'Người ấy từng nói thích thư giãn. Nến thơm tầm 200k-300k là vừa đẹp!',
    ),
  ).toBeVisible();
  expect(bubble).toHaveTextContent(
    /^Bạn có biết\?Người ấy từng nói thích thư giãn\. Nến thơm tầm 200k-300k là vừa đẹp!Chốt món nàyGợi ý khácMình tự lo quà rồiKhông tặng quà lần này$/,
  );
  expect(document.body.innerHTML).not.toMatch(/canary/i);
});

test(
  'another suggestion moves on and exhaustion offers change budget',
  async () => {
    const answers = [gift(), gift({ gift_name: 'Son' }), null];
    servePlan({
      [SUGGESTION]: () => ({ suggestion: answers.shift() ?? null }),
    });
    const user = userEvent.setup();
    const bubble = await askOnPlan(user);
    await within(bubble).findByText(VERY_WANTED);
    await press(user, 'Gợi ý khác');
    expect(
      await within(bubble).findByText(/^Người ấy đang rất muốn có son đó/),
    ).toBeVisible();
    // The pressed button stays usable from the keyboard: focus is inside.
    expect(bubble).toContainElement(document.activeElement as HTMLElement);
    await press(user, 'Gợi ý khác');
    expect(await within(bubble).findByText(EXHAUSTED)).toBeVisible();
    expect(bodies(SUGGESTION)).toEqual([
      { occasion: PLAN_KEY, restart: true },
      { occasion: PLAN_KEY, restart: false },
      { occasion: PLAN_KEY, restart: false },
    ]);
    expect(buttonNames()).toEqual([
      'Đổi ngân sách',
      'Mình tự lo quà rồi',
      'Không tặng quà lần này',
    ]);
    await press(user, 'Đổi ngân sách');
    expect(within(bubble).getByText(PLAN_BUDGET_QUESTION)).toBeVisible();
    expect(bubble).toContainElement(document.activeElement as HTMLElement);
  },
  LONG_TEST_MS,
);

test.each([
  ['Chốt món này', 'chosen'],
  ['Mình tự lo quà rồi', 'self'],
  ['Không tặng quà lần này', 'none'],
])(
  'choose, self and no gift answer and close the bubble (%s)',
  async (label, answer) => {
    servePlan();
    const user = userEvent.setup();
    await askOnPlan(user);
    await user.dblClick(await bubbleButton(label));
    expect(await idleCat()).toHaveFocus();
    expect(queryBubble()).not.toBeInTheDocument();
    expect(bodies(ANSWER)).toEqual([{ occasion: PLAN_KEY, answer }]);
    // Nothing about the plan changed: it is not loaded again.
    expect(callsTo(`GET ${PLAN_PATH}`)).toHaveLength(1);
  },
);

test(
  'manual ask on home asks holiday or casual then lists occasions or plans',
  async () => {
    serveHome(null, {
      'GET /gifts/occasions': () => ({
        items: [
          occasionItem({
            key: BIRTHDAY_KEY,
            kind: 'birthday',
            holiday: null,
            date: '2026-12-11',
            days_left: 5,
          }),
          occasionItem(),
        ],
      }),
      [`GET ${PLANS_PATH}`]: () => plansPage([planRow()]),
      [SUGGESTION]: () => ({ suggestion: gift() }),
    });
    const user = userEvent.setup();
    renderApp('/');
    await user.click(await giftButton());
    const bubble = await findBubble();
    expect(within(bubble).getByText(ASK_KIND)).toBeVisible();
    expect(buttonNames()).toEqual(['Dịp lễ', 'Date thường']);

    await press(user, 'Dịp lễ');
    await within(bubble).findByText('Dịp nào vậy bạn?');
    expect(buttonNames()).toEqual([
      'Sinh nhật người ấy · 11/12 · còn 5 ngày',
      'Valentine · 14/02 · còn 70 ngày',
    ]);
    await press(user, 'Valentine · 14/02 · còn 70 ngày');
    expect(await within(bubble).findByText(VERY_WANTED)).toBeVisible();

    // The page button starts over, also with the bubble open.
    await user.click(screen.getAllByRole('button', { name: 'Gợi ý quà' })[0]);
    expect(within(bubble).getByText(ASK_KIND)).toBeVisible();
    expect(bubble).toContainElement(document.activeElement as HTMLElement);
    await press(user, 'Date thường');
    await within(bubble).findByText('Quà cho buổi hẹn nào?');
    expect(buttonNames()).toEqual([
      'Buổi hẹn tối thứ 7 · 26/12 19:30',
      'Không gắn với buổi hẹn nào',
    ]);
    await press(user, 'Không gắn với buổi hẹn nào');
    expect(await within(bubble).findByText(VERY_WANTED)).toBeVisible();

    await user.click(screen.getAllByRole('button', { name: 'Gợi ý quà' })[0]);
    await press(user, 'Date thường');
    await press(user, 'Buổi hẹn tối thứ 7 · 26/12 19:30');
    expect(await within(bubble).findByText(VERY_WANTED)).toBeVisible();

    expect(bodies(SUGGESTION)).toEqual([
      { occasion: VALENTINE_KEY, restart: true },
      { occasion: 'casual-2026-12-06', restart: true },
      { occasion: PLAN_KEY, restart: true },
    ]);
  },
  LONG_TEST_MS,
);

test('casual without an upcoming plan goes straight on', async () => {
  serveHome(null, { [SUGGESTION]: fail(409, 'budget_required') });
  const user = userEvent.setup();
  renderApp('/');
  await user.click(await idleCat());
  await press(user, 'Date thường');
  expect(
    await within(await findBubble()).findByText(
      'Bạn định dành bao nhiêu cho quà date thường này?',
    ),
  ).toBeVisible();
});

test('a list that cannot be loaded keeps the question', async () => {
  serveHome(null, { 'GET /gifts/occasions': fail(500, 'internal') });
  const user = userEvent.setup();
  renderApp('/');
  await user.click(await idleCat());
  await press(user, 'Dịp lễ');
  const bubble = await findBubble();
  await waitFor(() => {
    expect(within(bubble).getByRole('alert')).toHaveTextContent(RETRY_TEXT);
  });
  expect(within(bubble).getByText(ASK_KIND)).toBeVisible();
});

test('collapsing keeps the suggestion for the next tap', async () => {
  servePlan();
  const user = userEvent.setup();
  await askOnPlan(user);
  await user.click(await within(await findBubble()).findByText(VERY_WANTED));
  expect(queryBubble()).not.toBeInTheDocument();
  const cat = screen.getByRole('button', { name: WAITING_CAT });
  expect(cat).toHaveFocus();
  expect(callsTo(ANSWER)).toHaveLength(0);
  await user.click(cat);
  expect(
    await within(await findBubble()).findByText(VERY_WANTED),
  ).toBeVisible();
  expect(bodies(SUGGESTION)).toHaveLength(1);
});

test('an answer that arrives does not take focus from the page', async () => {
  let answer: (value: unknown) => void = () => {};
  servePlan({
    [SUGGESTION]: () =>
      new Promise((resolve) => {
        answer = resolve;
      }),
  });
  const user = userEvent.setup();
  const bubble = await askOnPlan(user);
  expect(within(bubble).getByText('Mèo đang nghĩ…')).toBeVisible();
  const elsewhere = screen.getByRole('button', { name: '+ Thêm chỗ' });
  elsewhere.focus();
  answer({ suggestion: gift() });
  expect(await within(bubble).findByText(VERY_WANTED)).toBeVisible();
  expect(elsewhere).toHaveFocus();
  // Said aloud instead.
  expect(
    [...document.querySelectorAll('[aria-live="polite"]')].map(
      (region) => region.textContent,
    ),
  ).toContain(VERY_WANTED);
});

/** What the always-rendered live regions hold. */
function announced() {
  return [...document.querySelectorAll('[aria-live="polite"]')].map(
    (region) => region.textContent,
  );
}

test('an answer is said aloud when focus already waits on the text', async () => {
  servePlan();
  const user = userEvent.setup();
  const bubble = await askOnPlan(user);
  expect(await within(bubble).findByText(VERY_WANTED)).toBeVisible();
  expect(bubble).toContainElement(document.activeElement as HTMLElement);
  expect(announced()).toContain(VERY_WANTED);

  // From a button, focus moves to the text, which reads it: not twice.
  await press(user, 'Gợi ý khác');
  await waitFor(() => {
    expect(announced()).not.toContain(VERY_WANTED);
  });
});

test('starting over drops the answer still on its way', async () => {
  const answers: ((value: unknown) => void)[] = [];
  serveHome(reminder(), {
    [SUGGESTION]: () =>
      new Promise((resolve) => {
        answers.push(resolve);
      }),
  });
  const user = userEvent.setup();
  renderApp('/');
  await press(user, 'Gợi ý quà');
  await user.click(await giftButton());
  await press(user, 'Date thường');
  await waitFor(() => {
    expect(answers).toHaveLength(2);
  });
  const bubble = await findBubble();
  answers[1]({ suggestion: gift({ gift_name: 'Son' }) });
  await within(bubble).findByText(/muốn có son đó/);
  answers[0]({ suggestion: gift() });
  await act(() => new Promise((r) => setTimeout(r, 20)));
  expect(within(bubble).getByText(/muốn có son đó/)).toBeVisible();
});

test('asking again on a plan page while the cat thinks sends nothing more', async () => {
  servePlan({ [SUGGESTION]: () => never() });
  const user = userEvent.setup();
  const bubble = await askOnPlan(user);
  await user.click(within(bubble).getByText('Mèo đang nghĩ…'));
  expect(queryBubble()).not.toBeInTheDocument();
  await user.click(await giftButton());
  expect(await findBubble()).toContainElement(
    document.activeElement as HTMLElement,
  );
  expect(bodies(SUGGESTION)).toHaveLength(1);
});

test('a budget saved after the user moved on asks for no suggestion', async () => {
  let saved: (value: unknown) => void = () => {};
  let asked = 0;
  servePlan(
    {
      [SUGGESTION]: () => {
        asked += 1;
        if (asked === 1) fail(409, 'budget_required')();
        return { suggestion: gift() };
      },
      [BUDGET]: () =>
        new Promise((resolve) => {
          saved = resolve;
        }),
    },
    null,
  );
  const user = userEvent.setup();
  const bubble = await askOnPlan(user);
  await press(user, '500k');
  await user.click(await giftButton());
  expect(await within(bubble).findByText(VERY_WANTED)).toBeVisible();
  const loads = callsTo(`GET ${PLAN_PATH}`).length;
  saved({ amount_vnd: 500_000 });
  // The budget itself is kept: the plan shows it.
  await waitFor(() => {
    expect(callsTo(`GET ${PLAN_PATH}`).length).toBeGreaterThan(loads);
  });
  await act(() => new Promise((r) => setTimeout(r, 20)));
  expect(bodies(SUGGESTION)).toHaveLength(2);
});

test('collapsed while the cat thinks, it stays collapsed with the answer', async () => {
  let answer: (value: unknown) => void = () => {};
  servePlan({
    [SUGGESTION]: () =>
      new Promise((resolve) => {
        answer = resolve;
      }),
  });
  const user = userEvent.setup();
  const bubble = await askOnPlan(user);
  await user.click(within(bubble).getByText('Mèo đang nghĩ…'));
  answer({ suggestion: gift() });
  await act(() => new Promise((r) => setTimeout(r, 20)));
  expect(queryBubble()).not.toBeInTheDocument();
  await user.click(screen.getByRole('button', { name: WAITING_CAT }));
  expect(within(await findBubble()).getByText(VERY_WANTED)).toBeVisible();
});

test('closing by an answer leaves focus elsewhere on the page alone', async () => {
  let answered: (value: unknown) => void = () => {};
  servePlan({
    [ANSWER]: () =>
      new Promise((resolve) => {
        answered = resolve;
      }),
  });
  const user = userEvent.setup();
  await askOnPlan(user);
  await press(user, 'Chốt món này');
  const elsewhere = screen.getByRole('button', { name: '+ Thêm chỗ' });
  elsewhere.focus();
  answered(undefined);
  await waitFor(() => {
    expect(queryBubble()).not.toBeInTheDocument();
  });
  expect(elsewhere).toHaveFocus();
});

test.each([
  [409, 'plan_closed'],
  [404, 'not_found'],
])('a plan that is gone says so and closes (%s %s)', async (status, code) => {
  servePlan({ [SUGGESTION]: fail(status, code) });
  const user = userEvent.setup();
  const bubble = await askOnPlan(user);
  expect(await within(bubble).findByText(PLAN_GONE)).toBeVisible();
  expect(buttonNames()).toEqual(['Đóng']);
  // The page shows an outdated plan: it is loaded again.
  await waitFor(() => {
    expect(callsTo(`GET ${PLAN_PATH}`)).toHaveLength(2);
  });
  await press(user, 'Đóng');
  expect(screen.getByRole('button', { name: IDLE_CAT })).toHaveFocus();
});

test('an occasion that is gone says so, and a tap starts over', async () => {
  serveHome(reminder(), { [ANSWER]: fail(404, 'not_found') });
  const user = userEvent.setup();
  renderApp('/');
  await press(user, 'Không');
  await user.click(await screen.findByText(OCCASION_GONE));
  await user.click(await idleCat());
  expect(await screen.findByText(ASK_KIND)).toBeVisible();
});

test('no_suggestion on a choice loads the suggestion again', async () => {
  servePlan({ [ANSWER]: fail(409, 'no_suggestion') });
  const user = userEvent.setup();
  const bubble = await askOnPlan(user);
  await press(user, 'Chốt món này');
  await waitFor(() => {
    expect(bodies(SUGGESTION)).toEqual([
      { occasion: PLAN_KEY, restart: true },
      { occasion: PLAN_KEY, restart: true },
    ]);
  });
  expect(within(bubble).getByText(VERY_WANTED)).toBeVisible();
});

test('too many requests and other errors can be tried again', async () => {
  const errors = [new ApiError(429, 'too_many_requests'), new Error('boom')];
  servePlan({
    [SUGGESTION]: () => {
      const error = errors.shift();
      if (error !== undefined) throw error;
      return { suggestion: gift() };
    },
  });
  const user = userEvent.setup();
  const bubble = await askOnPlan(user);
  const alert = within(bubble).getByRole('alert');
  await waitFor(() => {
    expect(alert).toHaveTextContent(TIRED);
  });
  await press(user, 'Thử lại');
  // The pressed button is gone at once: focus moved to the text.
  expect(bubble).toContainElement(document.activeElement as HTMLElement);
  await waitFor(() => {
    expect(alert).toHaveTextContent(RETRY_TEXT);
  });
  await press(user, 'Thử lại');
  expect(await within(bubble).findByText(VERY_WANTED)).toBeVisible();
  expect(alert).toBeEmptyDOMElement();
});

test('a failed answer keeps the suggestion', async () => {
  servePlan({ [ANSWER]: fail(429, 'too_many_requests') });
  const user = userEvent.setup();
  const bubble = await askOnPlan(user);
  await press(user, 'Chốt món này');
  await waitFor(() => {
    expect(within(bubble).getByRole('alert')).toHaveTextContent(TIRED);
  });
  expect(within(bubble).getByText(VERY_WANTED)).toBeVisible();
});

test('occasion keys stay out of every address and of the console', async () => {
  const logs = (['log', 'info', 'warn', 'error', 'debug'] as const).map(
    (level) => vi.spyOn(console, level).mockImplementation(() => {}),
  );
  let asked = false;
  serveHome(reminder(), {
    [SUGGESTION]: () => {
      if (!asked) {
        asked = true;
        fail(409, 'budget_required')();
      }
      return { suggestion: gift() };
    },
    [BUDGET]: () => ({ amount_vnd: 500_000 }),
    [ANSWER]: fail(500, 'internal'),
  });
  const user = userEvent.setup();
  renderApp('/');
  await press(user, 'Gợi ý quà');
  await press(user, '500k');
  await press(user, 'Chốt món này');
  await screen.findByText(RETRY_TEXT);
  expect(bodies(ANSWER)).toEqual([
    { occasion: BIRTHDAY_KEY, answer: 'chosen' },
  ]);
  for (const { path } of fetchCalls()) {
    expect(path).not.toMatch(/birthday|2026/);
  }
  expect(currentLocation()).toBe('/');
  for (const log of logs) expect(log).not.toHaveBeenCalled();
});
