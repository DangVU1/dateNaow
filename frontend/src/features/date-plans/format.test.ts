import {
  formatRating,
  formatVnd,
  planDateTime,
  planStartBounds,
  planTitle,
  priceRange,
  vnDateTimeLocal,
  vnLocalToRfc3339,
} from './format';

test('plan title names the part of day and weekday in Vietnam time', () => {
  // Saturday 12/12/2026 19:00 in Vietnam is 12:00 UTC.
  expect(planTitle('2026-12-12T12:00:00Z')).toBe('Buổi hẹn tối thứ 7');
  // The same instant written with the +07:00 offset.
  expect(planTitle('2026-12-12T19:00:00+07:00')).toBe('Buổi hẹn tối thứ 7');
  // Sunday 13/12 09:30 in Vietnam.
  expect(planTitle('2026-12-13T02:30:00Z')).toBe('Buổi hẹn sáng chủ nhật');
  // Monday 14/12 12:00 and Wednesday 16/12 15:00 in Vietnam.
  expect(planTitle('2026-12-14T05:00:00Z')).toBe('Buổi hẹn trưa thứ 2');
  expect(planTitle('2026-12-16T08:00:00Z')).toBe('Buổi hẹn chiều thứ 4');
});

test('plan title switches part of day at 11:00, 14:00 and 18:00', () => {
  // Friday 11/12/2026 in Vietnam; UTC is 7 hours earlier.
  expect(planTitle('2026-12-11T03:59:00Z')).toBe('Buổi hẹn sáng thứ 6');
  expect(planTitle('2026-12-11T04:00:00Z')).toBe('Buổi hẹn trưa thứ 6');
  expect(planTitle('2026-12-11T06:59:00Z')).toBe('Buổi hẹn trưa thứ 6');
  expect(planTitle('2026-12-11T07:00:00Z')).toBe('Buổi hẹn chiều thứ 6');
  expect(planTitle('2026-12-11T10:59:00Z')).toBe('Buổi hẹn chiều thứ 6');
  expect(planTitle('2026-12-11T11:00:00Z')).toBe('Buổi hẹn tối thứ 6');
  expect(planTitle('2026-12-11T16:59:00Z')).toBe('Buổi hẹn tối thứ 6');
});

test('plan title uses the Vietnam day after midnight, not the UTC day', () => {
  // Still Thursday 10/12 in UTC, but 00:30 on Friday 11/12 in Vietnam.
  expect(planTitle('2026-12-10T17:30:00Z')).toBe('Buổi hẹn sáng thứ 6');
  // Saturday 23:59 in Vietnam, then Sunday 00:00.
  expect(planTitle('2026-12-12T16:59:00Z')).toBe('Buổi hẹn tối thứ 7');
  expect(planTitle('2026-12-12T17:00:00Z')).toBe('Buổi hẹn sáng chủ nhật');
});

test('plan title does not depend on the device time zone', () => {
  vi.stubEnv('TZ', 'America/Los_Angeles');
  try {
    expect(planTitle('2026-12-12T12:00:00Z')).toBe('Buổi hẹn tối thứ 7');
  } finally {
    vi.unstubAllEnvs();
  }
});

test('plan title falls back to Buổi hẹn when the time does not parse', () => {
  expect(planTitle('not a date')).toBe('Buổi hẹn');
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

test('price range shows both ends per person, or one when equal', () => {
  expect(priceRange(200000, 300000)).toBe('200k-300k/người');
  expect(priceRange(150000, 150000)).toBe('150k/người');
  expect(priceRange(0, 100000)).toBe('Tối đa 100k/người');
  expect(priceRange(0, 0)).toBe('Miễn phí');
});

test('plan date is dd/MM HH:mm in Vietnam time', () => {
  // 19:30 on 24/12 in Vietnam.
  expect(planDateTime('2026-12-24T12:30:00Z')).toBe('24/12 19:30');
  // Still 31/12 in UTC, already 00:05 on 01/01 in Vietnam.
  expect(planDateTime('2026-12-31T17:05:00Z')).toBe('01/01 00:05');
  expect(planDateTime('not a date')).toBe('');
});

test('datetime-local value is sent as Vietnam wall time with +07:00 in any time zone', () => {
  for (const tz of ['UTC', 'America/Los_Angeles', 'Asia/Tokyo']) {
    vi.stubEnv('TZ', tz);
    try {
      expect(vnLocalToRfc3339('2026-12-24T19:30')).toBe(
        '2026-12-24T19:30:00+07:00',
      );
      expect(vnLocalToRfc3339('2026-12-24T19:30:15')).toBe(
        '2026-12-24T19:30:15+07:00',
      );
      // Now (10:00 UTC) is 17:00 in Vietnam: the `min` of the input.
      expect(vnDateTimeLocal(new Date('2026-12-06T10:00:00Z'))).toBe(
        '2026-12-06T17:00',
      );
      // 18:30 UTC on 06/12 is already 01:30 on 07/12 in Vietnam.
      expect(vnDateTimeLocal(new Date('2026-12-06T18:30:45Z'))).toBe(
        '2026-12-07T01:30',
      );
    } finally {
      vi.unstubAllEnvs();
    }
  }
});

test('a datetime-local value that is not complete is not sent', () => {
  expect(vnLocalToRfc3339('')).toBeNull();
  expect(vnLocalToRfc3339('2026-12-24')).toBeNull();
  expect(vnLocalToRfc3339('2026-12-24T19:30Z')).toBeNull();
});

test('start bounds: from the next minute to 12 months ahead, in Vietnam time', () => {
  vi.stubEnv('TZ', 'America/Los_Angeles');
  try {
    // 17:00:30 on 06/12/2026 in Vietnam.
    expect(planStartBounds(new Date('2026-12-06T10:00:30Z'))).toEqual({
      now: '2026-12-06T17:00',
      min: '2026-12-06T17:01',
      max: '2027-12-06T17:00',
    });
    // The server adds 12 calendar months in UTC and keeps the day inside
    // the month: 29/02/2028 becomes 28/02/2029.
    expect(planStartBounds(new Date('2028-02-29T10:00:00Z'))).toEqual({
      now: '2028-02-29T17:00',
      min: '2028-02-29T17:01',
      max: '2029-02-28T17:00',
    });
    // 23:59:59 in Vietnam: the next minute is the next day.
    expect(planStartBounds(new Date('2026-12-31T16:59:59Z')).min).toBe(
      '2027-01-01T00:00',
    );
  } finally {
    vi.unstubAllEnvs();
  }
});

test('rating has one decimal with a comma', () => {
  expect(formatRating(4.3)).toBe('4,3');
  expect(formatRating(5)).toBe('5,0');
});
