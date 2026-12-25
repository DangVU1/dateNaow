// Money text: whole đồng to short Vietnamese text and back.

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
 * A price range: "200k-400k", or "300k" when both ends are equal (or read
 * the same once shortened).
 */
export function formatVndRange(minVnd: number, maxVnd: number): string {
  const min = formatVnd(minVnd);
  const max = formatVnd(maxVnd);
  return min === max ? min : `${min}-${max}`;
}

/** `value: null` for an empty box (the server answers `required`). */
export type Parsed = { ok: true; value: number | null } | { ok: false };

/** Plain digits, or groups of three after one separator used throughout. */
const VND = /^(?:\d+|\d{1,3}(?:([.,\s])\d{3})(?:\1\d{3})*)$/;
/** 100 000 000 (the server's cap) has 9 digits. */
const MAX_VND_DIGITS = 9;

/**
 * Whole đồng: "150000", or thousands grouped with one kind of separator
 * ("150.000", "150,000", "1 500 000"). Anything that could be a decimal
 * ("1.5", "150,5", "150.000,50") or has more than 9 digits is rejected
 * rather than guessed.
 */
export function parseVnd(raw: string): Parsed {
  const text = raw.trim();
  if (text === '') return { ok: true, value: null };
  if (!VND.test(text)) return { ok: false };
  const digits = text.replace(/\D/g, '');
  return digits.length <= MAX_VND_DIGITS
    ? { ok: true, value: Number(digits) }
    : { ok: false };
}

/** "500k", "1,5 tr": digits, at most two decimals after a comma, a unit. */
const SHORT_VND = /^(\d+)(?:,(\d{1,2}))?\s*(k|tr)$/i;

/**
 * Like `parseVnd`, and also the short form `formatVnd` prints: "500k",
 * "1tr", "1,5tr" (either case). Only a comma is a decimal point there, so
 * "1.5tr" is rejected rather than guessed. So is "1,500k": it may mean
 * 1 500 đ or 1 500 000 đ. More than 9 digits are rejected too.
 */
export function parseShortVnd(raw: string): Parsed {
  const match = SHORT_VND.exec(raw.trim());
  if (match === null) return parseVnd(raw);
  const [, whole = '', fraction = '', unit = ''] = match;
  const zeros = unit.toLowerCase() === 'k' ? 3 : 6;
  // The decimal point is moved in the text: no float rounding.
  const digits = whole + fraction.padEnd(zeros, '0');
  return digits.length <= MAX_VND_DIGITS
    ? { ok: true, value: Number(digits) }
    : { ok: false };
}
