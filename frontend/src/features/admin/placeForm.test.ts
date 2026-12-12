import type { AdminPlaceDto } from '../../shared/api/types';
import {
  applyToAllDays,
  blankHours,
  draftFromPlace,
  emptyPlaceDraft,
  hoursFromEntries,
  hoursToEntries,
  parseCoordinates,
  parseRating,
  parseTags,
  parseVnd,
  serverFieldErrors,
  toPlaceInput,
  type PlaceDraft,
} from './placeForm';

function place(overrides: Partial<AdminPlaceDto> = {}): AdminPlaceDto {
  return {
    id: 'p1',
    name: 'Cà phê Mây',
    address: '12 Lê Lợi',
    district: 'Quận 1',
    price_min_vnd: 50000,
    price_max_vnd: 120000,
    rating: 4.3,
    category: 'cafe',
    tags: ['lãng mạn', 'yên tĩnh'],
    photo_url: null,
    lat: 10.7769,
    lng: 106.7009,
    hidden: false,
    opening_hours: [],
    ...overrides,
  };
}

function validDraft(overrides: Partial<PlaceDraft> = {}): PlaceDraft {
  return {
    ...emptyPlaceDraft(),
    name: 'Cà phê Mây',
    address: '12 Lê Lợi',
    district: 'Quận 1',
    coordinates: '10.7769, 106.7009',
    priceMin: '50000',
    priceMax: '120000',
    rating: '4.3',
    category: 'cafe',
    tags: 'lãng mạn, yên tĩnh',
    hours: { ...blankHours(), unknown: true },
    ...overrides,
  };
}

test('parses Google Maps "lat, lng" coordinates', () => {
  expect(parseCoordinates('10.7769, 106.7009')).toEqual({
    lat: 10.7769,
    lng: 106.7009,
  });
  expect(parseCoordinates('  10.776900,106.700900 ')).toEqual({
    lat: 10.7769,
    lng: 106.7009,
  });
  expect(parseCoordinates('10.7769 106.7009')).toEqual({
    lat: 10.7769,
    lng: 106.7009,
  });
  for (const bad of [
    '',
    '10.7769',
    'abc, def',
    '10.7769, 106.7009, 3',
    '1e3, 2',
  ]) {
    expect(parseCoordinates(bad)).toBeNull();
  }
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

test('parses a rating with a dot or a comma', () => {
  expect(parseRating('4.3')).toEqual({ ok: true, value: 4.3 });
  expect(parseRating('4,3')).toEqual({ ok: true, value: 4.3 });
  expect(parseRating('')).toEqual({ ok: true, value: null });
  expect(parseRating('bốn')).toEqual({ ok: false });
});

test('splits tags on commas, trims and drops empty ones', () => {
  expect(parseTags(' lãng mạn, , yên tĩnh ,')).toEqual([
    'lãng mạn',
    'yên tĩnh',
  ]);
  expect(parseTags('')).toEqual([]);
});

test('empty opening hours mean unknown hours, and unknown sends an empty list', () => {
  const draft = hoursFromEntries([]);
  expect(draft.unknown).toBe(true);
  expect(hoursToEntries(draft)).toEqual({ entries: [] });
});

test('a day without ranges is closed when other days have ranges', () => {
  const draft = hoursFromEntries([
    { weekday: 0, opens_at: '08:00', closes_at: '11:00' },
    { weekday: 0, opens_at: '17:00', closes_at: '22:00' },
    { weekday: 5, opens_at: '18:00', closes_at: '02:00' },
  ]);
  expect(draft.unknown).toBe(false);
  expect(draft.days[0]).toEqual({
    closed: false,
    ranges: [
      { opens: '08:00', closes: '11:00' },
      { opens: '17:00', closes: '22:00' },
    ],
  });
  expect(draft.days[1]?.closed).toBe(true);
  expect(draft.days[5]).toEqual({
    closed: false,
    ranges: [{ opens: '18:00', closes: '02:00' }],
  });
  expect(draft.days[6]?.closed).toBe(true);

  // Round trip: closed days send nothing.
  expect(hoursToEntries(draft)).toEqual({
    entries: [
      { weekday: 0, opens_at: '08:00', closes_at: '11:00' },
      { weekday: 0, opens_at: '17:00', closes_at: '22:00' },
      { weekday: 5, opens_at: '18:00', closes_at: '02:00' },
    ],
  });
});

test('known hours need every open range filled and at least one open day', () => {
  expect(hoursToEntries(blankHours())).toEqual({ problem: 'incomplete' });
  const allClosed = blankHours();
  allClosed.days = allClosed.days.map((day) => ({ ...day, closed: true }));
  // All closed would read back as "unknown" on the server.
  expect(hoursToEntries(allClosed)).toEqual({ problem: 'all_closed' });
});

test('time input values with seconds are cut to HH:MM', () => {
  const draft = applyToAllDays({
    unknown: false,
    days: blankHours().days.map((day, i) =>
      i === 0
        ? { closed: false, ranges: [{ opens: '08:00:00', closes: '22:00' }] }
        : day,
    ),
  });
  const result = hoursToEntries(draft);
  expect(result).toHaveProperty('entries');
  if ('entries' in result) {
    expect(result.entries).toHaveLength(7);
    expect(result.entries[3]).toEqual({
      weekday: 3,
      opens_at: '08:00',
      closes_at: '22:00',
    });
  }
});

test('apply to all copies Monday to every day without sharing objects', () => {
  const hours = blankHours();
  hours.days[0] = {
    closed: false,
    ranges: [
      { opens: '07:00', closes: '11:00' },
      { opens: '17:00', closes: '23:00' },
    ],
  };
  hours.days[6] = { closed: true, ranges: [{ opens: '', closes: '' }] };
  const copied = applyToAllDays(hours);
  for (const day of copied.days) expect(day).toEqual(hours.days[0]);
  expect(copied.days[1]?.ranges).not.toBe(copied.days[0]?.ranges);
  expect(copied.days[1]?.ranges[0]).not.toBe(copied.days[0]?.ranges[0]);
});

test('a place fills the draft and converts back to the same input', () => {
  const p = place({
    opening_hours: [{ weekday: 2, opens_at: '09:00', closes_at: '21:00' }],
  });
  const draft = draftFromPlace(p);
  expect(draft.coordinates).toBe('10.7769, 106.7009');
  expect(draft.rating).toBe('4.3');
  expect(draft.tags).toBe('lãng mạn, yên tĩnh');
  expect(toPlaceInput(draft)).toEqual({
    input: {
      name: 'Cà phê Mây',
      address: '12 Lê Lợi',
      district: 'Quận 1',
      lat: 10.7769,
      lng: 106.7009,
      price_min_vnd: 50000,
      price_max_vnd: 120000,
      rating: 4.3,
      category: 'cafe',
      tags: ['lãng mạn', 'yên tĩnh'],
      opening_hours: [{ weekday: 2, opens_at: '09:00', closes_at: '21:00' }],
    },
  });
});

test('empty numbers are sent as null so the server answers required', () => {
  const result = toPlaceInput(
    validDraft({ coordinates: '', priceMin: '', priceMax: '', rating: '' }),
  );
  expect(result).toHaveProperty('input');
  if ('input' in result) {
    expect(result.input).toMatchObject({
      lat: null,
      lng: null,
      price_min_vnd: null,
      price_max_vnd: null,
      rating: null,
    });
  }
});

test('client errors stop garbage from being sent', () => {
  expect(
    toPlaceInput(
      validDraft({
        coordinates: '10.7769',
        priceMin: '50k',
        rating: 'năm',
        tags: 'a, b, c, d, e, f, g, h, i, j, k',
        hours: blankHours(),
      }),
    ),
  ).toEqual({
    errors: {
      coordinates: 'Tọa độ cần có dạng “10.7769, 106.7009”.',
      price_min_vnd: 'Giá là số nguyên, ví dụ 150000.',
      rating: 'Điểm là một số, ví dụ 4.3.',
      tags: 'Tối đa 10 thẻ.',
      opening_hours: 'Bạn nhập đủ giờ mở và giờ đóng nhé.',
    },
  });
});

test('maps every server field code to a message under the right field', () => {
  expect(
    serverFieldErrors({
      name: ['too_long'],
      address: ['required'],
      district: ['too_long'],
      lat: ['out_of_range'],
      price_min_vnd: ['min_above_max'],
      price_max_vnd: ['out_of_range'],
      rating: ['out_of_range'],
      category: ['invalid_choice'],
      tags: ['invalid_tag'],
      opening_hours: ['overlapping_hours'],
      unknown_field: ['whatever'],
    }),
  ).toEqual({
    name: 'Tên dài tối đa 100 ký tự.',
    address: 'Bạn nhập địa chỉ nhé.',
    district: 'Tên quận dài tối đa 50 ký tự.',
    coordinates:
      'Tọa độ phải nằm trong TP.HCM (vĩ độ 10.3 - 11.2, kinh độ 106.3 - 107.1).',
    price_min_vnd: 'Giá thấp nhất không được lớn hơn giá cao nhất.',
    price_max_vnd: 'Giá từ 0 đến 100 000 000 đ.',
    rating: 'Điểm từ 1.0 đến 5.0, bước 0.1.',
    category: 'Loại hình không hợp lệ.',
    tags: 'Mỗi thẻ tối đa 4 từ và 60 ký tự, không có chữ số.',
    opening_hours: 'Các ca bị trùng giờ nhau (kể cả ca qua nửa đêm).',
  });
  expect(
    serverFieldErrors({
      name: ['required'],
      district: ['required'],
      lng: ['required'],
      price_min_vnd: ['out_of_range'],
      price_max_vnd: ['required'],
      rating: ['required'],
      category: ['required'],
      tags: ['too_many_tags'],
      opening_hours: ['invalid_hours'],
      address: ['too_long'],
    }),
  ).toEqual({
    name: 'Bạn nhập tên nhé.',
    district: 'Bạn chọn hoặc nhập quận nhé.',
    coordinates: 'Bạn dán tọa độ nhé.',
    price_min_vnd: 'Giá từ 0 đến 100 000 000 đ.',
    price_max_vnd: 'Bạn nhập giá cao nhất nhé.',
    rating: 'Bạn nhập điểm nhé.',
    category: 'Bạn chọn loại hình nhé.',
    tags: 'Tối đa 10 thẻ.',
    opening_hours:
      'Giờ mở cửa chưa hợp lệ: giờ mở và giờ đóng phải khác nhau, mỗi ngày tối đa 2 ca.',
    address: 'Địa chỉ dài tối đa 200 ký tự.',
  });
  expect(serverFieldErrors({ price_min_vnd: ['required'] })).toEqual({
    price_min_vnd: 'Bạn nhập giá thấp nhất nhé.',
  });
  expect(serverFieldErrors({ rating: ['something_new'] })).toEqual({
    rating: 'Giá trị chưa hợp lệ.',
  });
});
