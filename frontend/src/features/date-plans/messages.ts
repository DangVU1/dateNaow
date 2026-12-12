import { ApiError, isNotFound } from '../../shared/api/errors';
import type { ChatAuthor } from '../../shared/api/types';
import { anyErrorMessage } from '../auth/messages';

/** Texts for the date plan error codes (409, and 403 `not_your_turn`). */
const CODE_MESSAGES: Readonly<Record<string, string>> = {
  not_linked: 'Chế độ cùng chọn cần liên kết với người ấy trước.',
  plan_closed: 'Buổi hẹn này đã qua hoặc đã hủy.',
  pick_pending: 'Người ấy vừa chọn một chỗ, bạn xem nhé.',
  place_unavailable: 'Chỗ này tạm ngưng, bạn chọn chỗ khác nhé.',
  location_required: 'Cho mèo biết bạn đang ở đâu trước nhé.',
  limit_reached: 'Khung chat đã đầy.',
  not_your_turn: 'Đợi người ấy trả lời nhé.',
  wrong_mode: 'Buổi hẹn này không dùng được thao tác đó.',
};

/**
 * Text for an error from a date plan or place call. A code of its own wins;
 * 429 (with its wait time), network errors and anything else use the shared
 * texts of plan 1 (`anyErrorMessage`).
 */
export function datePlanErrorMessage(err: unknown): string {
  if (err instanceof ApiError && Object.hasOwn(CODE_MESSAGES, err.code)) {
    return CODE_MESSAGES[err.code];
  }
  return anyErrorMessage(err);
}

/**
 * True for the server's 409 `location_required`: it has no location of the
 * user's own for this plan, so suggestions cannot be computed.
 */
export function isLocationRequired(err: unknown): boolean {
  return err instanceof ApiError && err.code === 'location_required';
}

/**
 * True when answering (♥ / ✕) a pick failed with 404: the partner withdrew
 * it, or it was already answered. That is not an error to show: close the
 * dialog and reload the plan.
 */
export function isPickAlreadySettled(err: unknown): boolean {
  return isNotFound(err);
}

const AREA_MESSAGE = 'Bạn chọn một quận trong danh sách nhé.';
const OUTSIDE_CITY_MESSAGE = 'Vị trí này nằm ngoài TP.HCM. Bạn chọn quận nhé.';
const GIFT_BUDGET_MESSAGE = 'Ngân sách quà từ 0 đến 100tr.';

/** Texts by field, then by code. */
const FIELD_MESSAGES: Readonly<
  Record<string, Readonly<Record<string, string>>>
> = {
  starts_at: {
    out_of_range: 'Chọn thời gian sau bây giờ và không quá 1 năm tới.',
  },
  outing_budget_vnd: { out_of_range: 'Ngân sách đi chơi từ 50k đến 100tr.' },
  gift_budget_vnd: { out_of_range: GIFT_BUDGET_MESSAGE },
  amount_vnd: { out_of_range: GIFT_BUDGET_MESSAGE },
  partner_area: { invalid_choice: AREA_MESSAGE },
  area: { invalid_choice: AREA_MESSAGE },
  lat: { out_of_range: OUTSIDE_CITY_MESSAGE },
  lng: { out_of_range: OUTSIDE_CITY_MESSAGE },
  custom_name: {
    required: 'Bạn nhập tên chỗ nhé.',
    too_long: 'Tên chỗ dài tối đa 100 ký tự.',
  },
  custom_address: {
    required: 'Bạn nhập địa chỉ nhé.',
    too_long: 'Địa chỉ dài tối đa 200 ký tự.',
  },
};

/**
 * Vietnamese text for a 422 field error of the date plan API. Codes the
 * forms cannot cause (e.g. `content: exactly_one`) get the generic text.
 */
export function datePlanFieldMessage(field: string, code: string): string {
  const byCode = Object.hasOwn(FIELD_MESSAGES, field)
    ? FIELD_MESSAGES[field]
    : undefined;
  const text =
    byCode !== undefined && Object.hasOwn(byCode, code)
      ? byCode[code]
      : undefined;
  return text ?? 'Giá trị chưa hợp lệ.';
}

/**
 * Field name to text for a 422 with `fields`, from the first code of each
 * field (as plan 2 shows them next to the inputs); `{}` for anything else.
 */
export function datePlanFieldErrors(err: unknown): Record<string, string> {
  if (!(err instanceof ApiError) || err.status !== 422) return {};
  const out: Record<string, string> = {};
  for (const [field, codes] of Object.entries(err.fields ?? {})) {
    const code = codes[0];
    if (code !== undefined) out[field] = datePlanFieldMessage(field, code);
  }
  return out;
}

/** System line texts by code: for me, for the partner, with no author. */
const SYSTEM_LINES: Readonly<
  Record<string, Readonly<Record<ChatAuthor | 'none', string>>>
> = {
  time_changed: {
    me: 'Bạn đã đổi giờ hẹn',
    partner: 'Người ấy đã đổi giờ hẹn',
    none: 'Giờ hẹn đã được đổi',
  },
  budget_changed: {
    me: 'Bạn đã đổi ngân sách đi chơi',
    partner: 'Người ấy đã đổi ngân sách đi chơi',
    none: 'Ngân sách đi chơi đã được đổi',
  },
  // The author is the one who declined (✕).
  pick_declined: {
    me: 'Bạn muốn xem chỗ khác',
    partner: 'Người ấy muốn xem chỗ khác',
    none: 'Lựa chọn chưa được đồng ý',
  },
  pick_withdrawn: {
    me: 'Bạn đã rút lại lựa chọn',
    partner: 'Người ấy đã rút lại lựa chọn',
    none: 'Lựa chọn đã được rút lại',
  },
};

const CONFIRMED_LINE = 'Chốt kèo! 🎉';

/**
 * The text of a system line as the signed-in user reads it (P35): "Bạn …"
 * for their own action, "Người ấy …" for the partner's, a neutral text when
 * the author's account is gone (`null`). `confirmedPlace` is appended to a
 * `confirmed` line only; pass it for the current confirmation (the last
 * such line) and `null` elsewhere. `null` for a code this app does not
 * know: such a line is not shown.
 */
export function systemLineText(
  code: string,
  author: ChatAuthor | null,
  confirmedPlace: string | null,
): string | null {
  if (code === 'confirmed') {
    return confirmedPlace === null
      ? CONFIRMED_LINE
      : `${CONFIRMED_LINE} ${confirmedPlace}`;
  }
  if (!Object.hasOwn(SYSTEM_LINES, code)) return null;
  return SYSTEM_LINES[code][author ?? 'none'];
}
