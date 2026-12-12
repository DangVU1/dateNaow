import { queryOptions } from '@tanstack/react-query';
import { apiFetch } from '../../shared/api/client';
import type {
  AddChatItemInput,
  ChatItemDto,
  ConfirmPlaceInput,
  CreateDatePlanInput,
  DatePlanDto,
  DatePlanScope,
  DatePlanSummaryDto,
  GiftBudgetDto,
  LocationInput,
  Paged,
  PendingPickDto,
  PlaceCardDto,
  SuggestionsDto,
  UpdateDatePlanInput,
} from '../../shared/api/types';

/** Page size of the plan list (Task 14); fixed, so it is not in the key. */
export const DATE_PLANS_PER_PAGE = 20;

/** Prefix of every plan list page (any scope or page). */
export const DATE_PLAN_LISTS_KEY = ['date-plans'] as const;

export const datePlansQueryKey = (scope: DatePlanScope, page: number) =>
  [...DATE_PLAN_LISTS_KEY, scope, page] as const;

/**
 * Prefix of every cached plan (any id). Matches neither the lists
 * (`['date-plans', …]`) nor the suggestions (`['date-plan-suggestions', …]`).
 */
export const DATE_PLAN_DETAILS_KEY = ['date-plan'] as const;

/** One plan. Reloading it never touches its suggestions (DECISIONS #46). */
export const datePlanQueryKey = (id: string) =>
  [...DATE_PLAN_DETAILS_KEY, id] as const;

/**
 * Suggestions of one plan. Deliberately not under `datePlanQueryKey`: the
 * plan is reloaded after every action and WebSocket notice, while each
 * suggestions call counts against a limit of 30 per 10 minutes (P44).
 * Invalidate this key explicitly after a change that alters the result:
 * my location, the time, the outing budget or `partner_area` (#46).
 */
export const suggestionsQueryKey = (id: string) =>
  ['date-plan-suggestions', id] as const;

/** Trims `q`, so `' phở '` and `'phở'` (and every blank) share an entry. */
export const placesQueryKey = (q: string, page: number) =>
  ['places', q.trim(), page] as const;

export const areasQueryKey = ['areas'] as const;

const planPath = (id: string) => `/date-plans/${encodeURIComponent(id)}`;

/** `GET /date-plans?scope=&page=&per_page=20`. */
export function listDatePlans(
  scope: DatePlanScope,
  page: number,
): Promise<Paged<DatePlanSummaryDto>> {
  const search = new URLSearchParams({
    scope,
    page: String(page),
    per_page: String(DATE_PLANS_PER_PAGE),
  });
  return apiFetch<Paged<DatePlanSummaryDto>>(
    `/date-plans?${search.toString()}`,
  );
}

/** `POST /date-plans`: the new plan as its creator sees it. */
export function createDatePlan(
  input: CreateDatePlanInput,
): Promise<DatePlanDto> {
  return apiFetch<DatePlanDto>('/date-plans', { method: 'POST', json: input });
}

/** `GET /date-plans/{id}`. 404 for a plan the user may not see (P31). */
export function getDatePlan(id: string): Promise<DatePlanDto> {
  return apiFetch<DatePlanDto>(planPath(id));
}

/** `PATCH /date-plans/{id}`: time, outing budget or partner area. */
export function updateDatePlan(
  id: string,
  input: UpdateDatePlanInput,
): Promise<DatePlanDto> {
  return apiFetch<DatePlanDto>(planPath(id), { method: 'PATCH', json: input });
}

/** `DELETE /date-plans/{id}`: cancels; the plan stays as history. */
export function cancelDatePlan(id: string): Promise<void> {
  return apiFetch<void>(planPath(id), { method: 'DELETE' });
}

/** `PUT /date-plans/{id}/my-gift-budget`. `null` deletes it. */
export function setGiftBudget(
  id: string,
  amountVnd: number | null,
): Promise<GiftBudgetDto> {
  return apiFetch<GiftBudgetDto>(`${planPath(id)}/my-gift-budget`, {
    method: 'PUT',
    json: { amount_vnd: amountVnd },
  });
}

/** Two decimals, about 1.1 km (P33). */
function round2(value: number): number {
  return Math.round(value * 100) / 100;
}

/**
 * `PUT /date-plans/{id}/my-location`. Coordinates are rounded to two
 * decimals here already, so a precise position never leaves the browser
 * (the server rounds again). Sent in the body, never in the URL (P33).
 */
export function setMyLocation(
  id: string,
  location: LocationInput,
): Promise<void> {
  const json: LocationInput =
    'area' in location
      ? { area: location.area }
      : { lat: round2(location.lat), lng: round2(location.lng) };
  return apiFetch<void>(`${planPath(id)}/my-location`, { method: 'PUT', json });
}

/** `GET /date-plans/{id}/suggestions`. 409 `location_required` first. */
export function getSuggestions(id: string): Promise<SuggestionsDto> {
  return apiFetch<SuggestionsDto>(`${planPath(id)}/suggestions`);
}

/** How long fetched suggestions are reused before a remount refetches. */
const SUGGESTIONS_STALE_MS = 5 * 60 * 1000;

/**
 * Query options for suggestions (#46). Every call counts against the limit,
 * even a 409 `location_required`, so a failure is never retried and a
 * window focus does not refetch.
 */
export const suggestionsQueryOptions = (id: string) =>
  queryOptions({
    queryKey: suggestionsQueryKey(id),
    queryFn: () => getSuggestions(id),
    retry: false,
    refetchOnWindowFocus: false,
    staleTime: SUGGESTIONS_STALE_MS,
  });

/** `POST /date-plans/{id}/items`: a place card or a quick reply. */
export function addChatItem(
  id: string,
  input: AddChatItemInput,
): Promise<ChatItemDto> {
  return apiFetch<ChatItemDto>(`${planPath(id)}/items`, {
    method: 'POST',
    json: input,
  });
}

/** `POST /date-plans/{id}/picks`: proposes a place card of this chat. */
export function proposePick(
  id: string,
  itemId: string,
): Promise<PendingPickDto> {
  return apiFetch<PendingPickDto>(`${planPath(id)}/picks`, {
    method: 'POST',
    json: { item_id: itemId },
  });
}

/**
 * `POST /date-plans/{id}/picks/{pickId}/respond`: ♥ (`true`) or ✕. A 404
 * means the pick was withdrawn or answered (`isPickAlreadySettled`).
 */
export function respondToPick(
  id: string,
  pickId: string,
  accept: boolean,
): Promise<DatePlanDto> {
  return apiFetch<DatePlanDto>(
    `${planPath(id)}/picks/${encodeURIComponent(pickId)}/respond`,
    { method: 'POST', json: { accept } },
  );
}

/** `DELETE /date-plans/{id}/picks/{pickId}`: the proposer withdraws it. */
export function withdrawPick(id: string, pickId: string): Promise<void> {
  return apiFetch<void>(`${planPath(id)}/picks/${encodeURIComponent(pickId)}`, {
    method: 'DELETE',
  });
}

/** `POST /date-plans/{id}/confirm`: surprise plans choose a place here. */
export function confirmSurprisePlace(
  id: string,
  input: ConfirmPlaceInput,
): Promise<DatePlanDto> {
  return apiFetch<DatePlanDto>(`${planPath(id)}/confirm`, {
    method: 'POST',
    json: input,
  });
}

/** `GET /places?q=&page=`: visible places by name; a blank `q` is left out. */
export function searchPlaces(
  q: string,
  page: number,
): Promise<Paged<PlaceCardDto>> {
  const search = new URLSearchParams();
  const trimmed = q.trim();
  if (trimmed !== '') search.set('q', trimmed);
  search.set('page', String(page));
  return apiFetch<Paged<PlaceCardDto>>(`/places?${search.toString()}`);
}

/** `GET /areas`: the "Chọn quận" names in display order. */
export function listAreas(): Promise<string[]> {
  return apiFetch<string[]>('/areas');
}

/**
 * The area list never changes while the app runs, so it is fetched once
 * and kept; the app keeps no copy of its own (Task 12).
 */
export const areasQueryOptions = queryOptions({
  queryKey: areasQueryKey,
  queryFn: listAreas,
  staleTime: Infinity,
});
