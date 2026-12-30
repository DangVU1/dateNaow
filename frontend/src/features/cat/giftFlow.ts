// What the gift cat is doing (P50, P52, P53), as a pure reducer. The
// requests, the focus and the texts live in `GiftCat.tsx` and `catLines.ts`.
import type {
  CatBubbleDto,
  CatReminderBubbleDto,
  DatePlanDto,
  DatePlanSummaryDto,
  GiftOccasionItemDto,
  GiftSuggestionDto,
  OccasionDto,
} from '../../shared/api/types';
import { vnDateTimeLocal } from '../date-plans/format';
import { occasionLabel } from './occasions';

/** What a gift is for, as the gift routes and the cat's lines need it. */
export interface GiftTarget {
  /** The occasion key; in request bodies only, never in a URL (P59). */
  key: string;
  /** As written inside a sentence: "Valentine", "buổi hẹn tối thứ 7". */
  label: string;
  /** Set when the target is a date plan. */
  planId: string | null;
  /** The user's own budget, `null` while not known here. */
  budgetVnd: number | null;
}

/** A plan as far as the cat needs it; list rows have no gift budget. */
export type GiftPlan = Pick<DatePlanDto, 'id' | 'starts_at'> &
  Partial<Pick<DatePlanDto, 'my_gift_budget_vnd'>>;

/** The target of a bubble; pass the plan when it is known, for its name. */
export function occasionTarget(
  occasion: OccasionDto,
  plan?: GiftPlan,
): GiftTarget {
  return {
    key: occasion.key,
    label: occasionLabel(occasion, plan?.starts_at),
    planId: occasion.plan_id,
    budgetVnd: plan?.my_gift_budget_vnd ?? null,
  };
}

/** The target of a row of `GET /gifts/occasions`. */
export function itemTarget(item: GiftOccasionItemDto): GiftTarget {
  return {
    key: item.key,
    label: occasionLabel(item),
    planId: null,
    budgetVnd: item.my_budget_vnd,
  };
}

export function planTarget(plan: GiftPlan): GiftTarget {
  return {
    key: `plan-${plan.id}`,
    label: occasionLabel({ kind: 'date_plan', holiday: null }, plan.starts_at),
    planId: plan.id,
    budgetVnd: plan.my_gift_budget_vnd ?? null,
  };
}

/** "Date thường" with no plan: only for today, in Vietnam time (P52). */
export function casualTarget(now: Date = new Date()): GiftTarget {
  return {
    key: `casual-${vnDateTimeLocal(now).slice(0, 10)}`,
    label: 'date thường',
    planId: null,
    budgetVnd: null,
  };
}

export type GiftStep =
  /** Nothing to say: a tap on the cat starts a manual ask. */
  | { kind: 'idle' }
  | { kind: 'reminder'; bubble: CatReminderBubbleDto; target: GiftTarget }
  | { kind: 'askKind' }
  | { kind: 'pickOccasion'; items: GiftOccasionItemDto[] }
  | { kind: 'pickPlan'; plans: DatePlanSummaryDto[] }
  /** An occasion is chosen and the server is asked for a gift. */
  | { kind: 'thinking'; target: GiftTarget }
  | { kind: 'askBudget'; target: GiftTarget }
  | { kind: 'suggest'; target: GiftTarget; suggestion: GiftSuggestionDto }
  /** Every gift of this round was shown. */
  | { kind: 'exhausted'; target: GiftTarget }
  /** Nothing fits the budget. */
  | { kind: 'none'; target: GiftTarget }
  /** The plan or the occasion can no longer get a gift. */
  | { kind: 'notice'; what: 'plan' | 'occasion' };

export interface GiftFlow {
  step: GiftStep;
  /** Whether the bubble shows; never `true` while idle. */
  open: boolean;
}

export type GiftAction =
  /** From `POST /cat/next`: the cat speaks by itself. */
  | { type: 'bubble'; bubble: CatBubbleDto; target: GiftTarget }
  | { type: 'askKind' }
  | { type: 'occasions'; items: GiftOccasionItemDto[] }
  | { type: 'plans'; plans: DatePlanSummaryDto[] }
  | { type: 'think'; target: GiftTarget }
  | { type: 'budget'; target: GiftTarget }
  | {
      type: 'suggestion';
      target: GiftTarget;
      suggestion: GiftSuggestionDto | null;
      /** As sent: with it, `null` means that nothing fits the budget. */
      restart: boolean;
    }
  | { type: 'gone'; what: 'plan' | 'occasion' }
  /** An answer was saved, or a notice was read. */
  | { type: 'finish' }
  | { type: 'open' }
  | { type: 'collapse' };

export const IDLE: GiftFlow = { step: { kind: 'idle' }, open: false };

function bubbleStep(bubble: CatBubbleDto, target: GiftTarget): GiftStep {
  if (bubble.kind === 'reminder') return { kind: 'reminder', bubble, target };
  if (bubble.budget_required) return { kind: 'askBudget', target };
  return bubble.suggestion === null
    ? { kind: 'none', target }
    : { kind: 'suggest', target, suggestion: bubble.suggestion };
}

function suggestionStep({
  target,
  suggestion,
  restart,
}: Extract<GiftAction, { type: 'suggestion' }>): GiftStep {
  if (suggestion !== null) return { kind: 'suggest', target, suggestion };
  return { kind: restart ? 'none' : 'exhausted', target };
}

/**
 * Only `bubble`, `askKind` and `think` open the bubble: the answer to a
 * request leaves it collapsed if the user collapsed it meanwhile.
 */
export function giftFlow(state: GiftFlow, action: GiftAction): GiftFlow {
  switch (action.type) {
    case 'bubble':
      // Late: the user started a flow while the server was asked.
      if (state.step.kind !== 'idle') return state;
      return { step: bubbleStep(action.bubble, action.target), open: true };
    case 'askKind':
      return { step: { kind: 'askKind' }, open: true };
    case 'think':
      return { step: { kind: 'thinking', target: action.target }, open: true };
    case 'occasions':
      return {
        ...state,
        step: { kind: 'pickOccasion', items: action.items },
      };
    case 'plans':
      return { ...state, step: { kind: 'pickPlan', plans: action.plans } };
    case 'budget':
      return { ...state, step: { kind: 'askBudget', target: action.target } };
    case 'suggestion':
      return { ...state, step: suggestionStep(action) };
    case 'gone':
      return { ...state, step: { kind: 'notice', what: action.what } };
    case 'finish':
      return IDLE;
    case 'open':
      return state.step.kind === 'idle' ? state : { ...state, open: true };
    case 'collapse':
      // A notice was read: nothing left to come back to.
      return state.step.kind === 'notice' ? IDLE : { ...state, open: false };
  }
}
