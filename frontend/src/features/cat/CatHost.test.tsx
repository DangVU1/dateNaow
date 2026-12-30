import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { CatNextDto, DatePlanDto } from '../../shared/api/types';
import {
  findBubble,
  gift,
  giftBubble,
  giftButton,
  idleCat,
  PLAN_KEY,
  PLAN_OCCASION,
  PLANS_PATH,
  planRow,
  plansPage,
  queryBubble,
  reminder,
  serveHome,
  VALENTINE_KEY,
} from '../../test/cat';
import {
  callsTo,
  datePlan,
  never,
  NOW,
  PLAN_ID,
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

const REMINDER =
  'Còn 5 ngày nữa là sinh nhật người ấy, bạn muốn chuẩn bị gì không?';
const UPDATE_QUESTION =
  'Bạn vừa liên kết với người mới. Bạn có muốn cập nhật ghi chú không?';
const ASK_KIND = 'Quà này cho dịp lễ hay đi date thường?';
const VERY_WANTED =
  'Người ấy đang rất muốn có nến thơm đó. Tầm 300k là vừa đẹp!';

/** Lets every answer already given arrive and render. */
async function settle() {
  await act(() => new Promise((r) => setTimeout(r, 20)));
}

/** As a browser sends it: TanStack Query listens on `window`. */
function lookAtTab() {
  document.dispatchEvent(new Event('visibilitychange', { bubbles: true }));
}

function setVisibility(state: DocumentVisibilityState) {
  vi.spyOn(document, 'visibilityState', 'get').mockReturnValue(state);
}

function servePlan(
  plan: DatePlanDto,
  routes: Parameters<typeof serve>[0] = {},
) {
  serve({
    [`GET ${PLAN_PATH}`]: () => plan,
    'POST /cat/next': () => ({ bubble: null }),
    ...routes,
  });
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(NOW);
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('an@example.com'),
  );
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.clearAllMocks();
});

test('note prompts win over gift bubbles on the home page', async () => {
  let prompts = ['update'];
  serveHome(reminder(), {
    'GET /note-prompts': () => ({ prompts }),
    'POST /note-prompts/update/answer': () => {
      prompts = [];
    },
  });
  const user = userEvent.setup();
  renderApp('/');

  const cat = await findBubble();
  expect(within(cat).getByText(UPDATE_QUESTION)).toBeVisible();
  expect(screen.getAllByRole('dialog')).toHaveLength(1);
  await settle();
  expect(callsTo('POST /cat/next')).toHaveLength(0);

  // Answered: the cat stays, with nothing more to say in this visit. The
  // server would count its next bubble as shown.
  await user.click(within(cat).getByRole('button', { name: 'Không' }));
  expect(await idleCat()).toBeVisible();
  expect(queryBubble()).not.toBeInTheDocument();
  expect(screen.getByRole('heading', { level: 1 })).toHaveFocus();
  await settle();
  expect(callsTo('POST /cat/next')).toHaveLength(0);
});

test('the cat waits for the note prompts before it asks what to say', async () => {
  serveHome(reminder(), { 'GET /note-prompts': () => never() });
  renderApp('/');
  expect(await idleCat()).toBeVisible();
  await settle();
  expect(callsTo('POST /cat/next')).toHaveLength(0);
});

test('a flow the user started is not replaced by late note prompts', async () => {
  let answer: (value: unknown) => void = () => {};
  serveHome(null, {
    'GET /note-prompts': () =>
      new Promise((resolve) => {
        answer = resolve;
      }),
  });
  const user = userEvent.setup();
  renderApp('/');
  await user.click(await idleCat());
  await act(async () => {
    answer({ prompts: ['update'] });
    await Promise.resolve();
  });
  await settle();
  expect(within(await findBubble()).getByText(ASK_KIND)).toBeVisible();
  expect(screen.queryByText(UPDATE_QUESTION)).not.toBeInTheDocument();
});

test('the page button starts a gift flow over a waiting note prompt', async () => {
  serveHome(null, { 'GET /note-prompts': () => ({ prompts: ['update'] }) });
  const user = userEvent.setup();
  renderApp('/');
  await screen.findByText(UPDATE_QUESTION);
  await user.click(await giftButton());
  const bubble = await findBubble();
  expect(within(bubble).getByText(ASK_KIND)).toBeVisible();
  expect(screen.getAllByRole('dialog')).toHaveLength(1);
  expect(bubble).toContainElement(document.activeElement as HTMLElement);
});

test.each([false, true])(
  'cat/next is called once per page visit, also under StrictMode, and not while a bubble is open (StrictMode %s)',
  async (strictMode) => {
    serveHome(reminder());
    const user = userEvent.setup();
    const { unmount } = renderApp('/', { strictMode });
    const bubble = await findBubble();
    expect(within(bubble).getByText(REMINDER)).toBeVisible();
    expect(callsTo('POST /cat/next').map((call) => call.json)).toEqual([
      { context: 'home' },
    ]);

    // Back to the tab with the bubble open, then collapsed.
    lookAtTab();
    await user.click(within(bubble).getByText(REMINDER));
    lookAtTab();
    await settle();
    expect(callsTo('POST /cat/next')).toHaveLength(1);

    // Another visit asks again.
    unmount();
    renderApp('/', { strictMode });
    await findBubble();
    expect(callsTo('POST /cat/next')).toHaveLength(2);
  },
);

test('cat/next waits until the tab is looked at', async () => {
  setVisibility('hidden');
  serveHome(reminder());
  renderApp('/');
  await idleCat();
  await settle();
  expect(callsTo('POST /cat/next')).toHaveLength(0);

  setVisibility('visible');
  lookAtTab();
  expect(await findBubble()).toBeVisible();
  expect(callsTo('POST /cat/next')).toHaveLength(1);
});

test.each([
  new ApiError(0, 'network_error'),
  new ApiError(429, 'too_many_requests'),
  new ApiError(500, 'internal'),
])('a failed cat/next stays silent ($code)', async (error) => {
  serveHome(null, {
    'POST /cat/next': () => {
      throw error;
    },
  });
  renderApp('/');
  await waitFor(() => {
    expect(callsTo('POST /cat/next')).toHaveLength(1);
  });
  await settle();
  expect(await idleCat()).toBeVisible();
  expect(queryBubble()).not.toBeInTheDocument();
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  expect(callsTo('POST /cat/next')).toHaveLength(1);
});

test('with nothing to say the cat stays collapsed and tapping it starts a manual ask', async () => {
  serveHome(null);
  const user = userEvent.setup();
  renderApp('/');
  await waitFor(() => {
    expect(callsTo('POST /cat/next')).toHaveLength(1);
  });
  await settle();
  expect(queryBubble()).not.toBeInTheDocument();
  expect(document.body).toHaveFocus();

  await user.click(await idleCat());
  const bubble = await findBubble();
  expect(within(bubble).getByText(ASK_KIND)).toBeVisible();
  expect(bubble).toContainElement(document.activeElement as HTMLElement);
});

test('a late cat/next answer does not replace a flow the user started', async () => {
  let answer: (value: CatNextDto) => void = () => {};
  serveHome(null, {
    'POST /cat/next': () =>
      new Promise<CatNextDto>((resolve) => {
        answer = resolve;
      }),
  });
  const user = userEvent.setup();
  renderApp('/');
  await waitFor(() => {
    expect(callsTo('POST /cat/next')).toHaveLength(1);
  });
  await user.click(await idleCat());
  answer({ bubble: reminder() });
  await settle();
  const bubble = await findBubble();
  expect(within(bubble).getByText(ASK_KIND)).toBeVisible();
  expect(screen.queryByText(REMINDER)).not.toBeInTheDocument();
  // Nor is the bubble mounted again, which would drop its focus.
  expect(bubble).toContainElement(document.activeElement as HTMLElement);
});

test('a late cat/next answer waits behind a note question', async () => {
  let answer: (value: CatNextDto) => void = () => {};
  let prompts: string[] = [];
  serveHome(null, {
    'GET /note-prompts': () => ({ prompts }),
    'POST /note-prompts/refresh/answer': () => {
      prompts = [];
    },
    'POST /cat/next': () =>
      new Promise<CatNextDto>((resolve) => {
        answer = resolve;
      }),
  });
  const user = userEvent.setup();
  renderApp('/');
  await waitFor(() => {
    expect(callsTo('POST /cat/next')).toHaveLength(1);
  });

  // Unlinked elsewhere; the tab is looked at again.
  prompts = ['refresh'];
  lookAtTab();
  await user.click(await screen.findByRole('button', { name: 'Có, làm mới' }));
  const yes = screen.getByRole('button', { name: 'Xóa hết' });
  yes.focus();
  answer({ bubble: reminder() });
  await settle();
  expect(yes).toBeVisible();
  expect(yes).toHaveFocus();
  expect(screen.queryByText(REMINDER)).not.toBeInTheDocument();

  // Answered: the reminder, which the server counts as shown, comes next.
  await user.click(screen.getByRole('button', { name: 'Thôi, giữ lại' }));
  await user.click(screen.getByRole('button', { name: 'Không, giữ nguyên' }));
  expect(await findBubble()).toHaveTextContent(REMINDER);
  expect(screen.getAllByRole('dialog')).toHaveLength(1);

  // And no later note question replaces it.
  prompts = ['update'];
  lookAtTab();
  await settle();
  expect(await findBubble()).toHaveTextContent(REMINDER);
});

test('a note question that loads as the tab is first looked at stays', async () => {
  setVisibility('hidden');
  let prompts: string[] = [];
  serveHome(reminder(), { 'GET /note-prompts': () => ({ prompts }) });
  renderApp('/');
  await idleCat();
  await settle();
  prompts = ['update'];
  vi.setSystemTime(NOW.getTime() + 60_000);
  setVisibility('visible');
  lookAtTab();
  await screen.findByText(UPDATE_QUESTION);
  await settle();
  expect(screen.getByText(UPDATE_QUESTION)).toBeVisible();
  expect(screen.getAllByRole('dialog')).toHaveLength(1);
});

/** Home loaded in a hidden tab; looking at it holds the notes' recheck. */
async function lookWhileNotesReload(
  routes: Parameters<typeof serveHome>[1] = {},
) {
  setVisibility('hidden');
  const held: { resolve: (value: unknown) => void; reject: () => void }[] = [];
  let hold = false;
  serveHome(reminder(), {
    'GET /note-prompts': () =>
      hold
        ? new Promise((resolve, reject) => {
            held.push({
              resolve,
              reject: () => {
                reject(new ApiError(500, 'internal'));
              },
            });
          })
        : { prompts: [] },
    ...routes,
  });
  const view = renderApp('/');
  await idleCat();
  await settle();
  hold = true;
  vi.setSystemTime(NOW.getTime() + 60_000);
  setVisibility('visible');
  lookAtTab();
  await waitFor(() => {
    expect(held).toHaveLength(1);
  });
  return {
    ...view,
    answer: () => {
      held[0].resolve({ prompts: [] });
    },
    fail: async () => {
      held[0].reject();
      // The query client tries once more by itself, a second later.
      await waitFor(
        () => {
          expect(held).toHaveLength(2);
        },
        { timeout: 3000 },
      );
      hold = false;
      held[1].reject();
    },
  };
}

test('cat/next is not called once the page is left during the recheck', async () => {
  const { answer, unmount } = await lookWhileNotesReload();
  unmount();
  answer();
  await settle();
  expect(callsTo('POST /cat/next')).toHaveLength(0);
});

test('cat/next waits for a flow the user started during the recheck', async () => {
  const { answer } = await lookWhileNotesReload({
    'POST /gifts/suggestion': () => ({ suggestion: gift() }),
    'POST /gifts/answer': () => undefined,
  });
  const user = userEvent.setup();
  await user.click(await idleCat());
  answer();
  await settle();
  expect(callsTo('POST /cat/next')).toHaveLength(0);

  await user.click(screen.getByRole('button', { name: 'Date thường' }));
  await user.click(
    await screen.findByRole('button', { name: 'Mình tự lo quà rồi' }),
  );
  await waitFor(() => {
    expect(callsTo('POST /cat/next')).toHaveLength(1);
  });
  expect(await findBubble()).toHaveTextContent(REMINDER);
});

test('a failed recheck is tried again when the tab is next looked at', async () => {
  const { fail } = await lookWhileNotesReload();
  await fail();
  await settle();
  expect(callsTo('POST /cat/next')).toHaveLength(0);
  lookAtTab();
  expect(await findBubble()).toHaveTextContent(REMINDER);
  expect(callsTo('POST /cat/next')).toHaveLength(1);
});

test('the page button waits for the note answer being sent', async () => {
  let failAnswer: (error: Error) => void = () => {};
  serveHome(null, {
    'GET /note-prompts': () => ({ prompts: ['refresh'] }),
    'POST /note-prompts/refresh/answer': () =>
      new Promise((_, reject) => {
        failAnswer = reject;
      }),
  });
  const user = userEvent.setup();
  renderApp('/');
  await user.click(await screen.findByRole('button', { name: 'Có, làm mới' }));
  await user.click(screen.getByRole('button', { name: 'Xóa hết' }));
  await user.click(await giftButton());
  expect(screen.queryByText(ASK_KIND)).not.toBeInTheDocument();
  failAnswer(new ApiError(500, 'internal'));
  expect(
    await screen.findByText('Mèo chưa làm được, bạn thử lại nhé.'),
  ).toBeVisible();

  await user.click(await giftButton());
  expect(await screen.findByText(ASK_KIND)).toBeVisible();
});

test('a bubble that arrives by itself leaves focus alone and is announced', async () => {
  let answer: (value: CatNextDto) => void = () => {};
  serveHome(null, {
    'POST /cat/next': () =>
      new Promise<CatNextDto>((resolve) => {
        answer = resolve;
      }),
  });
  renderApp('/');
  const link = await screen.findByRole('link', { name: 'Buổi hẹn' });
  await waitFor(() => {
    expect(callsTo('POST /cat/next')).toHaveLength(1);
  });
  const region = document.querySelector('[aria-live="polite"]');
  expect(region).toBeEmptyDOMElement();
  link.focus();
  answer({ bubble: reminder() });
  expect(await findBubble()).toBeVisible();
  expect(link).toHaveFocus();
  expect(document.querySelector('[aria-live="polite"]')).toBe(region);
  expect(region).toHaveTextContent(REMINDER);
});

test('focus on the cat moves into the bubble that replaces it', async () => {
  let answer: (value: CatNextDto) => void = () => {};
  serveHome(null, {
    'POST /cat/next': () =>
      new Promise<CatNextDto>((resolve) => {
        answer = resolve;
      }),
  });
  renderApp('/');
  const cat = await idleCat();
  await waitFor(() => {
    expect(callsTo('POST /cat/next')).toHaveLength(1);
  });
  cat.focus();
  answer({ bubble: reminder() });
  const bubble = await findBubble();
  expect(bubble).toContainElement(document.activeElement as HTMLElement);
});

test('a plan bubble on the home page names the plan', async () => {
  serveHome(giftBubble({ budget_required: true, suggestion: null }), {
    [`GET ${PLANS_PATH}`]: () => plansPage([planRow()]),
  });
  renderApp('/');
  expect(
    within(await findBubble()).getByText(
      'Bạn định dành bao nhiêu cho quà buổi hẹn tối thứ 7 này?',
    ),
  ).toBeVisible();
});

test('a plan bubble still shows when the plans cannot be loaded', async () => {
  serveHome(giftBubble({ budget_required: true, suggestion: null }), {
    [`GET ${PLANS_PATH}`]: () => {
      throw new ApiError(500, 'internal');
    },
  });
  renderApp('/');
  expect(
    within(await findBubble()).getByText(
      'Bạn định dành bao nhiêu cho quà buổi hẹn này?',
    ),
  ).toBeVisible();
});

test('manual ask on a date plan page skips the questions', async () => {
  servePlan(datePlan({ my_gift_budget_vnd: 500_000 }), {
    'POST /gifts/suggestion': () => ({ suggestion: gift() }),
  });
  const user = userEvent.setup();
  renderApp(PLAN_PATH);
  await user.click(await giftButton());
  const bubble = await findBubble();
  expect(await within(bubble).findByText(VERY_WANTED)).toBeVisible();
  expect(screen.queryByText(ASK_KIND)).not.toBeInTheDocument();
  expect(callsTo('POST /gifts/suggestion').map((call) => call.json)).toEqual([
    { occasion: PLAN_KEY, restart: true },
  ]);
  expect(bubble).toContainElement(document.activeElement as HTMLElement);
});

test('a date plan page asks for the bubble of its own plan only', async () => {
  servePlan(datePlan(), {
    'POST /cat/next': () => ({
      bubble: giftBubble({ occasion: PLAN_OCCASION }),
    }),
  });
  renderApp(PLAN_PATH);
  expect(within(await findBubble()).getByText(VERY_WANTED)).toBeInTheDocument();
  expect(callsTo('POST /cat/next').map((call) => call.json)).toEqual([
    { context: 'date_plan', plan_id: PLAN_ID },
  ]);
  expect(callsTo('GET /note-prompts')).toHaveLength(0);
});

test('a surprise plan has the cat and the gift button too', async () => {
  servePlan(datePlan({ mode: 'surprise', partner_location_set: null }), {
    'GET /areas': () => [],
    [`GET ${PLAN_PATH}/suggestions`]: () => ({ items: [] }),
    'POST /gifts/suggestion': () => {
      throw new ApiError(409, 'budget_required');
    },
  });
  const user = userEvent.setup();
  renderApp(PLAN_PATH);
  await user.click(await giftButton());
  expect(
    await within(await findBubble()).findByText(
      'Bạn định dành bao nhiêu cho quà buổi hẹn tối thứ 7 này?',
    ),
  ).toBeVisible();
});

test('a past plan keeps the cat but has no gift button', async () => {
  servePlan(datePlan({ starts_at: '2026-12-01T12:00:00Z' }), {
    'POST /gifts/suggestion': () => {
      throw new ApiError(409, 'plan_closed');
    },
  });
  const user = userEvent.setup();
  renderApp(PLAN_PATH);
  const cat = await idleCat();
  expect(
    screen.queryByRole('button', { name: 'Gợi ý quà' }),
  ).not.toBeInTheDocument();
  await user.click(cat);
  expect(
    await within(await findBubble()).findByText(
      'Buổi hẹn này đã qua hoặc đã hủy.',
    ),
  ).toBeVisible();
});

test('cat hides while the pick overlay is open', async () => {
  const items = [placeItem(1, {}, { author: 'partner' })];
  let plan = datePlan({
    items,
    pending_pick: { id: 'pick-1', item_id: 'item-1', proposed_by: 'partner' },
  });
  serve({
    [`GET ${PLAN_PATH}`]: () => plan,
    'POST /cat/next': () => ({ bubble: giftBubble() }),
    [`POST ${PLAN_PATH}/picks/pick-1/respond`]: () => {
      plan = { ...plan, pending_pick: null };
      return plan;
    },
  });
  const user = userEvent.setup();
  renderApp(PLAN_PATH);
  await screen.findByRole('alertdialog');
  await settle();
  expect(document.querySelector('[data-pose]')).toBeNull();
  expect(queryBubble()).not.toBeInTheDocument();
  // Not asked for either: the server would count it as shown.
  expect(callsTo('POST /cat/next')).toHaveLength(0);

  await user.click(screen.getByRole('button', { name: '✕ Không' }));
  expect(await findBubble()).toBeVisible();
});

test('the add place sheet hides the cat and keeps its flow', async () => {
  servePlan(datePlan(), {
    'POST /gifts/suggestion': () => ({ suggestion: gift() }),
    [`GET ${PLAN_PATH}/suggestions`]: () => ({ items: [] }),
  });
  const user = userEvent.setup();
  renderApp(PLAN_PATH);
  await user.click(await giftButton());
  await within(await findBubble()).findByText(VERY_WANTED);
  await user.click(screen.getByRole('button', { name: '+ Thêm chỗ' }));
  expect(document.querySelector('[data-pose]')).toBeNull();
  expect(queryBubble()).not.toBeInTheDocument();
  await user.keyboard('{Escape}');
  expect(within(await findBubble()).getByText(VERY_WANTED)).toBeVisible();
  expect(screen.getByRole('button', { name: '+ Thêm chỗ' })).toHaveFocus();
});

test('a reminder of a holiday does not need the plan list', async () => {
  serveHome(
    reminder({
      occasion: {
        key: VALENTINE_KEY,
        kind: 'holiday',
        holiday: 'valentine',
        date: '2027-02-14',
        plan_id: null,
      },
    }),
  );
  renderApp('/');
  await findBubble();
  expect(callsTo(`GET ${PLANS_PATH}`)).toHaveLength(0);
});
