import { useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { refreshAccessToken } from '../../shared/api/client';
import { getAccessToken } from '../../shared/api/tokenStore';
import { datePlanQueryKey } from './api';

/** Waits before each reconnect in a row; the last one repeats (P42). */
const BACKOFF_MS = [1000, 2000, 4000, 8000, 16000, 30000] as const;
/** Up to this much is added at random to each wait. */
const JITTER_MS = 500;

/** Close codes of the server (P42, #45). */
const BAD_TOKEN = 4401;
const PLAN_NOT_AVAILABLE = 4404;
const PLAN_CANCELLED = 4410;
const NORMAL_CLOSURE = 1000;

/** The `type` of a server message, or `null` when it is not one. */
function messageType(data: unknown): string | null {
  if (typeof data !== 'string') return null;
  try {
    const parsed: unknown = JSON.parse(data);
    if (typeof parsed !== 'object' || parsed === null) return null;
    const type: unknown = (parsed as { type?: unknown }).type;
    return typeof type === 'string' ? type : null;
  } catch {
    return null;
  }
}

/**
 * Live updates of a together plan (P42): the server only says that
 * something changed, and the plan is then fetched again over REST, which
 * stays the source of truth (CLAUDE.md §18). Connected while `enabled`
 * (an upcoming together plan); closed on unmount or when it turns off.
 *
 * - The first message is `{"type":"auth","token"}` with the in-memory
 *   access token (refreshed first when there is none). If a refresh
 *   fails (signed out, or the network failed), the hook reconnects after
 *   the waits below, and each attempt refreshes first.
 * - `ready` and `changed` reload the plan; `ready` also resets the waits.
 *   `cancelled` reloads it and stops.
 * - Close `4401`: refresh the token once and reconnect (a second `4401` in
 *   a row stops); `4404` / `4410`: reload the plan and stop; anything
 *   else (`1011` included, #45): reconnect after 1, 2, 4, 8, 16, then 30 s,
 *   plus up to 0.5 s.
 * - Coming back to the tab reloads the plan and reconnects at once.
 */
export function useDatePlanSocket(planId: string, enabled: boolean): void {
  const queryClient = useQueryClient();

  useEffect(() => {
    if (!enabled) return;
    const queryKey = datePlanQueryKey(planId);
    const url = `${location.origin.replace(/^http/, 'ws')}/api/v1/date-plans/${encodeURIComponent(planId)}/ws`;
    let socket: WebSocket | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let stopped = false;
    // Reconnects since the last `ready`.
    let attempt = 0;
    // A token refresh was tried after a 4401 and no `ready` came since.
    let refreshedAfterBadToken = false;
    // That refresh is still running: nothing may connect meanwhile, or the
    // rejected token would be sent again.
    let refreshing = false;
    // The token in memory was rejected and its refresh failed: the next
    // connection refreshes before authenticating.
    let tokenRejected = false;

    const reloadPlan = (cancelRefetch = true) => {
      void queryClient.invalidateQueries({ queryKey }, { cancelRefetch });
    };

    /** Closes the current socket without reacting to its close event. */
    const drop = () => {
      const current = socket;
      socket = null;
      current?.close(NORMAL_CLOSURE);
    };

    const stop = () => {
      stopped = true;
      clearTimeout(timer);
      timer = undefined;
      drop();
    };

    const scheduleReconnect = () => {
      const wait = BACKOFF_MS[Math.min(attempt, BACKOFF_MS.length - 1)];
      attempt += 1;
      timer = setTimeout(connect, wait + Math.floor(Math.random() * JITTER_MS));
    };

    const authenticate = async (ws: WebSocket) => {
      let token = tokenRejected ? null : getAccessToken();
      if (token === null) {
        token = (await refreshAccessToken())?.access_token ?? null;
        if (token !== null) tokenRejected = false;
      }
      // Closed or replaced while the token was being refreshed.
      if (ws !== socket || ws.readyState !== WebSocket.OPEN) return;
      if (token === null) {
        // Signed out, or the network failed: never send an empty token.
        // Try again after a wait; the next attempt refreshes first.
        drop();
        scheduleReconnect();
        return;
      }
      ws.send(JSON.stringify({ type: 'auth', token }));
    };

    const onMessage = (type: string | null) => {
      if (type === 'ready') {
        attempt = 0;
        refreshedAfterBadToken = false;
        reloadPlan();
      } else if (type === 'changed') {
        reloadPlan();
      } else if (type === 'cancelled') {
        // The server closes with 4410 next.
        stop();
        reloadPlan();
      }
      // Anything else comes from a newer server: ignored.
    };

    const refreshThenReconnect = async () => {
      refreshing = true;
      const refreshed = await refreshAccessToken();
      refreshing = false;
      if (stopped) return;
      if (refreshed === null) {
        // Try again after a wait; the next attempt refreshes first.
        tokenRejected = true;
        scheduleReconnect();
      } else {
        connect();
      }
    };

    const onClose = (code: number) => {
      if (code === PLAN_NOT_AVAILABLE || code === PLAN_CANCELLED) {
        // Cancelled or no longer visible (e.g. cancelled while this phone
        // was offline, so no `cancelled` message came): show it.
        reloadPlan();
        stop();
      } else if (code === BAD_TOKEN) {
        if (refreshedAfterBadToken) {
          stop();
        } else {
          refreshedAfterBadToken = true;
          void refreshThenReconnect();
        }
      } else {
        scheduleReconnect();
      }
    };

    function connect() {
      timer = undefined;
      if (stopped || socket !== null) return;
      const ws = new WebSocket(url);
      socket = ws;
      ws.onopen = () => {
        void authenticate(ws);
      };
      ws.onmessage = (event: MessageEvent) => {
        if (ws === socket) onMessage(messageType(event.data));
      };
      ws.onclose = (event: CloseEvent) => {
        // A socket this hook closed itself (or replaced) is ignored.
        if (ws !== socket) return;
        socket = null;
        onClose(event.code);
      };
    }

    const onVisibilityChange = () => {
      if (stopped || document.visibilityState !== 'visible') return;
      // The query refetches on its own when the tab comes back; this only
      // makes sure it does, without cancelling that request.
      reloadPlan(false);
      if (socket === null && !refreshing) {
        clearTimeout(timer);
        connect();
      }
    };

    connect();
    document.addEventListener('visibilitychange', onVisibilityChange);
    return () => {
      document.removeEventListener('visibilitychange', onVisibilityChange);
      stop();
    };
  }, [planId, enabled, queryClient]);
}
