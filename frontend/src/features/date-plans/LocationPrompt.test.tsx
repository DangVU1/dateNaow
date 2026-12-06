import { screen, waitFor, within } from '@testing-library/react';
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

const PROMPT = 'Cho mèo biết bạn đang ở đâu để gợi ý chỗ gần cả hai.';
const FAILED = 'Không lấy được vị trí. Bạn chọn quận nhé.';
const AREA_LABEL = 'Bạn đang ở quận nào?';
const USE_HERE = 'Dùng vị trí hiện tại';
const PARTNER_LINE =
  'Người ấy chưa chia sẻ vị trí, mèo gợi ý quanh chỗ bạn trước.';

type Success = (position: GeolocationPosition) => void;
type Failure = (error: GeolocationPositionError) => void;

function fakeGeolocation() {
  const getCurrentPosition =
    vi.fn<(ok: Success, fail: Failure, options: PositionOptions) => void>();
  Object.defineProperty(navigator, 'geolocation', {
    value: { getCurrentPosition },
    configurable: true,
  });
  return getCurrentPosition;
}

/** The server: `PUT my-location` marks the location as set. */
function servePlan(
  initial: DatePlanDto,
  routes: Record<string, (call: { json: unknown }) => unknown> = {},
) {
  const state = { plan: initial };
  serve({
    [`GET ${PLAN_PATH}`]: () => state.plan,
    'GET /areas': () => ['Quận 1', 'Quận 3', 'Bình Thạnh'],
    [`PUT ${PLAN_PATH}/my-location`]: () => {
      state.plan = { ...state.plan, my_location_set: true };
      return undefined;
    },
    ...routes,
  });
  return state;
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
  Object.defineProperty(navigator, 'geolocation', {
    value: undefined,
    configurable: true,
  });
});

test('location prompt sends rounded coordinates only after the button is pressed', async () => {
  const user = userEvent.setup();
  const getCurrentPosition = fakeGeolocation();
  servePlan(datePlan({ my_location_set: false }));
  renderApp(PLAN_PATH);
  expect(await screen.findByText(PROMPT)).toBeInTheDocument();
  expect(getCurrentPosition).not.toHaveBeenCalled();

  await user.click(screen.getByRole('button', { name: USE_HERE }));
  expect(getCurrentPosition).toHaveBeenCalledTimes(1);
  const [ok] = getCurrentPosition.mock.calls[0];
  ok({
    coords: { latitude: 10.776889, longitude: 106.700981 },
  } as GeolocationPosition);

  expect(await screen.findByText(/Đã có vị trí của bạn/)).toBeInTheDocument();
  expect(callsTo(`PUT ${PLAN_PATH}/my-location`).map((c) => c.json)).toEqual([
    { lat: 10.78, lng: 106.7 },
  ]);
  expect(screen.queryByText(PROMPT)).not.toBeInTheDocument();
  // Never shown back.
  expect(document.body.textContent).not.toMatch(/10[.,]7|106[.,]7/);
});

test('denied geolocation falls back to the area select', async () => {
  const user = userEvent.setup();
  fakeGeolocation().mockImplementation((_ok, fail) => {
    fail({ code: 1, message: 'denied' } as GeolocationPositionError);
  });
  servePlan(datePlan({ my_location_set: false }));
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: USE_HERE }));
  expect(await screen.findByText(FAILED)).toBeInTheDocument();
  const select = await screen.findByLabelText(AREA_LABEL);
  // Focus moves once the area list has loaded.
  await waitFor(() => {
    expect(select).toHaveFocus();
  });
  await within(select).findByRole('option', { name: 'Quận 3' });
  await user.selectOptions(select, 'Quận 3');
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  expect(await screen.findByText(/Đã có vị trí của bạn/)).toBeInTheDocument();
  expect(callsTo(`PUT ${PLAN_PATH}/my-location`).map((c) => c.json)).toEqual([
    { area: 'Quận 3' },
  ]);
  // The area is not shown back either.
  expect(screen.queryByText('Quận 3')).not.toBeInTheDocument();
});

test('a browser without geolocation also falls back to the area select', async () => {
  const user = userEvent.setup();
  servePlan(datePlan({ my_location_set: false }));
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: USE_HERE }));
  expect(await screen.findByText(FAILED)).toBeInTheDocument();
  expect(screen.getByLabelText(AREA_LABEL)).toBeInTheDocument();
});

test('choosing an area needs a choice', async () => {
  const user = userEvent.setup();
  servePlan(datePlan({ my_location_set: false }));
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: 'Chọn quận' }));
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  expect(
    screen.getByText('Bạn chọn một quận trong danh sách nhé.'),
  ).toBeInTheDocument();
  expect(callsTo(`PUT ${PLAN_PATH}/my-location`)).toHaveLength(0);
});

test('a location outside the city opens the area select', async () => {
  const user = userEvent.setup();
  fakeGeolocation().mockImplementation((ok) => {
    ok({
      coords: { latitude: 21.03, longitude: 105.85 },
    } as GeolocationPosition);
  });
  servePlan(datePlan({ my_location_set: false }), {
    [`PUT ${PLAN_PATH}/my-location`]: () => {
      throw new ApiError(422, 'validation_error', undefined, {
        fields: { lat: ['out_of_range'] },
      });
    },
  });
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: USE_HERE }));
  expect(
    await screen.findByText('Vị trí này nằm ngoài TP.HCM. Bạn chọn quận nhé.'),
  ).toBeInTheDocument();
  expect(screen.getByLabelText(AREA_LABEL)).toBeInTheDocument();
});

test('buttons wait while the location is being saved', async () => {
  const user = userEvent.setup();
  servePlan(datePlan({ my_location_set: false }), {
    [`PUT ${PLAN_PATH}/my-location`]: () => never(),
  });
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: 'Chọn quận' }));
  const select = await screen.findByLabelText(AREA_LABEL);
  await within(select).findByRole('option', { name: 'Quận 1' });
  await user.selectOptions(select, 'Quận 1');
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  const save = screen.getByRole('button', { name: 'Lưu' });
  await waitFor(() => {
    expect(save).toHaveAttribute('aria-disabled', 'true');
  });
  expect(screen.getByRole('button', { name: USE_HERE })).toHaveAttribute(
    'aria-disabled',
    'true',
  );
  await user.click(save);
  expect(callsTo(`PUT ${PLAN_PATH}/my-location`)).toHaveLength(1);
});

test(
  'with a location: a short line to update it, and the partner note',
  async () => {
    const user = userEvent.setup();
    servePlan(
      datePlan({ my_location_set: true, partner_location_set: false }),
      {
        [`GET ${PLAN_PATH}/suggestions`]: () => ({ items: [placeCard()] }),
      },
    );
    renderApp(PLAN_PATH);
    expect(await screen.findByText(/Đã có vị trí của bạn/)).toBeInTheDocument();
    expect(screen.getByText(PARTNER_LINE)).toBeInTheDocument();
    expect(screen.queryByText(PROMPT)).not.toBeInTheDocument();

    // Suggestions once…
    await user.click(screen.getByRole('button', { name: '+ Thêm chỗ' }));
    let sheet = screen.getByRole('dialog', { name: 'Thêm chỗ' });
    await within(sheet).findByRole('article', { name: 'Cà phê Mây' });
    await user.click(within(sheet).getByRole('button', { name: 'Đóng' }));

    // …then a new location makes them stale.
    await user.click(screen.getByRole('button', { name: 'Cập nhật' }));
    await user.click(screen.getByRole('button', { name: 'Chọn quận' }));
    const select = await screen.findByLabelText(AREA_LABEL);
    await within(select).findByRole('option', { name: 'Bình Thạnh' });
    await user.selectOptions(select, 'Bình Thạnh');
    await user.click(screen.getByRole('button', { name: 'Lưu' }));
    await waitFor(() => {
      expect(callsTo(`PUT ${PLAN_PATH}/my-location`)).toHaveLength(1);
    });
    await screen.findByRole('button', { name: 'Cập nhật' });

    await user.click(screen.getByRole('button', { name: '+ Thêm chỗ' }));
    sheet = screen.getByRole('dialog', { name: 'Thêm chỗ' });
    await waitFor(() => {
      expect(callsTo(`GET ${PLAN_PATH}/suggestions`)).toHaveLength(2);
    });
    expect(
      within(sheet).getByRole('article', { name: 'Cà phê Mây' }),
    ).toBeInTheDocument();
  },
  LONG_TEST_MS,
);

test('no partner note once the partner shared a location', async () => {
  servePlan(datePlan({ my_location_set: true, partner_location_set: true }));
  renderApp(PLAN_PATH);
  await screen.findByText(/Đã có vị trí của bạn/);
  expect(screen.queryByText(PARTNER_LINE)).not.toBeInTheDocument();
});

test('a closed plan error reloads the plan', async () => {
  const user = userEvent.setup();
  servePlan(datePlan({ my_location_set: false }), {
    [`PUT ${PLAN_PATH}/my-location`]: () => {
      throw new ApiError(409, 'plan_closed');
    },
  });
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: 'Chọn quận' }));
  const select = await screen.findByLabelText(AREA_LABEL);
  await user.selectOptions(select, 'Quận 1');
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  expect(
    await screen.findByText('Buổi hẹn này đã qua hoặc đã hủy.'),
  ).toBeInTheDocument();
  await waitFor(() => {
    expect(callsTo(`GET ${PLAN_PATH}`)).toHaveLength(2);
  });
});

test('an unanswered location request does not lock the area choice', async () => {
  const user = userEvent.setup();
  // The permission prompt stays unanswered until the test answers it.
  const getCurrentPosition = fakeGeolocation();
  servePlan(datePlan({ my_location_set: false }));
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: USE_HERE }));
  expect(screen.getByRole('button', { name: USE_HERE })).toHaveAttribute(
    'aria-disabled',
    'true',
  );
  const chooseArea = screen.getByRole('button', { name: 'Chọn quận' });
  expect(chooseArea).toHaveAttribute('aria-disabled', 'false');
  await user.click(chooseArea);
  const select = await screen.findByLabelText(AREA_LABEL);
  await user.selectOptions(select, 'Quận 3');

  // A late answer is ignored: the user chose an area instead.
  const [ok] = getCurrentPosition.mock.calls[0];
  ok({
    coords: { latitude: 10.776889, longitude: 106.700981 },
  } as GeolocationPosition);
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  expect(await screen.findByText(/Đã có vị trí của bạn/)).toBeInTheDocument();
  expect(callsTo(`PUT ${PLAN_PATH}/my-location`).map((c) => c.json)).toEqual([
    { area: 'Quận 3' },
  ]);
});

test('an area list that cannot load says so', async () => {
  const user = userEvent.setup();
  servePlan(datePlan({ my_location_set: false }), {
    'GET /areas': () => {
      throw new ApiError(429, 'rate_limited', undefined, {
        retryAfterSecs: 60,
      });
    },
  });
  renderApp(PLAN_PATH);
  await user.click(await screen.findByRole('button', { name: 'Chọn quận' }));
  expect(
    await screen.findByText(
      'Bạn thử nhiều lần quá. Đợi khoảng 1 phút rồi thử lại nhé.',
    ),
  ).toBeInTheDocument();
  expect(screen.queryByLabelText(AREA_LABEL)).not.toBeInTheDocument();
  expect(screen.queryByRole('button', { name: 'Lưu' })).not.toBeInTheDocument();
});
