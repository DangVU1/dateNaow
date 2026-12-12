import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, renderHook } from '@testing-library/react';
import { createElement, type ReactNode } from 'react';
import type { MockInstance } from 'vitest';
import { refreshAccessToken } from '../../shared/api/client';
import { getAccessToken, setAccessToken } from '../../shared/api/tokenStore';
import { FakeWebSocket } from '../../test/fakeWebSocket';
import { authResponse } from '../../test/fixtures';
import type { AuthResponse } from '../../shared/api/types';
import { datePlanQueryKey } from './api';
import { useDatePlanSocket } from './useDatePlanSocket';

vi.mock('../../shared/api/client', () => ({
  apiFetch: vi.fn(),
  refreshAccessToken: vi.fn(),
}));

const PLAN_ID = 'plan-1';
const WS_URL = `ws://localhost:3000/api/v1/date-plans/${PLAN_ID}/ws`;

/**
 * The next `refreshAccessToken` call waits until the test settles it;
 * `succeed` stores the new token first, as the real one does.
 */
function holdNextRefresh() {
  let settle: (value: AuthResponse | null) => void = () => {};
  vi.mocked(refreshAccessToken).mockImplementationOnce(
    () =>
      new Promise((resolve) => {
        settle = resolve;
      }),
  );
  return {
    succeed: async () => {
      setAccessToken('fresh-token');
      settle(authResponse('an@example.com', 'fresh-token'));
      await flush();
    },
    fail: async () => {
      settle(null);
      await flush();
    },
  };
}

let queryClient: QueryClient;
let invalidate: MockInstance<QueryClient['invalidateQueries']>;

function setup(initial: { enabled: boolean } = { enabled: true }) {
  queryClient = new QueryClient();
  invalidate = vi.spyOn(queryClient, 'invalidateQueries');
  const wrapper = ({ children }: { children: ReactNode }) =>
    createElement(QueryClientProvider, { client: queryClient }, children);
  return renderHook(
    ({ enabled }: { enabled: boolean }) => {
      useDatePlanSocket(PLAN_ID, enabled);
    },
    { wrapper, initialProps: initial },
  );
}

/** How many times the plan was reloaded. */
function planReloads(): number {
  return invalidate.mock.calls.filter(
    ([filters]) =>
      JSON.stringify(filters?.queryKey) ===
      JSON.stringify(datePlanQueryKey(PLAN_ID)),
  ).length;
}

function sockets(): number {
  return FakeWebSocket.instances.length;
}

/** Lets pending promises (the token refresh) settle. */
async function flush() {
  await act(async () => {
    await Promise.resolve();
  });
}

/** Opens the newest socket and lets it authenticate. */
async function openLatest() {
  await act(async () => {
    FakeWebSocket.latest().open();
    await Promise.resolve();
  });
}

function receive(message: unknown) {
  act(() => {
    FakeWebSocket.latest().receive(message);
  });
}

function serverClose(code: number) {
  act(() => {
    FakeWebSocket.latest().serverClose(code);
  });
}

function advance(ms: number) {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

function setVisibility(state: DocumentVisibilityState) {
  Object.defineProperty(document, 'visibilityState', {
    configurable: true,
    get: () => state,
  });
  act(() => {
    document.dispatchEvent(new Event('visibilitychange'));
  });
}

beforeEach(() => {
  vi.useFakeTimers();
  // No jitter: the waits are exactly 1, 2, 4… seconds.
  vi.spyOn(Math, 'random').mockReturnValue(0);
  setAccessToken('in-memory-token');
  vi.mocked(refreshAccessToken).mockImplementation(() => {
    setAccessToken('fresh-token');
    return Promise.resolve(authResponse('an@example.com', 'fresh-token'));
  });
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.clearAllMocks();
  setAccessToken(null);
  Reflect.deleteProperty(document, 'visibilityState');
});

test('socket authenticates with the in-memory token as the first message', async () => {
  setup();
  expect(sockets()).toBe(1);
  expect(FakeWebSocket.latest().url).toBe(WS_URL);
  // Nothing is sent before the connection opens.
  expect(FakeWebSocket.latest().sent).toEqual([]);
  await openLatest();
  expect(FakeWebSocket.latest().sent).toEqual([
    JSON.stringify({ type: 'auth', token: 'in-memory-token' }),
  ]);
  expect(refreshAccessToken).not.toHaveBeenCalled();
});

test('without a token in memory it refreshes before authenticating', async () => {
  setAccessToken(null);
  setup();
  await openLatest();
  await flush();
  expect(refreshAccessToken).toHaveBeenCalledTimes(1);
  expect(FakeWebSocket.latest().sent).toEqual([
    JSON.stringify({ type: 'auth', token: 'fresh-token' }),
  ]);
});

test('a failed refresh sends no token and tries again after a wait', async () => {
  setAccessToken(null);
  vi.mocked(refreshAccessToken)
    .mockResolvedValueOnce(null)
    .mockResolvedValueOnce(null);
  setup();
  await openLatest();
  await flush();
  const socket = FakeWebSocket.latest();
  expect(socket.sent).toEqual([]);
  expect(socket.readyState).toBe(FakeWebSocket.CLOSED);

  // The page keeps trying with the usual growing waits, refreshing first.
  advance(999);
  expect(sockets()).toBe(1);
  advance(1);
  expect(sockets()).toBe(2);
  await openLatest();
  await flush();
  expect(refreshAccessToken).toHaveBeenCalledTimes(2);
  expect(FakeWebSocket.latest().sent).toEqual([]);

  // Still failing: the next wait is longer.
  advance(1999);
  expect(sockets()).toBe(2);
  advance(1);
  expect(sockets()).toBe(3);
  await openLatest();
  await flush();
  expect(refreshAccessToken).toHaveBeenCalledTimes(3);
  expect(FakeWebSocket.latest().sent).toEqual([
    JSON.stringify({ type: 'auth', token: 'fresh-token' }),
  ]);
});

test('coming back to the tab after a failed refresh retries at once', async () => {
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValueOnce(null);
  setup();
  await openLatest();
  await flush();
  expect(sockets()).toBe(1);

  // Back on the tab (e.g. the network is back): tries again without waiting.
  setVisibility('visible');
  expect(sockets()).toBe(2);
  await openLatest();
  await flush();
  expect(refreshAccessToken).toHaveBeenCalledTimes(2);
  expect(FakeWebSocket.latest().sent).toEqual([
    JSON.stringify({ type: 'auth', token: 'fresh-token' }),
  ]);
  // The waiting reconnect was cancelled: no third socket.
  advance(60_000);
  expect(sockets()).toBe(2);
});

test('unmount while the first refresh is pending sends nothing', async () => {
  setAccessToken(null);
  const refresh = holdNextRefresh();
  const hook = setup();
  await openLatest();
  const socket = FakeWebSocket.latest();
  hook.unmount();
  await refresh.succeed();
  expect(socket.sent).toEqual([]);
  expect(socket.closedByClientWith).toBe(1000);
  advance(60_000);
  expect(sockets()).toBe(1);
});

test('changed message refetches the plan', async () => {
  setup();
  await openLatest();
  expect(planReloads()).toBe(0);
  receive({ type: 'changed' });
  expect(planReloads()).toBe(1);
  receive({ type: 'changed' });
  expect(planReloads()).toBe(2);
});

test('unknown and malformed messages are ignored', async () => {
  setup();
  await openLatest();
  receive({ type: 'brand_new' });
  receive('not json {');
  receive('null');
  receive(42);
  expect(planReloads()).toBe(0);
  // The socket is still in use.
  receive({ type: 'changed' });
  expect(planReloads()).toBe(1);
  expect(sockets()).toBe(1);
});

test('reconnects with growing delays and refetches after ready', async () => {
  setup();
  await openLatest();
  receive({ type: 'ready' });
  expect(planReloads()).toBe(1);

  const waits = [1000, 2000, 4000, 8000, 16000, 30000, 30000];
  for (const [index, wait] of waits.entries()) {
    serverClose(1006);
    advance(wait - 1);
    expect(sockets()).toBe(index + 1);
    advance(1);
    expect(sockets()).toBe(index + 2);
  }

  // Back: `ready` reloads the plan and starts the waits again from 1 s.
  await openLatest();
  receive({ type: 'ready' });
  expect(planReloads()).toBe(2);
  serverClose(1006);
  advance(1000);
  expect(sockets()).toBe(waits.length + 2);
});

test('adds up to 500 ms of random jitter to each wait', async () => {
  vi.mocked(Math.random).mockReturnValue(0.999);
  setup();
  await openLatest();
  serverClose(1006);
  advance(1000 + 498);
  expect(sockets()).toBe(1);
  advance(1);
  expect(sockets()).toBe(2);
});

test('a server error (1011) reconnects like a lost connection', async () => {
  setup();
  await openLatest();
  serverClose(1011);
  advance(999);
  expect(sockets()).toBe(1);
  advance(1);
  expect(sockets()).toBe(2);
});

test('stops reconnecting after 4404 and after cancelled', async () => {
  setup();
  await openLatest();
  serverClose(4404);
  // The plan was cancelled or is gone: reloaded so the page shows it.
  expect(planReloads()).toBe(1);
  advance(60_000);
  expect(sockets()).toBe(1);
  // Coming back to the tab does not reconnect either.
  setVisibility('visible');
  advance(60_000);
  expect(sockets()).toBe(1);

  FakeWebSocket.reset();
  setup();
  await openLatest();
  receive({ type: 'cancelled' });
  expect(planReloads()).toBe(1);
  serverClose(4410);
  advance(60_000);
  expect(sockets()).toBe(1);
});

test('4410 alone is final too', async () => {
  setup();
  await openLatest();
  serverClose(4410);
  expect(planReloads()).toBe(1);
  advance(60_000);
  expect(sockets()).toBe(1);
});

test('refreshes the token once after 4401', async () => {
  setup();
  await openLatest();
  serverClose(4401);
  await flush();
  expect(refreshAccessToken).toHaveBeenCalledTimes(1);
  // Reconnects at once with the new token.
  expect(sockets()).toBe(2);
  await openLatest();
  expect(FakeWebSocket.latest().sent).toEqual([
    JSON.stringify({ type: 'auth', token: 'fresh-token' }),
  ]);
  expect(getAccessToken()).toBe('fresh-token');

  // A second 4401 in a row: stop.
  serverClose(4401);
  await flush();
  advance(60_000);
  expect(refreshAccessToken).toHaveBeenCalledTimes(1);
  expect(sockets()).toBe(2);
});

test('a 4401 after a successful ready may refresh again', async () => {
  setup();
  await openLatest();
  serverClose(4401);
  await flush();
  await openLatest();
  receive({ type: 'ready' });
  serverClose(4401);
  await flush();
  expect(refreshAccessToken).toHaveBeenCalledTimes(2);
  expect(sockets()).toBe(3);
});

test('a 4401 whose refresh fails retries after a wait, refreshing first', async () => {
  setup();
  await openLatest();
  vi.mocked(refreshAccessToken).mockResolvedValueOnce(null);
  serverClose(4401);
  await flush();
  expect(refreshAccessToken).toHaveBeenCalledTimes(1);
  advance(999);
  expect(sockets()).toBe(1);
  advance(1);
  expect(sockets()).toBe(2);

  // The token in memory is the rejected one, so it is refreshed before
  // authenticating.
  await openLatest();
  await flush();
  expect(refreshAccessToken).toHaveBeenCalledTimes(2);
  expect(FakeWebSocket.latest().sent).toEqual([
    JSON.stringify({ type: 'auth', token: 'fresh-token' }),
  ]);

  // Rejected again without a `ready` in between: stop.
  serverClose(4401);
  await flush();
  advance(60_000);
  expect(refreshAccessToken).toHaveBeenCalledTimes(2);
  expect(sockets()).toBe(2);
});

test('a 4401 whose refresh fails reconnects at once when the tab comes back', async () => {
  setup();
  await openLatest();
  vi.mocked(refreshAccessToken).mockResolvedValueOnce(null);
  serverClose(4401);
  await flush();
  expect(sockets()).toBe(1);

  setVisibility('visible');
  expect(sockets()).toBe(2);
  await openLatest();
  await flush();
  expect(refreshAccessToken).toHaveBeenCalledTimes(2);
  expect(FakeWebSocket.latest().sent).toEqual([
    JSON.stringify({ type: 'auth', token: 'fresh-token' }),
  ]);
  advance(60_000);
  expect(sockets()).toBe(2);
});

test('coming back to the tab during the refresh after 4401 waits for it', async () => {
  setup();
  await openLatest();
  const refresh = holdNextRefresh();
  serverClose(4401);
  setVisibility('visible');
  // Only the plan is reloaded: no socket with the rejected token.
  expect(planReloads()).toBe(1);
  expect(sockets()).toBe(1);
  await refresh.succeed();
  expect(sockets()).toBe(2);
  await openLatest();
  expect(FakeWebSocket.latest().sent).toEqual([
    JSON.stringify({ type: 'auth', token: 'fresh-token' }),
  ]);
});

test('unmount while the refresh after 4401 is pending opens nothing', async () => {
  const hook = setup();
  await openLatest();
  const refresh = holdNextRefresh();
  serverClose(4401);
  hook.unmount();
  await refresh.succeed();
  advance(60_000);
  expect(sockets()).toBe(1);
});

test('visibilitychange reconnects at once and refetches', async () => {
  setup();
  await openLatest();
  serverClose(1006);
  // Hidden: nothing happens.
  setVisibility('hidden');
  expect(sockets()).toBe(1);
  expect(planReloads()).toBe(0);

  setVisibility('visible');
  expect(planReloads()).toBe(1);
  expect(sockets()).toBe(2);
  // The waiting reconnect was cancelled: no third socket.
  advance(60_000);
  expect(sockets()).toBe(2);

  // While connected, coming back only reloads the plan.
  await openLatest();
  setVisibility('visible');
  expect(planReloads()).toBe(2);
  expect(sockets()).toBe(2);
});

test('unmount closes the socket and stops every timer', async () => {
  const hook = setup();
  await openLatest();
  serverClose(1006);
  advance(1000);
  expect(sockets()).toBe(2);
  const socket = FakeWebSocket.latest();
  hook.unmount();
  expect(socket.closedByClientWith).toBe(1000);
  expect(vi.getTimerCount()).toBe(0);
  advance(60_000);
  setVisibility('visible');
  expect(sockets()).toBe(2);
  expect(planReloads()).toBe(0);
});

test('turning it off closes the socket without reconnecting', async () => {
  const hook = setup();
  await openLatest();
  const socket = FakeWebSocket.latest();
  hook.rerender({ enabled: false });
  expect(socket.closedByClientWith).toBe(1000);
  advance(60_000);
  expect(sockets()).toBe(1);
});

test('does not connect while turned off', () => {
  setup({ enabled: false });
  expect(sockets()).toBe(0);
});
