import { QueryClient } from '@tanstack/react-query';
import { apiFetch } from '../../shared/api/client';
import {
  addChatItem,
  areasQueryKey,
  areasQueryOptions,
  cancelDatePlan,
  confirmSurprisePlace,
  createDatePlan,
  datePlanQueryKey,
  datePlansQueryKey,
  DATE_PLANS_PER_PAGE,
  getDatePlan,
  getSuggestions,
  listAreas,
  listDatePlans,
  placesQueryKey,
  proposePick,
  respondToPick,
  searchPlaces,
  setGiftBudget,
  setMyLocation,
  suggestionsQueryKey,
  suggestionsQueryOptions,
  updateDatePlan,
  withdrawPick,
} from './api';

vi.mock('../../shared/api/client', () => ({
  apiFetch: vi.fn(() => Promise.resolve(undefined)),
}));

afterEach(() => {
  vi.clearAllMocks();
});

const ID = '01936f3a-1b2c-7d4e-8f00-112233445566';
const PICK = '01936f3a-1b2c-7d4e-8f00-aabbccddeeff';

test('query keys have the agreed shapes', () => {
  expect(datePlansQueryKey('upcoming', 1)).toEqual([
    'date-plans',
    'upcoming',
    1,
  ]);
  expect(datePlansQueryKey('past', 3)).toEqual(['date-plans', 'past', 3]);
  expect(datePlanQueryKey(ID)).toEqual(['date-plan', ID]);
  expect(suggestionsQueryKey(ID)).toEqual(['date-plan-suggestions', ID]);
  expect(placesQueryKey('phở', 2)).toEqual(['places', 'phở', 2]);
  expect(areasQueryKey).toEqual(['areas']);
});

test('reloading a plan does not refetch its rate-limited suggestions', async () => {
  const client = new QueryClient();
  client.setQueryData(datePlanQueryKey(ID), {});
  client.setQueryData(suggestionsQueryKey(ID), { places: [] });
  await client.invalidateQueries({ queryKey: datePlanQueryKey(ID) });
  await client.cancelQueries({ queryKey: datePlanQueryKey(ID) });
  expect(client.getQueryState(datePlanQueryKey(ID))?.isInvalidated).toBe(true);
  expect(client.getQueryState(suggestionsQueryKey(ID))?.isInvalidated).toBe(
    false,
  );
  client.clear();
});

test('suggestions never retry and do not refetch on focus', async () => {
  const options = suggestionsQueryOptions(ID);
  expect(options.queryKey).toEqual(suggestionsQueryKey(ID));
  expect(options.retry).toBe(false);
  expect(options.refetchOnWindowFocus).toBe(false);
  expect(options.staleTime).toBe(5 * 60 * 1000);
  await options.queryFn?.({} as never);
  expect(apiFetch).toHaveBeenLastCalledWith(`/date-plans/${ID}/suggestions`);
});

test('places query key trims q so a blank search shares one entry', () => {
  expect(placesQueryKey('  phở ', 1)).toEqual(placesQueryKey('phở', 1));
  expect(placesQueryKey('   ', 1)).toEqual(placesQueryKey('', 1));
});

test('areas are fetched once and never go stale', async () => {
  expect(areasQueryOptions.queryKey).toEqual(['areas']);
  expect(areasQueryOptions.staleTime).toBe(Infinity);
  await listAreas();
  expect(apiFetch).toHaveBeenCalledWith('/areas');
});

test('listDatePlans sends scope, page and the fixed page size', async () => {
  await listDatePlans('past', 2);
  expect(apiFetch).toHaveBeenCalledWith(
    `/date-plans?scope=past&page=2&per_page=${String(DATE_PLANS_PER_PAGE)}`,
  );
  expect(DATE_PLANS_PER_PAGE).toBe(20);
});

test('createDatePlan posts the body', async () => {
  const input = {
    mode: 'surprise' as const,
    starts_at: '2026-12-12T19:00:00+07:00',
    outing_budget_vnd: 500000,
    gift_budget_vnd: 300000,
    partner_area: 'Quận 3',
  };
  await createDatePlan(input);
  expect(apiFetch).toHaveBeenCalledWith('/date-plans', {
    method: 'POST',
    json: input,
  });
});

test('plan id and pick id are encoded in the path', async () => {
  await getDatePlan('a/b?c');
  expect(apiFetch).toHaveBeenCalledWith('/date-plans/a%2Fb%3Fc');
  await withdrawPick('a/b', 'p?q');
  expect(apiFetch).toHaveBeenLastCalledWith('/date-plans/a%2Fb/picks/p%3Fq', {
    method: 'DELETE',
  });
});

test('update, cancel and gift budget use their methods and bodies', async () => {
  await updateDatePlan(ID, { outing_budget_vnd: 600000, partner_area: null });
  expect(apiFetch).toHaveBeenLastCalledWith(`/date-plans/${ID}`, {
    method: 'PATCH',
    json: { outing_budget_vnd: 600000, partner_area: null },
  });

  await cancelDatePlan(ID);
  expect(apiFetch).toHaveBeenLastCalledWith(`/date-plans/${ID}`, {
    method: 'DELETE',
  });

  await setGiftBudget(ID, null);
  expect(apiFetch).toHaveBeenLastCalledWith(
    `/date-plans/${ID}/my-gift-budget`,
    { method: 'PUT', json: { amount_vnd: null } },
  );
});

test('setMyLocation rounds coordinates to two decimals before sending', async () => {
  await setMyLocation(ID, { lat: 10.776889, lng: 106.700806 });
  expect(apiFetch).toHaveBeenLastCalledWith(`/date-plans/${ID}/my-location`, {
    method: 'PUT',
    json: { lat: 10.78, lng: 106.7 },
  });

  await setMyLocation(ID, { area: 'Quận 3' });
  expect(apiFetch).toHaveBeenLastCalledWith(`/date-plans/${ID}/my-location`, {
    method: 'PUT',
    json: { area: 'Quận 3' },
  });
});

test('suggestions, chat items and picks hit their endpoints', async () => {
  await getSuggestions(ID);
  expect(apiFetch).toHaveBeenLastCalledWith(`/date-plans/${ID}/suggestions`);

  await addChatItem(ID, { quick_code: 'too_far' });
  expect(apiFetch).toHaveBeenLastCalledWith(`/date-plans/${ID}/items`, {
    method: 'POST',
    json: { quick_code: 'too_far' },
  });

  await proposePick(ID, PICK);
  expect(apiFetch).toHaveBeenLastCalledWith(`/date-plans/${ID}/picks`, {
    method: 'POST',
    json: { item_id: PICK },
  });

  await respondToPick(ID, PICK, false);
  expect(apiFetch).toHaveBeenLastCalledWith(
    `/date-plans/${ID}/picks/${PICK}/respond`,
    { method: 'POST', json: { accept: false } },
  );

  await confirmSurprisePlace(ID, {
    custom_name: 'Quán nhà bà Tư',
    custom_address: '12 Lê Lợi',
  });
  expect(apiFetch).toHaveBeenLastCalledWith(`/date-plans/${ID}/confirm`, {
    method: 'POST',
    json: { custom_name: 'Quán nhà bà Tư', custom_address: '12 Lê Lợi' },
  });
});

test('searchPlaces sends a trimmed q and the page, and leaves out a blank q', async () => {
  await searchPlaces(' phở ', 2);
  expect(apiFetch).toHaveBeenLastCalledWith('/places?q=ph%E1%BB%9F&page=2');
  await searchPlaces('  ', 1);
  expect(apiFetch).toHaveBeenLastCalledWith('/places?page=1');
});
