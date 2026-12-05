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
