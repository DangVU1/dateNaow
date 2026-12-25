import { formatVnd, formatVndRange, parseShortVnd, parseVnd } from './money';

test('money helpers moved to shared keep their output', () => {
  expect(formatVnd(500000)).toBe('500k');
  expect(formatVnd(1500000)).toBe('1,5tr');
  expect(parseVnd('150.000')).toEqual({ ok: true, value: 150000 });
  expect(parseVnd('1.5')).toEqual({ ok: false });
});

test('formats money as k and tr', () => {
  expect(formatVnd(500000)).toBe('500k');
  expect(formatVnd(1500000)).toBe('1,5tr');
  expect(formatVnd(1000000)).toBe('1tr');
  expect(formatVnd(50000)).toBe('50k');
  expect(formatVnd(100000000)).toBe('100tr');
  expect(formatVnd(1250000)).toBe('1,25tr');
});

test('formats small and uneven amounts', () => {
  expect(formatVnd(0)).toBe('0đ');
  expect(formatVnd(999)).toBe('999đ');
  expect(formatVnd(1000)).toBe('1k');
  expect(formatVnd(1500)).toBe('1,5k');
  // Thousands keep one decimal, millions two, rounded half up.
  expect(formatVnd(12345)).toBe('12,3k');
  expect(formatVnd(12350)).toBe('12,4k');
  expect(formatVnd(1234567)).toBe('1,23tr');
  // Rounding up to the next unit switches the unit.
  expect(formatVnd(999999)).toBe('1tr');
  expect(formatVnd(999950)).toBe('1tr');
  expect(formatVnd(999949)).toBe('999,9k');
});

test('parses money as whole đồng, allowing dots, commas and spaces', () => {
  expect(parseVnd('150000')).toEqual({ ok: true, value: 150000 });
  expect(parseVnd('150.000')).toEqual({ ok: true, value: 150000 });
  expect(parseVnd('150,000')).toEqual({ ok: true, value: 150000 });
  expect(parseVnd('150 000')).toEqual({ ok: true, value: 150000 });
  expect(parseVnd(' 1 500 000 ')).toEqual({ ok: true, value: 1500000 });
  expect(parseVnd('100.000.000')).toEqual({ ok: true, value: 100000000 });
  expect(parseVnd('0')).toEqual({ ok: true, value: 0 });
  expect(parseVnd('  ')).toEqual({ ok: true, value: null });
  // Decimals are never read as whole đồng.
  for (const bad of [
    '1.5',
    '150,5',
    '150.000,50',
    '1.50.000',
    '150.000 000',
    '1,500.000',
    '150k',
    '-5',
    // Over 9 digits: above the 100 000 000 cap, and a 21-digit number
    // would not even survive JSON as an integer.
    '1000000000',
    '123456789012345678901',
    '1.000.000.000',
  ]) {
    expect(parseVnd(bad)).toEqual({ ok: false });
  }
});

test('parseShortVnd reads k and tr and rejects garbage', () => {
  for (const [raw, value] of [
    ['150k', 150000],
    ['500k', 500000],
    ['1tr', 1000000],
    ['1,5tr', 1500000],
    ['1,5k', 1500],
    ['0,5tr', 500000],
    ['100tr', 100000000],
    // Either case, spaces around and before the unit.
    [' 500K ', 500000],
    ['1,25 TR', 1250000],
  ] as const) {
    expect(parseShortVnd(raw), raw).toEqual({ ok: true, value });
  }
  for (const bad of [
    'abc',
    '1.5',
    '1.5tr',
    '1,5',
    'k',
    'tr',
    ',5tr',
    '1,tr',
    '-1k',
    '1tr5',
    '1 500k',
    // Thousands grouped with a comma, or three decimals: not guessed.
    '1,500k',
    '1,500tr',
    // Over 9 digits, as in `parseVnd`.
    '1000tr',
    '1000000k',
  ]) {
    expect(parseShortVnd(bad), bad).toEqual({ ok: false });
  }
});

test('parseShortVnd reads text without a unit exactly like parseVnd', () => {
  for (const raw of [
    '',
    '  ',
    '0',
    '150000',
    '150.000',
    '1 500 000',
    '150,5',
    '-5',
    '1000000000',
  ]) {
    expect(parseShortVnd(raw), raw).toEqual(parseVnd(raw));
  }
  expect(parseShortVnd('')).toEqual({ ok: true, value: null });
});

test('parseShortVnd reads back what formatVnd prints', () => {
  for (const value of [
    1000, 1500, 12300, 150000, 999900, 1000000, 1250000, 99990000, 100000000,
  ]) {
    expect(parseShortVnd(formatVnd(value))).toEqual({ ok: true, value });
  }
});

test('a price range shows both ends, or one when they read the same', () => {
  expect(formatVndRange(200000, 400000)).toBe('200k-400k');
  expect(formatVndRange(300000, 300000)).toBe('300k');
  // Different by a few đồng only: never "300k-300k".
  expect(formatVndRange(300000, 300010)).toBe('300k');
  expect(formatVndRange(0, 100000)).toBe('0đ-100k');
});
