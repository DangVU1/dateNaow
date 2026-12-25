import type { GiftOccasionItemDto, OccasionDto } from '../../shared/api/types';
import {
  capitalizeFirst,
  GIFT_OCCASION_LABELS,
  GIFT_OCCASIONS,
  HOLIDAY_LABELS,
  occasionDate,
  occasionLabel,
} from './occasions';

function occasion(overrides: Partial<OccasionDto> = {}): OccasionDto {
  return {
    key: 'valentine-2027-02-14',
    kind: 'holiday',
    holiday: 'valentine',
    date: '2027-02-14',
    plan_id: null,
    ...overrides,
  };
}

const PLAN = occasion({
  key: 'plan-01936f3a-1b2c-7d4e-8f00-112233445566',
  kind: 'date_plan',
  holiday: null,
  date: null,
  plan_id: '01936f3a-1b2c-7d4e-8f00-112233445566',
});

test('occasion labels cover every holiday code', () => {
  expect(HOLIDAY_LABELS).toEqual({
    valentine: 'Valentine',
    white_valentine: 'Valentine Trắng',
    womens_day: 'ngày 8/3',
    vn_womens_day: 'ngày 20/10',
    mens_day: 'ngày Quốc tế Nam giới',
    christmas: 'Giáng sinh',
    qixi: 'Thất tịch',
  });
  expect(GIFT_OCCASION_LABELS).toEqual({
    ...HOLIDAY_LABELS,
    birthday: 'sinh nhật người ấy',
    anniversary: 'ngày kỷ niệm',
  });
  // The backend's `OccasionTag::ALL`.
  expect(GIFT_OCCASIONS).toEqual([
    'valentine',
    'white_valentine',
    'womens_day',
    'vn_womens_day',
    'mens_day',
    'christmas',
    'qixi',
    'birthday',
    'anniversary',
  ]);
});

test('an occasion is named by its holiday or its kind', () => {
  expect(occasionLabel(occasion())).toBe('Valentine');
  expect(occasionLabel(occasion({ holiday: 'womens_day' }))).toBe('ngày 8/3');
  expect(occasionLabel(occasion({ kind: 'birthday', holiday: null }))).toBe(
    'sinh nhật người ấy',
  );
  // An item of `GET /gifts/occasions` works too.
  const item: GiftOccasionItemDto = {
    key: 'anniversary-2027-06-01',
    kind: 'anniversary',
    holiday: null,
    date: '2027-06-01',
    days_left: 158,
    my_budget_vnd: null,
  };
  expect(occasionLabel(item)).toBe('ngày kỷ niệm');
});

test('a plan is named by its start time when the caller knows it', () => {
  // Saturday 12/12/2026 19:00 in Vietnam.
  expect(occasionLabel(PLAN, '2026-12-12T12:00:00Z')).toBe(
    'buổi hẹn tối thứ 7',
  );
  expect(occasionLabel(PLAN)).toBe('buổi hẹn');
  expect(occasionLabel(PLAN, 'not a date')).toBe('buổi hẹn');
});

test('occasion date is dd/MM in any time zone, or empty without a date', () => {
  for (const tz of ['UTC', 'America/Los_Angeles', 'Asia/Tokyo']) {
    vi.stubEnv('TZ', tz);
    try {
      expect(occasionDate(occasion())).toBe('14/02');
    } finally {
      vi.unstubAllEnvs();
    }
  }
  expect(occasionDate(PLAN)).toBe('');
  expect(occasionDate({ date: 'soon' })).toBe('');
});

test('capitalizeFirst changes the first letter only', () => {
  expect(capitalizeFirst('ngày Quốc tế Nam giới')).toBe(
    'Ngày Quốc tế Nam giới',
  );
  expect(capitalizeFirst('Valentine')).toBe('Valentine');
  expect(capitalizeFirst('')).toBe('');
});
