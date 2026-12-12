import type { QueryClient } from '@tanstack/react-query';
import { ApiError } from '../../shared/api/errors';
import type { ChatItemDto, DatePlanDto } from '../../shared/api/types';
import { datePlanQueryKey } from './api';

/**
 * After a successful action: `cancelQueries → setQueryData →
 * invalidateQueries` on the plan, so the page shows the change at once and
 * a reload that started earlier cannot overwrite it. `update` gets the
 * cached plan; nothing is stored when the plan is not cached.
 */
export async function storePlan(
  queryClient: QueryClient,
  id: string,
  update: (plan: DatePlanDto) => DatePlanDto,
): Promise<void> {
  const queryKey = datePlanQueryKey(id);
  await queryClient.cancelQueries({ queryKey });
  queryClient.setQueryData<DatePlanDto>(queryKey, (plan) =>
    plan === undefined ? plan : update(plan),
  );
  void queryClient.invalidateQueries({ queryKey });
}

/**
 * After a failed action: a 409 (`plan_closed`, `pick_pending`,
 * `place_unavailable`…) means the page shows an outdated plan, so it is
 * fetched again.
 */
export function reloadPlanAfterConflict(
  queryClient: QueryClient,
  id: string,
  err: unknown,
): void {
  if (err instanceof ApiError && err.status === 409) {
    void queryClient.invalidateQueries({ queryKey: datePlanQueryKey(id) });
  }
}

/** `plan` with `item` added to its chat (or replaced, if already there). */
export function withChatItem(
  plan: DatePlanDto,
  item: ChatItemDto,
): DatePlanDto {
  const items = plan.items.filter((line) => line.id !== item.id);
  items.push(item);
  items.sort((a, b) => a.seq - b.seq);
  return { ...plan, items };
}
