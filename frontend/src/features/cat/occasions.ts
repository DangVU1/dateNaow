// Names and dates of the gift occasions, as the app writes them (P55).

import type {
  GiftOccasionCode,
  HolidayCode,
  OccasionDto,
} from '../../shared/api/types';
import { planTitle } from '../date-plans/format';

/** Written as inside a sentence; see `capitalizeFirst` for a line start. */
export const HOLIDAY_LABELS: Record<HolidayCode, string> = {
  valentine: 'Valentine',
  white_valentine: 'Valentine Trắng',
  womens_day: 'ngày 8/3',
  vn_womens_day: 'ngày 20/10',
  mens_day: 'ngày Quốc tế Nam giới',
  christmas: 'Giáng sinh',
  qixi: 'Thất tịch',
};

export const GIFT_OCCASION_LABELS: Record<GiftOccasionCode, string> = {
  ...HOLIDAY_LABELS,
  birthday: 'sinh nhật người ấy',
  anniversary: 'ngày kỷ niệm',
};

/** Every occasion a gift idea can fit, in the backend's order. */
export const GIFT_OCCASIONS: readonly GiftOccasionCode[] = [
  'valentine',
  'white_valentine',
  'womens_day',
  'vn_womens_day',
  'mens_day',
  'christmas',
  'qixi',
  'birthday',
  'anniversary',
];

/** "ngày 8/3" → "Ngày 8/3", for a label that starts a line. */
export function capitalizeFirst(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

function lowerFirst(text: string): string {
  return text.charAt(0).toLowerCase() + text.slice(1);
}

/**
 * "Valentine", "sinh nhật người ấy", "buổi hẹn tối thứ 7". The API sends no
 * start time with a `date_plan` occasion: pass the plan's `starts_at` when
 * it is known, else the label is the plain "buổi hẹn".
 */
export function occasionLabel(
  occasion: Pick<OccasionDto, 'kind' | 'holiday'>,
  planStartsAt?: string,
): string {
  switch (occasion.kind) {
    case 'holiday':
      // The server always sends the code of a holiday.
      return occasion.holiday === null
        ? 'ngày lễ'
        : HOLIDAY_LABELS[occasion.holiday];
    case 'birthday':
    case 'anniversary':
      return GIFT_OCCASION_LABELS[occasion.kind];
    case 'date_plan':
      return planStartsAt === undefined
        ? 'buổi hẹn'
        : lowerFirst(planTitle(planStartsAt));
  }
}

/**
 * "14/02" from `YYYY-MM-DD`, or "" without a date (a plan). Read as text:
 * a calendar day has no time zone.
 */
export function occasionDate(occasion: Pick<OccasionDto, 'date'>): string {
  const match = /^\d{4}-(\d{2})-(\d{2})$/.exec(occasion.date ?? '');
  return match === null ? '' : `${match[2]}/${match[1]}`;
}
