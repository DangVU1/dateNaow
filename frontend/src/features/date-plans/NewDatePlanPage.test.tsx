import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { apiFetch, refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type {
  CoupleStatus,
  CreateDatePlanInput,
  DatePlanDto,
} from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import { currentLocation, renderApp } from '../../test/renderApp';

vi.mock('../auth/api', () => ({
  login: vi.fn(),
  register: vi.fn(),
  logout: vi.fn(),
}));

// `GET /couple`, `GET /areas` and `POST /date-plans` all go through
// `apiFetch`.
vi.mock('../../shared/api/client', () => ({
  apiFetch: vi.fn(),
  refreshAccessToken: vi.fn(),
  onSessionExpired: vi.fn(() => () => {}),
  waitForPendingRefresh: vi.fn(() => Promise.resolve()),
}));

const AREAS = ['Quận 1', 'Quận 3', 'Bình Thạnh'];

const LINKED: CoupleStatus = {
  status: 'linked',
  partner_email: 'binh@example.com',
  linked_at: '2026-11-27T18:30:00Z',
  anniversary_on: null,
  partner_nickname: null,
};

const SINGLE: CoupleStatus = { status: 'single', invite: null };

const DATE_LABEL = 'Ngày giờ';
const OUTING_LABEL = 'Ngân sách đi chơi (cho cả hai)';
const GIFT_LABEL = 'Ngân sách quà của bạn (không bắt buộc)';
const AREA_LABEL = 'Người ấy ở khu nào? (không bắt buộc)';
const LINK_LINE = 'Liên kết với người ấy để dùng chế độ này';

function created(overrides: Partial<DatePlanDto> = {}): DatePlanDto {
  return {
    id: 'plan-1',
    mode: 'together',
    starts_at: '2026-12-24T12:30:00Z',
    outing_budget_vnd: 500000,
    status: 'active',
    cancel_reason: null,
    my_gift_budget_vnd: 200000,
    partner_label: null,
    partner_area: null,
    my_location_set: false,
    partner_location_set: false,
    items: [],
    pending_pick: null,
    confirmed_item_id: null,
    ...overrides,
  };
}

/**
 * Serves `/couple` and `/areas`; `POST /date-plans` answers with `create`
 * (called with the body sent).
 */
function serve(
  couple: CoupleStatus | (() => CoupleStatus),
  create: (input: CreateDatePlanInput) => Promise<unknown> = () =>
    Promise.resolve(created()),
) {
  vi.mocked(apiFetch).mockImplementation(
    (path: string, options?: { method?: string; json?: unknown }) => {
      if (path === '/couple') {
        return Promise.resolve(
          typeof couple === 'function' ? couple() : couple,
        );
      }
      if (path === '/areas') return Promise.resolve(AREAS);
      if (path === '/date-plans' && options?.method === 'POST') {
        return create(options.json as CreateDatePlanInput);
      }
      return Promise.reject(new Error(`unexpected ${path}`));
    },
  );
}

function postCalls() {
  return vi
    .mocked(apiFetch)
    .mock.calls.filter(
      ([path, options]) => path === '/date-plans' && options?.method === 'POST',
    );
}

async function openForm() {
  return screen.findByRole('form', { name: 'Tạo buổi hẹn' });
}

/** The radios settle once `GET /couple` has answered. */
async function waitForCouple() {
  await waitFor(() => {
    expect(apiFetch).toHaveBeenCalledWith('/couple');
  });
  await openForm();
}

function setDate(value: string) {
  fireEvent.change(screen.getByLabelText(DATE_LABEL), { target: { value } });
}

async function fillValidPlan(user: UserEvent) {
  setDate('2026-12-24T19:30');
  await user.click(screen.getByRole('button', { name: '500k' }));
  await user.click(screen.getByLabelText(GIFT_LABEL));
  await user.paste('200000');
}

beforeEach(() => {
  // Only `Date` is faked, so user-event's timers still run: "now" is
  // 06/12/2026 17:00 in Vietnam.
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date('2026-12-06T10:00:00Z'));
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValue(authResponse());
});

afterEach(() => {
  vi.useRealTimers();
  vi.clearAllMocks();
});

test('the date input allows the next minute to 12 months ahead in Vietnam time', async () => {
  serve(LINKED);
  renderApp('/date-plans/new');
  await openForm();

  const date = screen.getByLabelText(DATE_LABEL);
  expect(date).toHaveAttribute('type', 'datetime-local');
  expect(date).toHaveAttribute('min', '2026-12-06T17:01');
  expect(date).toHaveAttribute('max', '2027-12-06T17:00');
});

test('start time must be after this minute and at most 12 months ahead', async () => {
  serve(LINKED);
  const user = userEvent.setup();
  renderApp('/date-plans/new');
  await waitForCouple();
  await fillValidPlan(user);
  const date = screen.getByLabelText(DATE_LABEL);
  const submit = screen.getByRole('button', { name: 'Tạo buổi hẹn' });

  // The current minute (17:00, now is 17:00:00) is not after now.
  for (const tooEarlyOrLate of ['2026-12-06T17:00', '2027-12-06T17:01']) {
    setDate(tooEarlyOrLate);
    await user.click(submit);
    expect(date).toHaveAccessibleDescription(
      'Chọn thời gian sau bây giờ và không quá 1 năm tới.',
    );
  }
  expect(postCalls()).toHaveLength(0);

  // Exactly 12 months ahead is allowed.
  setDate('2027-12-06T17:00');
  await user.click(submit);
  await waitFor(() => {
    expect(postCalls()).toHaveLength(1);
  });
  expect(postCalls()[0][1]?.json).toMatchObject({
    starts_at: '2027-12-06T17:00:00+07:00',
  });
});

test('the lowest allowed time and budgets are accepted', async () => {
  serve(LINKED);
  const user = userEvent.setup();
  renderApp('/date-plans/new');
  await waitForCouple();

  setDate('2026-12-06T17:01');
  await user.click(screen.getByLabelText(OUTING_LABEL));
  await user.paste('50000');
  await user.click(screen.getByLabelText(GIFT_LABEL));
  await user.paste('0');
  await user.click(screen.getByRole('button', { name: 'Tạo buổi hẹn' }));

  await waitFor(() => {
    expect(postCalls()).toHaveLength(1);
  });
  expect(postCalls()[0][1]?.json).toEqual({
    mode: 'together',
    starts_at: '2026-12-06T17:01:00+07:00',
    outing_budget_vnd: 50000,
    gift_budget_vnd: 0,
  });
});

test('budgets outside 50k-100tr are out of range, however many digits', async () => {
  serve(LINKED);
  const user = userEvent.setup();
  renderApp('/date-plans/new');
  await waitForCouple();
  setDate('2026-12-24T19:30');
  const outing = screen.getByLabelText(OUTING_LABEL);
  const gift = screen.getByLabelText(GIFT_LABEL);
  const submit = screen.getByRole('button', { name: 'Tạo buổi hẹn' });
  const enter = async (input: HTMLElement, text: string) => {
    await user.clear(input);
    await user.click(input);
    await user.paste(text);
  };

  for (const [outingText, giftText] of [
    ['49999', '1000000000'],
    ['1000000000', '1.000.000.000'],
    ['100000001', '100000001'],
  ]) {
    await enter(outing, outingText);
    await enter(gift, giftText);
    await user.click(submit);
    expect(outing).toHaveAccessibleDescription(
      'Ngân sách đi chơi từ 50k đến 100tr.',
    );
    expect(gift).toHaveAccessibleDescription(
      'Ngân sách quà từ 0 đến 100tr. Chỉ mình bạn thấy, người ấy không bao giờ thấy số này.',
    );
  }
  expect(postCalls()).toHaveLength(0);

  await enter(outing, '100000000');
  await enter(gift, '100.000.000');
  await user.click(submit);
  await waitFor(() => {
    expect(postCalls()).toHaveLength(1);
  });
  expect(postCalls()[0][1]?.json).toMatchObject({
    outing_budget_vnd: 100000000,
    gift_budget_vnd: 100000000,
  });
});

test('a together plan refused as not linked never turns into a surprise', async () => {
  let couple: CoupleStatus = LINKED;
  serve(
    () => couple,
    (input) => {
      if (input.mode === 'together') {
        // Bình unlinked a moment ago.
        couple = SINGLE;
        return Promise.reject(new ApiError(409, 'not_linked', 'Not linked'));
      }
      return Promise.resolve(created({ id: 'plan-3', mode: 'surprise' }));
    },
  );
  const user = userEvent.setup();
  renderApp('/date-plans/new');
  await waitForCouple();
  const together = screen.getByRole('radio', { name: 'Cùng chọn' });
  const surprise = screen.getByRole('radio', { name: 'Bất ngờ' });
  await waitFor(() => {
    expect(together).toBeChecked();
  });
  await fillValidPlan(user);
  const submit = screen.getByRole('button', { name: 'Tạo buổi hẹn' });
  await user.click(submit);

  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Chế độ cùng chọn cần liên kết với người ấy trước.',
  );
  await waitFor(() => {
    expect(together).toHaveAttribute('aria-disabled', 'true');
  });
  // No mode is selected for the user.
  expect(together).not.toBeChecked();
  expect(surprise).not.toBeChecked();
  expect(screen.queryByLabelText(AREA_LABEL)).toBeNull();

  // A second press does not send anything: a mode must be chosen first.
  await user.click(submit);
  expect(
    await screen.findByText('Bạn chọn chế độ cho buổi hẹn nhé.'),
  ).toBeInTheDocument();
  expect(surprise).toHaveFocus();
  expect(postCalls()).toHaveLength(1);

  await user.click(surprise);
  expect(screen.queryByText('Bạn chọn chế độ cho buổi hẹn nhé.')).toBeNull();
  await user.click(submit);
  await waitFor(() => {
    expect(currentLocation()).toBe('/date-plans/plan-3');
  });
  expect(postCalls()).toHaveLength(2);
  expect(postCalls()[1][1]?.json).toMatchObject({ mode: 'surprise' });
});

test('together mode is unavailable with a link when not linked', async () => {
  serve(SINGLE);
  const user = userEvent.setup();
  renderApp('/date-plans/new');
  await waitForCouple();

  const together = await screen.findByRole('radio', { name: 'Cùng chọn' });
  await waitFor(() => {
    expect(together).toHaveAttribute('aria-disabled', 'true');
  });
  const surprise = screen.getByRole('radio', { name: 'Bất ngờ' });
  expect(surprise).toBeChecked();
  expect(together).toHaveAccessibleDescription(
    `Hai bạn cùng chọn chỗ trong khung chat ${LINK_LINE}`,
  );
  expect(surprise).toHaveAccessibleDescription(
    'Chỉ mình bạn thấy buổi hẹn này, kể cả ngày giờ',
  );
  expect(screen.getByRole('link', { name: LINK_LINE })).toHaveAttribute(
    'href',
    '/couple',
  );

  await user.click(together);
  expect(together).not.toBeChecked();
  expect(surprise).toBeChecked();
});

test('together is the default once linked', async () => {
  serve(LINKED);
  renderApp('/date-plans/new');
  await waitForCouple();

  const together = await screen.findByRole('radio', { name: 'Cùng chọn' });
  await waitFor(() => {
    expect(together).toBeChecked();
  });
  expect(together).not.toHaveAttribute('aria-disabled', 'true');
  expect(screen.queryByRole('link', { name: LINK_LINE })).toBeNull();
  expect(screen.queryByLabelText(AREA_LABEL)).toBeNull();
});

test('gift budget field says only you can see it', async () => {
  serve(LINKED);
  renderApp('/date-plans/new');
  await openForm();

  expect(screen.getByLabelText(GIFT_LABEL)).toHaveAccessibleDescription(
    'Chỉ mình bạn thấy, người ấy không bao giờ thấy số này.',
  );
});

test('quick buttons fill the outing budget', async () => {
  serve(LINKED);
  const user = userEvent.setup();
  renderApp('/date-plans/new');
  await openForm();

  const outing = screen.getByLabelText(OUTING_LABEL);
  for (const [label, value] of [
    ['300k', '300000'],
    ['1tr', '1000000'],
    ['500k', '500000'],
  ]) {
    await user.click(screen.getByRole('button', { name: label }));
    expect(outing).toHaveValue(value);
    expect(screen.getByRole('button', { name: label })).toHaveAttribute(
      'aria-pressed',
      'true',
    );
  }
  expect(screen.getByRole('button', { name: '300k' })).toHaveAttribute(
    'aria-pressed',
    'false',
  );
});

test('surprise mode shows the partner area select', async () => {
  serve(LINKED, () =>
    Promise.resolve(created({ id: 'plan-2', mode: 'surprise' })),
  );
  const user = userEvent.setup();
  renderApp('/date-plans/new');
  await waitForCouple();
  await waitFor(() => {
    expect(screen.getByRole('radio', { name: 'Cùng chọn' })).toBeChecked();
  });
  expect(screen.queryByLabelText(AREA_LABEL)).toBeNull();

  await user.click(screen.getByRole('radio', { name: 'Bất ngờ' }));
  const area = await screen.findByLabelText(AREA_LABEL);
  await waitFor(() => {
    expect(within(area).getAllByRole('option')).toHaveLength(4);
  });
  fireEvent.change(area, { target: { value: 'Quận 3' } });

  await fillValidPlan(user);
  await user.click(screen.getByRole('button', { name: 'Tạo buổi hẹn' }));

  await waitFor(() => {
    expect(currentLocation()).toBe('/date-plans/plan-2');
  });
  expect(postCalls()).toHaveLength(1);
  expect(postCalls()[0][1]).toEqual({
    method: 'POST',
    json: {
      mode: 'surprise',
      starts_at: '2026-12-24T19:30:00+07:00',
      outing_budget_vnd: 500000,
      gift_budget_vnd: 200000,
      partner_area: 'Quận 3',
    },
  });
});

test('creating a plan navigates to its page', async () => {
  serve(LINKED);
  const user = userEvent.setup();
  renderApp('/date-plans/new');
  await waitForCouple();
  await waitFor(() => {
    expect(screen.getByRole('radio', { name: 'Cùng chọn' })).toBeChecked();
  });

  await fillValidPlan(user);
  await user.click(screen.getByRole('button', { name: 'Tạo buổi hẹn' }));

  await waitFor(() => {
    expect(currentLocation()).toBe('/date-plans/plan-1');
  });
  expect(postCalls()).toHaveLength(1);
  // Vietnam wall time with +07:00, whatever the machine's time zone; no
  // partner area on a together plan.
  expect(postCalls()[0][1]).toEqual({
    method: 'POST',
    json: {
      mode: 'together',
      starts_at: '2026-12-24T19:30:00+07:00',
      outing_budget_vnd: 500000,
      gift_budget_vnd: 200000,
    },
  });
});

test('inputs are read-only while creating', async () => {
  // Never answers: the form stays in its sending state.
  serve(LINKED, () => new Promise(() => {}));
  const user = userEvent.setup();
  renderApp('/date-plans/new');
  await waitForCouple();
  await waitFor(() => {
    expect(screen.getByRole('radio', { name: 'Cùng chọn' })).toBeChecked();
  });
  await fillValidPlan(user);
  const submit = screen.getByRole('button', { name: 'Tạo buổi hẹn' });
  await user.click(submit);

  expect(await screen.findByText('Đang tạo buổi hẹn…')).toBeInTheDocument();
  expect(screen.getByLabelText(DATE_LABEL)).toHaveAttribute('readonly');
  expect(screen.getByLabelText(OUTING_LABEL)).toHaveAttribute('readonly');
  expect(screen.getByLabelText(GIFT_LABEL)).toHaveAttribute('readonly');
  expect(submit).toHaveAttribute('aria-disabled', 'true');
  expect(submit).not.toBeDisabled();
  expect(screen.getByRole('button', { name: '300k' })).toHaveAttribute(
    'aria-disabled',
    'true',
  );
  expect(screen.getByRole('radio', { name: 'Bất ngờ' })).toHaveAttribute(
    'aria-disabled',
    'true',
  );

  // Nothing changes and nothing is sent twice.
  await user.click(screen.getByRole('button', { name: '300k' }));
  expect(screen.getByLabelText(OUTING_LABEL)).toHaveValue('500000');
  await user.click(screen.getByRole('radio', { name: 'Bất ngờ' }));
  expect(screen.getByRole('radio', { name: 'Cùng chọn' })).toBeChecked();
  await user.click(submit);
  expect(postCalls()).toHaveLength(1);
  expect(currentLocation()).toBe('/date-plans/new');
});

test('missing or malformed fields are caught before sending', async () => {
  serve(LINKED);
  const user = userEvent.setup();
  renderApp('/date-plans/new');
  await openForm();

  await user.click(screen.getByRole('button', { name: 'Tạo buổi hẹn' }));
  const date = screen.getByLabelText(DATE_LABEL);
  expect(date).toHaveAccessibleDescription('Bạn chọn ngày giờ nhé.');
  expect(date).toHaveFocus();
  expect(screen.getByLabelText(OUTING_LABEL)).toHaveAccessibleDescription(
    'Bạn nhập ngân sách đi chơi nhé.',
  );

  // Before now, under 50k and a decimal gift budget.
  setDate('2026-12-06T16:59');
  await user.click(screen.getByLabelText(OUTING_LABEL));
  await user.paste('40000');
  await user.click(screen.getByLabelText(GIFT_LABEL));
  await user.paste('1.5');
  await user.click(screen.getByRole('button', { name: 'Tạo buổi hẹn' }));
  expect(date).toHaveAccessibleDescription(
    'Chọn thời gian sau bây giờ và không quá 1 năm tới.',
  );
  expect(screen.getByLabelText(OUTING_LABEL)).toHaveAccessibleDescription(
    'Ngân sách đi chơi từ 50k đến 100tr.',
  );
  expect(screen.getByLabelText(GIFT_LABEL)).toHaveAccessibleDescription(
    'Ngân sách là số nguyên, ví dụ 500000. Chỉ mình bạn thấy, người ấy không bao giờ thấy số này.',
  );
  expect(postCalls()).toHaveLength(0);
});

test('shows server field errors and codes', async () => {
  let answer = new ApiError(422, 'validation_error', 'Invalid', {
    fields: { starts_at: ['out_of_range'], gift_budget_vnd: ['out_of_range'] },
  });
  serve(LINKED, () => Promise.reject(answer));
  const user = userEvent.setup();
  renderApp('/date-plans/new');
  await waitForCouple();
  await waitFor(() => {
    expect(screen.getByRole('radio', { name: 'Cùng chọn' })).toBeChecked();
  });
  await fillValidPlan(user);
  await user.click(screen.getByRole('button', { name: 'Tạo buổi hẹn' }));

  const date = screen.getByLabelText(DATE_LABEL);
  await waitFor(() => {
    expect(date).toHaveAccessibleDescription(
      'Chọn thời gian sau bây giờ và không quá 1 năm tới.',
    );
  });
  expect(date).toHaveFocus();
  expect(screen.getByLabelText(GIFT_LABEL)).toHaveAccessibleDescription(
    'Ngân sách quà từ 0 đến 100tr. Chỉ mình bạn thấy, người ấy không bao giờ thấy số này.',
  );

  // The couple was unlinked meanwhile: 409 `not_linked`.
  answer = new ApiError(409, 'not_linked', 'Not linked');
  await user.click(screen.getByRole('button', { name: 'Tạo buổi hẹn' }));
  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Chế độ cùng chọn cần liên kết với người ấy trước.',
  );
  expect(date).not.toHaveAttribute('aria-invalid', 'true');
  // The couple is fetched again, so the form can show the change.
  await waitFor(() => {
    expect(
      vi.mocked(apiFetch).mock.calls.filter(([path]) => path === '/couple'),
    ).toHaveLength(2);
  });
  expect(currentLocation()).toBe('/date-plans/new');
});

test('new plan page prefills the date from router state and never puts it in the URL', async () => {
  serve(SINGLE);
  renderApp({ pathname: '/date-plans/new', state: { date: '2027-02-14' } });
  await openForm();
  expect(screen.getByLabelText(DATE_LABEL)).toHaveValue('2027-02-14T19:00');
  expect(currentLocation()).toBe('/date-plans/new');
});

test.each([
  ['the address', { pathname: '/date-plans/new', search: '?date=2027-02-14' }],
  ['a malformed state', { pathname: '/date-plans/new', state: { date: 'x' } }],
  ['a state of another shape', { pathname: '/date-plans/new', state: 'x' }],
])('the date stays empty with %s', async (_, entry) => {
  serve(SINGLE);
  renderApp(entry);
  await openForm();
  expect(screen.getByLabelText(DATE_LABEL)).toHaveValue('');
});
