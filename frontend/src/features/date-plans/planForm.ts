// Client checks shared by the new-plan form and the plan page's edit forms.
// They stop what the server cannot be asked about (empty or malformed boxes)
// and the P31/P32 ranges, with the server's own texts; the server checks
// again.
import { parseVnd } from '../admin/placeForm';
import { vnLocalToRfc3339 } from './format';
import { datePlanFieldMessage } from './messages';

/** P32: outing 50 000 - 100 000 000, gift 0 - 100 000 000 VND. */
export const MIN_OUTING_VND = 50_000;
export const MAX_BUDGET_VND = 100_000_000;

const DATE_REQUIRED_MESSAGE = 'Bạn chọn ngày giờ nhé.';
const OUTING_REQUIRED_MESSAGE = 'Bạn nhập ngân sách đi chơi nhé.';
const MONEY_FORMAT_MESSAGE = 'Ngân sách là số nguyên, ví dụ 500000.';

/** A box's value ready to send, or the message that stops it. */
export type Checked<T> = { ok: true; value: T } | { ok: false; error: string };

type Budget =
  { ok: true; value: number | null } | { ok: false; tooLarge: boolean };

/**
 * `parseVnd`, except that an amount whose digits are all there but too many
 * for `parseVnd` (over 9, e.g. "1000000000" or "1.000.000.000") is reported
 * as too large rather than malformed: it is out of range either way.
 */
function parseBudget(raw: string): Budget {
  const parsed = parseVnd(raw);
  if (parsed.ok) return parsed;
  const digits = raw.trim().replace(/[.,\s]/g, '');
  return { ok: false, tooLarge: /^\d{10,}$/.test(digits) };
}

/**
 * A `datetime-local` value (Vietnam time) as RFC 3339. `bounds` come from
 * `planStartBounds()`: the server wants a start strictly after now (the
 * current minute is already too early) and at most 12 months ahead (P31).
 * Values of this format compare correctly as strings.
 */
export function checkStartsAt(
  local: string,
  bounds: { now: string; max: string },
): Checked<string> {
  const startsAt = vnLocalToRfc3339(local);
  if (startsAt === null) return { ok: false, error: DATE_REQUIRED_MESSAGE };
  const minute = local.slice(0, 16);
  if (minute <= bounds.now || minute > bounds.max) {
    return {
      ok: false,
      error: datePlanFieldMessage('starts_at', 'out_of_range'),
    };
  }
  return { ok: true, value: startsAt };
}

/** The outing budget: required, whole đồng, 50k-100tr. */
export function checkOutingBudget(raw: string): Checked<number> {
  const outing = parseBudget(raw);
  const outOfRange = datePlanFieldMessage('outing_budget_vnd', 'out_of_range');
  if (!outing.ok) {
    return {
      ok: false,
      error: outing.tooLarge ? outOfRange : MONEY_FORMAT_MESSAGE,
    };
  }
  if (outing.value === null) {
    return { ok: false, error: OUTING_REQUIRED_MESSAGE };
  }
  if (outing.value < MIN_OUTING_VND || outing.value > MAX_BUDGET_VND) {
    return { ok: false, error: outOfRange };
  }
  return { ok: true, value: outing.value };
}

/** The gift budget: optional (blank is `null`), whole đồng, 0-100tr. */
export function checkGiftBudget(raw: string): Checked<number | null> {
  const gift = parseBudget(raw);
  const outOfRange = datePlanFieldMessage('gift_budget_vnd', 'out_of_range');
  if (!gift.ok) {
    return {
      ok: false,
      error: gift.tooLarge ? outOfRange : MONEY_FORMAT_MESSAGE,
    };
  }
  if (gift.value !== null && gift.value > MAX_BUDGET_VND) {
    return { ok: false, error: outOfRange };
  }
  return { ok: true, value: gift.value };
}
