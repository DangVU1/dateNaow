// Fixtures and a fake API for the date plan page tests. The test file must
// mock `shared/api/client` itself (`vi.mock` is hoisted per file); `serve`
// then answers `apiFetch` by method and path.
import { apiFetch } from '../shared/api/client';
import type {
  ChatItemDto,
  ChatPlaceDto,
  DatePlanDto,
  PlaceCardDto,
} from '../shared/api/types';

/** Sunday 06/12/2026 17:00 in Vietnam: the tests' "now". */
export const NOW = new Date('2026-12-06T10:00:00Z');

/** Saturday 26/12/2026 19:30 in Vietnam. */
export const UPCOMING = '2026-12-26T12:30:00Z';

export const PLAN_ID = 'plan-1';
export const PLAN_PATH = `/date-plans/${PLAN_ID}`;

export function placeCard(overrides: Partial<PlaceCardDto> = {}): PlaceCardDto {
  return {
    id: 'place-1',
    name: 'Cà phê Mây',
    address: '12 Lý Tự Trọng',
    district: 'Quận 1',
    price_min_vnd: 50000,
    price_max_vnd: 80000,
    rating: 4.5,
    category: 'cafe',
    tags: ['yên tĩnh'],
    photo_url: null,
    ...overrides,
  };
}

export function chatPlace(overrides: Partial<ChatPlaceDto> = {}): ChatPlaceDto {
  return { ...placeCard(), available: true, ...overrides };
}

export function chatItem(
  seq: number,
  overrides: Partial<ChatItemDto> = {},
): ChatItemDto {
  return {
    id: `item-${String(seq)}`,
    seq,
    kind: 'quick_reply',
    author: 'me',
    place: null,
    custom: null,
    quick_code: null,
    system_code: null,
    created_at: '2026-12-06T09:00:00Z',
    ...overrides,
  };
}

export function placeItem(
  seq: number,
  place: Partial<ChatPlaceDto> = {},
  overrides: Partial<ChatItemDto> = {},
): ChatItemDto {
  return chatItem(seq, {
    kind: 'place',
    place: chatPlace({ id: `place-${String(seq)}`, ...place }),
    ...overrides,
  });
}

export function datePlan(overrides: Partial<DatePlanDto> = {}): DatePlanDto {
  return {
    id: PLAN_ID,
    mode: 'together',
    starts_at: UPCOMING,
    outing_budget_vnd: 500000,
    status: 'active',
    cancel_reason: null,
    my_gift_budget_vnd: null,
    partner_label: null,
    partner_area: null,
    my_location_set: true,
    partner_location_set: true,
    items: [],
    pending_pick: null,
    confirmed_item_id: null,
    ...overrides,
  };
}

export interface FetchCall {
  method: string;
  path: string;
  json: unknown;
}

type Handler = (call: FetchCall) => unknown;

/**
 * Answers `apiFetch` from `routes`, keyed `"METHOD /path"` (the path
 * without its query string for `GET /places`, whose query is in
 * `call.path`). A handler may return a value, a promise or throw.
 * Unknown requests reject.
 */
export function serve(routes: Record<string, Handler>) {
  vi.mocked(apiFetch).mockImplementation(
    (path: string, options?: { method?: string; json?: unknown }) => {
      const method = options?.method ?? 'GET';
      const call: FetchCall = { method, path, json: options?.json };
      const bare = path.split('?')[0];
      const handler =
        routes[`${method} ${path}`] ?? routes[`${method} ${bare}`];
      if (handler === undefined) {
        return Promise.reject(new Error(`unexpected ${method} ${path}`));
      }
      try {
        return Promise.resolve(handler(call));
      } catch (err) {
        return Promise.reject(
          err instanceof Error ? err : new Error(String(err)),
        );
      }
    },
  );
}

/** Every request sent so far, in order. */
export function fetchCalls(): FetchCall[] {
  return vi.mocked(apiFetch).mock.calls.map(([path, options]) => ({
    method: options?.method ?? 'GET',
    path,
    json: options?.json,
  }));
}

/** The requests matching `"METHOD /path"` (query string included). */
export function callsTo(key: string): FetchCall[] {
  return fetchCalls().filter((call) => `${call.method} ${call.path}` === key);
}

/** A promise that never settles: keeps a request pending in a test. */
export function never<T>(): Promise<T> {
  return new Promise<T>(() => {});
}
