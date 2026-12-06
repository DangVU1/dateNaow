import type { CancelReason, DatePlanStatus } from '../../shared/api/types';

/** The fields of a plan (detail or list row) that decide whether it is open. */
interface PlanState {
  starts_at: string;
  status: DatePlanStatus;
  cancel_reason: CancelReason | null;
}

/**
 * True once the plan has started or was cancelled (P31): it is then history,
 * only to be read; the server answers 409 `plan_closed` to every change.
 */
export function isPlanReadOnly(
  plan: PlanState,
  now: Date = new Date(),
): boolean {
  if (plan.status === 'cancelled') return true;
  return new Date(plan.starts_at).getTime() <= now.getTime();
}

/** "Đã hủy" (with "vì đã hủy liên kết" after an unlink), else `null`. */
export function cancelledText(
  plan: Pick<PlanState, 'status' | 'cancel_reason'>,
): string | null {
  if (plan.status !== 'cancelled') return null;
  return plan.cancel_reason === 'unlinked'
    ? 'Đã hủy vì đã hủy liên kết'
    : 'Đã hủy';
}

/** Why a read-only plan cannot change any more, or `null` while it is open. */
export function closedText(
  plan: PlanState,
  now: Date = new Date(),
): string | null {
  const cancelled = cancelledText(plan);
  if (cancelled !== null) return cancelled;
  return isPlanReadOnly(plan, now) ? 'Buổi hẹn này đã qua.' : null;
}
