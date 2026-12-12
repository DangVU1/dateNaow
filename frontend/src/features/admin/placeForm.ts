// Pure helpers of the admin place form: parsing what the admin types,
// mapping it to `PlaceInput` and back, and the Vietnamese field messages.

import type { FieldErrors } from '../../shared/api/errors';
import type {
  AdminPlaceDto,
  OpeningHoursEntryDto,
  PlaceCategory,
  PlaceInput,
} from '../../shared/api/types';

export const PLACE_CATEGORIES: readonly PlaceCategory[] = [
  'food',
  'cafe',
  'bar',
  'activity',
  'other',
];

export const CATEGORY_LABELS: Record<PlaceCategory, string> = {
  food: 'Quán ăn',
  cafe: 'Cà phê',
  bar: 'Quán bar',
  activity: 'Hoạt động',
  other: 'Khác',
};

export function isPlaceCategory(value: string): value is PlaceCategory {
  return (PLACE_CATEGORIES as readonly string[]).includes(value);
}

/** Indexed by the server's weekday: 0 = Monday ... 6 = Sunday. */
export const WEEKDAY_LABELS = [
  'Thứ 2',
  'Thứ 3',
  'Thứ 4',
  'Thứ 5',
  'Thứ 6',
  'Thứ 7',
  'Chủ nhật',
] as const;

/** The server accepts at most two ranges a day (a lunch break). */
export const MAX_RANGES_PER_DAY = 2;
export const MAX_TAGS = 10;

/** Values of two `<input type="time">`; `''` until filled. */
export interface TimeRange {
  opens: string;
  closes: string;
}

/**
 * One weekday. `ranges` always holds 1-2 items, also while `closed`, so
 * unticking "Đóng cửa" brings the typed times back.
 */
export interface DayHours {
  closed: boolean;
  ranges: TimeRange[];
}

/**
 * The opening hours as edited. `unknown` is "Chưa rõ giờ mở cửa": the
 * server stores no rows, and the place is never filtered out by time. When
 * the hours are known, a day without ranges is a closed day.
 */
export interface HoursDraft {
  unknown: boolean;
  /** Seven days, indexed like `WEEKDAY_LABELS`. */
  days: DayHours[];
}

export const blankRange = (): TimeRange => ({ opens: '', closes: '' });

/** Known hours with one empty range every day (a new place). */
export function blankHours(): HoursDraft {
  return {
    unknown: false,
    days: WEEKDAY_LABELS.map(() => ({ closed: false, ranges: [blankRange()] })),
  };
}

/**
 * From the server: an empty list is unknown hours; otherwise a weekday with
 * no entry is closed.
 */
export function hoursFromEntries(entries: OpeningHoursEntryDto[]): HoursDraft {
  if (entries.length === 0) return { ...blankHours(), unknown: true };
  return {
    unknown: false,
    days: WEEKDAY_LABELS.map((_, weekday) => {
      const ranges = entries
        .filter((entry) => entry.weekday === weekday)
        .slice(0, MAX_RANGES_PER_DAY)
        .map((entry) => ({ opens: entry.opens_at, closes: entry.closes_at }));
      return ranges.length === 0
        ? { closed: true, ranges: [blankRange()] }
        : { closed: false, ranges };
    }),
  };
}

/**
 * `incomplete`: an open day has an empty time. `all_closed`: known hours
 * with every day closed, which the server would read back as unknown.
 */
export type HoursProblem = 'incomplete' | 'all_closed';

/** Some browsers give `HH:MM:SS`; the server wants exactly `HH:MM`. */
const hhmm = (value: string) => value.slice(0, 5);

/** To the server: unknown is `[]`; closed days send no entry. */
export function hoursToEntries(
  draft: HoursDraft,
): { entries: OpeningHoursEntryDto[] } | { problem: HoursProblem } {
  if (draft.unknown) return { entries: [] };
  const entries: OpeningHoursEntryDto[] = [];
  for (const [weekday, day] of draft.days.entries()) {
    if (day.closed) continue;
    for (const range of day.ranges) {
      if (range.opens === '' || range.closes === '') {
        return { problem: 'incomplete' };
      }
      entries.push({
        weekday,
        opens_at: hhmm(range.opens),
        closes_at: hhmm(range.closes),
      });
    }
  }
  if (entries.length === 0) return { problem: 'all_closed' };
  return { entries };
}

/** Copies day `from` (Monday by default), closed or not, to every day. */
export function applyToAllDays(draft: HoursDraft, from = 0): HoursDraft {
  const source = draft.days[from];
  if (source === undefined) return draft;
  return {
    ...draft,
    days: draft.days.map(() => ({
      closed: source.closed,
      ranges: source.ranges.map((range) => ({ ...range })),
    })),
  };
}

const NUMBER = String.raw`-?\d+(?:\.\d+)?`;
const COORDINATES = new RegExp(
  String.raw`^\s*(${NUMBER})\s*(?:[,;]|\s)\s*(${NUMBER})\s*$`,
);

/**
 * "10.7769, 106.7009" (Google Maps "lat, lng"; a space or `;` also
 * separates them) → two numbers, or `null` if it is not such a pair. The
 * range is the server's to check (`out_of_range`).
 */
export function parseCoordinates(
  raw: string,
): { lat: number; lng: number } | null {
  const match = COORDINATES.exec(raw);
  if (match === null) return null;
  const lat = Number(match[1]);
  const lng = Number(match[2]);
  return Number.isFinite(lat) && Number.isFinite(lng) ? { lat, lng } : null;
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

const valueOf = (parsed: Parsed): number | null =>
  parsed.ok ? parsed.value : null;

/** "4.3" or "4,3". The 1.0-5.0 range and 0.1 step are checked by the server. */
export function parseRating(raw: string): Parsed {
  const text = raw.trim().replace(',', '.');
  if (text === '') return { ok: true, value: null };
  return /^\d+(?:\.\d+)?$/.test(text)
    ? { ok: true, value: Number(text) }
    : { ok: false };
}

/** "a, , b ," → ["a", "b"]. */
export function parseTags(raw: string): string[] {
  return raw
    .split(',')
    .map((tag) => tag.trim())
    .filter((tag) => tag !== '');
}

export interface PlaceDraft {
  name: string;
  address: string;
  /** The chosen area name, or what was typed after "Khác…". */
  district: string;
  /** "Khác…" was chosen: the district is typed, not picked. */
  otherDistrict: boolean;
  /** One box: "lat, lng". */
  coordinates: string;
  priceMin: string;
  priceMax: string;
  rating: string;
  category: PlaceCategory;
  /** Comma separated. */
  tags: string;
  hours: HoursDraft;
}

export function emptyPlaceDraft(): PlaceDraft {
  return {
    name: '',
    address: '',
    district: '',
    otherDistrict: false,
    coordinates: '',
    priceMin: '',
    priceMax: '',
    rating: '',
    category: 'food',
    tags: '',
    hours: blankHours(),
  };
}

export function draftFromPlace(place: AdminPlaceDto): PlaceDraft {
  return {
    name: place.name,
    address: place.address,
    district: place.district,
    otherDistrict: false,
    coordinates: `${String(place.lat)}, ${String(place.lng)}`,
    priceMin: String(place.price_min_vnd),
    priceMax: String(place.price_max_vnd),
    rating: place.rating.toFixed(1),
    category: place.category,
    tags: place.tags.join(', '),
    hours: hoursFromEntries(place.opening_hours),
  };
}

/** Form fields that can carry a message; `lat` / `lng` show on `coordinates`. */
export type PlaceField =
  | 'name'
  | 'address'
  | 'district'
  | 'coordinates'
  | 'price_min_vnd'
  | 'price_max_vnd'
  | 'rating'
  | 'category'
  | 'tags'
  | 'opening_hours';

export type PlaceFieldErrors = Partial<Record<PlaceField, string>>;

const COORDINATES_FORMAT_MESSAGE = 'Tọa độ cần có dạng “10.7769, 106.7009”.';
const PRICE_FORMAT_MESSAGE = 'Giá là số nguyên, ví dụ 150000.';
const RATING_FORMAT_MESSAGE = 'Điểm là một số, ví dụ 4.3.';
const TOO_MANY_TAGS_MESSAGE = 'Tối đa 10 thẻ.';
const HOURS_PROBLEM_MESSAGES: Record<HoursProblem, string> = {
  incomplete: 'Bạn nhập đủ giờ mở và giờ đóng nhé.',
  all_closed: 'Cần ít nhất một ngày mở cửa, hoặc chọn “Chưa rõ giờ mở cửa”.',
};

/**
 * Checks only what the server cannot read (a coordinate pair, whole
 * numbers, filled times); ranges and lengths are the server's (422).
 */
export function toPlaceInput(
  draft: PlaceDraft,
): { input: PlaceInput } | { errors: PlaceFieldErrors } {
  const errors: PlaceFieldErrors = {};

  let lat: number | null = null;
  let lng: number | null = null;
  if (draft.coordinates.trim() !== '') {
    const point = parseCoordinates(draft.coordinates);
    if (point === null) errors.coordinates = COORDINATES_FORMAT_MESSAGE;
    else ({ lat, lng } = point);
  }
  const priceMin = parseVnd(draft.priceMin);
  if (!priceMin.ok) errors.price_min_vnd = PRICE_FORMAT_MESSAGE;
  const priceMax = parseVnd(draft.priceMax);
  if (!priceMax.ok) errors.price_max_vnd = PRICE_FORMAT_MESSAGE;
  const rating = parseRating(draft.rating);
  if (!rating.ok) errors.rating = RATING_FORMAT_MESSAGE;
  const tags = parseTags(draft.tags);
  if (tags.length > MAX_TAGS) errors.tags = TOO_MANY_TAGS_MESSAGE;
  const hours = hoursToEntries(draft.hours);
  if ('problem' in hours) {
    errors.opening_hours = HOURS_PROBLEM_MESSAGES[hours.problem];
  }

  // Every check above has run, so one submit shows every client error.
  if (Object.keys(errors).length > 0) return { errors };
  return {
    input: {
      name: draft.name,
      address: draft.address,
      district: draft.district,
      lat,
      lng,
      price_min_vnd: valueOf(priceMin),
      price_max_vnd: valueOf(priceMax),
      rating: valueOf(rating),
      category: draft.category,
      tags,
      opening_hours: 'entries' in hours ? hours.entries : [],
    },
  };
}

const INVALID_MESSAGE = 'Giá trị chưa hợp lệ.';
const PRICE_RANGE_MESSAGE = 'Giá từ 0 đến 100 000 000 đ.';
const COORDINATES_RANGE_MESSAGE =
  'Tọa độ phải nằm trong TP.HCM (vĩ độ 10.3 - 11.2, kinh độ 106.3 - 107.1).';

/**
 * Vietnamese text for a 422 field code of `POST`/`PATCH /admin/places`
 * (`create_place/command.rs`, `place_fields.rs`, `opening_hours.rs`).
 */
function fieldMessage(field: PlaceField, code: string): string {
  switch (field) {
    case 'name':
      if (code === 'required') return 'Bạn nhập tên nhé.';
      if (code === 'too_long') return 'Tên dài tối đa 100 ký tự.';
      break;
    case 'address':
      if (code === 'required') return 'Bạn nhập địa chỉ nhé.';
      if (code === 'too_long') return 'Địa chỉ dài tối đa 200 ký tự.';
      break;
    case 'district':
      if (code === 'required') return 'Bạn chọn hoặc nhập quận nhé.';
      if (code === 'too_long') return 'Tên quận dài tối đa 50 ký tự.';
      break;
    case 'coordinates':
      if (code === 'required') return 'Bạn dán tọa độ nhé.';
      if (code === 'out_of_range') return COORDINATES_RANGE_MESSAGE;
      break;
    case 'price_min_vnd':
      if (code === 'required') return 'Bạn nhập giá thấp nhất nhé.';
      if (code === 'out_of_range') return PRICE_RANGE_MESSAGE;
      if (code === 'min_above_max') {
        return 'Giá thấp nhất không được lớn hơn giá cao nhất.';
      }
      break;
    case 'price_max_vnd':
      if (code === 'required') return 'Bạn nhập giá cao nhất nhé.';
      if (code === 'out_of_range') return PRICE_RANGE_MESSAGE;
      break;
    case 'rating':
      if (code === 'required') return 'Bạn nhập điểm nhé.';
      if (code === 'out_of_range') return 'Điểm từ 1.0 đến 5.0, bước 0.1.';
      break;
    case 'category':
      if (code === 'required') return 'Bạn chọn loại hình nhé.';
      if (code === 'invalid_choice') return 'Loại hình không hợp lệ.';
      break;
    case 'tags':
      if (code === 'too_many_tags') return TOO_MANY_TAGS_MESSAGE;
      if (code === 'invalid_tag') {
        return 'Mỗi thẻ tối đa 4 từ và 60 ký tự, không có chữ số.';
      }
      break;
    case 'opening_hours':
      if (code === 'invalid_hours') {
        return 'Giờ mở cửa chưa hợp lệ: giờ mở và giờ đóng phải khác nhau, mỗi ngày tối đa 2 ca.';
      }
      if (code === 'overlapping_hours') {
        return 'Các ca bị trùng giờ nhau (kể cả ca qua nửa đêm).';
      }
      break;
  }
  return INVALID_MESSAGE;
}

const SERVER_FIELDS: Record<string, PlaceField> = {
  name: 'name',
  address: 'address',
  district: 'district',
  // `lat` first: one message for the pair is enough.
  lat: 'coordinates',
  lng: 'coordinates',
  price_min_vnd: 'price_min_vnd',
  price_max_vnd: 'price_max_vnd',
  rating: 'rating',
  category: 'category',
  tags: 'tags',
  opening_hours: 'opening_hours',
};

/** A 422 `fields` map → one message per form field; unknown fields dropped. */
export function serverFieldErrors(fields: FieldErrors): PlaceFieldErrors {
  const out: PlaceFieldErrors = {};
  for (const [serverField, formField] of Object.entries(SERVER_FIELDS)) {
    const code = fields[serverField]?.[0];
    if (code === undefined || out[formField] !== undefined) continue;
    out[formField] = fieldMessage(formField, code);
  }
  return out;
}
