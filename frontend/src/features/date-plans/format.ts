// Display helpers for date plans and place cards.

// Vietnam has no daylight saving time: always UTC+7 (P28). The instant is
// shifted by hand and read with the `getUTC*` methods, so the result never
// depends on the device's time zone (same technique as `couple/messages.ts`).
const VN_OFFSET_MS = 7 * 60 * 60 * 1000;

/** Indexed by `Date#getUTCDay()`: 0 is Sunday. */
const WEEKDAYS = [
  'chủ nhật',
  'thứ 2',
  'thứ 3',
  'thứ 4',
  'thứ 5',
  'thứ 6',
  'thứ 7',
] as const;

function partOfDay(hour: number): string {
  if (hour < 11) return 'sáng';
  if (hour < 14) return 'trưa';
  if (hour < 18) return 'chiều';
  return 'tối';
}

/**
 * "Buổi hẹn tối thứ 7", from an RFC 3339 timestamp, in Vietnam time: sáng
 * before 11:00, trưa 11:00-13:59, chiều 14:00-17:59, tối from 18:00.
 * A timestamp that does not parse gives the plain "Buổi hẹn".
 */
export function planTitle(startsAt: string): string {
  const time = new Date(startsAt).getTime();
  if (Number.isNaN(time)) return 'Buổi hẹn';
  const shifted = new Date(time + VN_OFFSET_MS);
  const weekday = WEEKDAYS[shifted.getUTCDay()];
  return `Buổi hẹn ${partOfDay(shifted.getUTCHours())} ${weekday}`;
}

const pad2 = (n: number) => String(n).padStart(2, '0');

/** `instant` moved by +7 hours, to be read with the `getUTC*` methods. */
function vnShifted(instant: Date): Date {
  return new Date(instant.getTime() + VN_OFFSET_MS);
}

/**
 * "24/12 19:30": day, month and time of a plan in Vietnam time; "" for a
 * timestamp that does not parse.
 */
export function planDateTime(startsAt: string): string {
  const time = new Date(startsAt).getTime();
  if (Number.isNaN(time)) return '';
  const d = vnShifted(new Date(time));
  return `${pad2(d.getUTCDate())}/${pad2(d.getUTCMonth() + 1)} ${pad2(d.getUTCHours())}:${pad2(d.getUTCMinutes())}`;
}

/**
 * `now` in Vietnam as `YYYY-MM-DDTHH:mm`, the value format of
 * `<input type="datetime-local">` (used for its `min`).
 */
export function vnDateTimeLocal(now: Date = new Date()): string {
  const d = vnShifted(now);
  return `${String(d.getUTCFullYear())}-${pad2(d.getUTCMonth() + 1)}-${pad2(d.getUTCDate())}T${pad2(d.getUTCHours())}:${pad2(d.getUTCMinutes())}`;
}

/** P31: a plan starts at most this many calendar months after now. */
const MAX_MONTHS_AHEAD = 12;

/**
 * `instant` plus `months` calendar months in UTC, the day kept inside the
 * month (31/01 + 1 is 28/02), as the server's `checked_add_months` does.
 */
function addMonthsUtc(instant: Date, months: number): Date {
  const year = instant.getUTCFullYear();
  const month = instant.getUTCMonth() + months;
  const lastDay = new Date(Date.UTC(year, month + 1, 0)).getUTCDate();
  const result = new Date(instant.getTime());
  result.setUTCFullYear(year, month, Math.min(instant.getUTCDate(), lastDay));
  return result;
}

/**
 * The start times a new plan may have at `now`, as `datetime-local` values
 * in Vietnam time (P31: strictly after now, at most 12 months ahead):
 * `now` is the current minute (not allowed), `min` the next one, `max` the
 * last minute not after now + 12 months. Values of this format compare
 * correctly as strings.
 */
export function planStartBounds(now: Date = new Date()): {
  now: string;
  min: string;
  max: string;
} {
  return {
    now: vnDateTimeLocal(now),
    min: vnDateTimeLocal(new Date(now.getTime() + 60_000)),
    max: vnDateTimeLocal(addMonthsUtc(now, MAX_MONTHS_AHEAD)),
  };
}

const DATETIME_LOCAL = /^(\d{4}-\d{2}-\d{2}T\d{2}:\d{2})(:\d{2})?$/;

/**
 * A `datetime-local` value read as Vietnam wall time, as RFC 3339 with
 * `+07:00`: "2026-12-24T19:30" is "2026-12-24T19:30:00+07:00", whatever
 * the device's time zone. `null` for anything else (an empty or partly
 * filled input).
 */
export function vnLocalToRfc3339(value: string): string | null {
  const match = DATETIME_LOCAL.exec(value);
  if (match === null) return null;
  return `${match[1]}${match[2] ?? ':00'}+07:00`;
}

/**
 * `scaled / 10^places` with a Vietnamese decimal comma and no trailing
 * zeros: `decimal(15, 1)` is "1,5", `decimal(100, 2)` is "1".
 */
function decimal(scaled: number, places: number): string {
  const factor = 10 ** places;
  const whole = Math.floor(scaled / factor);
  const fraction = String(scaled % factor)
    .padStart(places, '0')
    .replace(/0+$/, '');
  return fraction === '' ? String(whole) : `${String(whole)},${fraction}`;
}

/**
 * Short money text: under 1 000 in đồng ("500đ"), under a million in
 * thousands with at most one decimal ("500k", "1,5k", "12,3k"), else in
 * millions with at most two decimals ("1tr", "1,5tr", "1,25tr"). Rounded
 * half up; an amount that rounds up to the next unit uses it (999 999 is
 * "1tr", not "1000k").
 */
export function formatVnd(amount: number): string {
  if (amount < 0) return `-${formatVnd(-amount)}`;
  const vnd = Math.round(amount);
  if (vnd < 1000) return `${String(vnd)}đ`;
  // Integer division keeps the rounding exact (no 99.995 float surprises).
  const tenthsOfThousand = Math.floor((vnd + 50) / 100);
  if (tenthsOfThousand < 10000) return `${decimal(tenthsOfThousand, 1)}k`;
  const hundredthsOfMillion = Math.floor((vnd + 5000) / 10000);
  return `${decimal(hundredthsOfMillion, 2)}tr`;
}

/**
 * Price per person of a place card: "200k-300k/người", "150k/người" when
 * both ends are equal, "Miễn phí" when both are 0, "Tối đa 100k/người" when
 * only the minimum is 0.
 */
export function priceRange(minVnd: number, maxVnd: number): string {
  if (minVnd === maxVnd) {
    return minVnd === 0 ? 'Miễn phí' : `${formatVnd(minVnd)}/người`;
  }
  if (minVnd === 0) return `Tối đa ${formatVnd(maxVnd)}/người`;
  return `${formatVnd(minVnd)}-${formatVnd(maxVnd)}/người`;
}

/** "4,3": a rating with one decimal and a Vietnamese comma. */
export function formatRating(rating: number): string {
  return rating.toFixed(1).replace('.', ',');
}
