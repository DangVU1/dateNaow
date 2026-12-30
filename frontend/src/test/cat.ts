// Fixtures and a fake API for the cat's gift tests. As with `datePlans.ts`,
// the test file mocks `shared/api/client` itself.
import { screen } from '@testing-library/react';
import type {
  CatBubbleDto,
  CatGiftBubbleDto,
  CatReminderBubbleDto,
  DatePlanSummaryDto,
  GiftOccasionItemDto,
  GiftSuggestionDto,
  OccasionDto,
} from '../shared/api/types';
import { PLAN_ID, serve, UPCOMING, type FetchCall } from './datePlans';

export const VALENTINE_KEY = 'valentine-2027-02-14';
export const BIRTHDAY_KEY = 'birthday-2026-12-11';
export const PLAN_KEY = `plan-${PLAN_ID}`;

export const VALENTINE: OccasionDto = {
  key: VALENTINE_KEY,
  kind: 'holiday',
  holiday: 'valentine',
  date: '2027-02-14',
  plan_id: null,
};

export const BIRTHDAY: OccasionDto = {
  key: BIRTHDAY_KEY,
  kind: 'birthday',
  holiday: null,
  date: '2026-12-11',
  plan_id: null,
};

export const PLAN_OCCASION: OccasionDto = {
  key: PLAN_KEY,
  kind: 'date_plan',
  holiday: null,
  date: null,
  plan_id: PLAN_ID,
};

/** By default the early reminder of a birthday five days away. */
export function reminder(
  overrides: Partial<CatReminderBubbleDto> = {},
): CatReminderBubbleDto {
  return {
    kind: 'reminder',
    stage: 'early',
    prepared: false,
    has_plan: false,
    days_left: 5,
    occasion: BIRTHDAY,
    ...overrides,
  };
}

export function gift(
  overrides: Partial<GiftSuggestionDto> = {},
): GiftSuggestionDto {
  return {
    gift_name: 'Nến thơm',
    price: { min_vnd: 300_000, max_vnd: 300_000 },
    reason: { kind: 'very_wanted', tag: null },
    ...overrides,
  };
}

export function giftBubble(
  overrides: Partial<CatGiftBubbleDto> = {},
): CatGiftBubbleDto {
  return {
    kind: 'gift',
    occasion: PLAN_OCCASION,
    budget_required: false,
    suggestion: gift(),
    ...overrides,
  };
}

export function occasionItem(
  overrides: Partial<GiftOccasionItemDto> = {},
): GiftOccasionItemDto {
  return {
    key: VALENTINE_KEY,
    kind: 'holiday',
    holiday: 'valentine',
    date: '2027-02-14',
    days_left: 70,
    my_budget_vnd: null,
    ...overrides,
  };
}

export function planRow(
  overrides: Partial<DatePlanSummaryDto> = {},
): DatePlanSummaryDto {
  return {
    id: PLAN_ID,
    mode: 'together',
    starts_at: UPCOMING,
    outing_budget_vnd: 500_000,
    status: 'active',
    cancel_reason: null,
    confirmed_place_name: null,
    ...overrides,
  };
}

/** The upcoming plans as the home page asks for them. */
export const PLANS_PATH = '/date-plans?scope=upcoming&page=1&per_page=20';

export function plansPage(items: DatePlanSummaryDto[]) {
  return { items, page: 1, per_page: 20, total: items.length };
}

/**
 * A home page with no pending question and a cat that says `bubble`.
 * `routes` adds to these answers or replaces them.
 */
export function serveHome(
  bubble: CatBubbleDto | null,
  routes: Record<string, (call: FetchCall) => unknown> = {},
) {
  serve({
    'GET /note-prompts': () => ({ prompts: [] }),
    'POST /cat/next': () => ({ bubble }),
    [`GET ${PLANS_PATH}`]: () => plansPage([]),
    ...routes,
  });
}

export const IDLE_CAT = 'Nhờ mèo gợi ý quà';
export const WAITING_CAT = 'Xem mèo hỏi gì';

export function findBubble() {
  return screen.findByRole('dialog', { name: 'Mèo hỏi' });
}

export function queryBubble() {
  return screen.queryByRole('dialog', { name: 'Mèo hỏi' });
}

export function idleCat() {
  return screen.findByRole('button', { name: IDLE_CAT });
}

/** The page's own "Gợi ý quà" button, while no bubble offers one. */
export function giftButton() {
  return screen.findByRole('button', { name: 'Gợi ý quà' });
}

/** For a read-only plan: the collapsed cat stays (P52), nothing else. */
export function expectOnlyTheCatButton() {
  expect(screen.getAllByRole('button')).toEqual([
    screen.getByRole('button', { name: IDLE_CAT }),
  ]);
}
