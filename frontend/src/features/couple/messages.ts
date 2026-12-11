import { ApiError } from '../../shared/api/errors';
import { anyErrorMessage } from '../auth/messages';

export const ALREADY_LINKED_MESSAGE = 'Bạn đang liên kết với một người rồi.';
export const INVALID_DATE_MESSAGE = 'Ngày này chưa hợp lệ.';
export const COPIED_MESSAGE = 'Đã sao chép.';
export const COPY_FAILED_MESSAGE =
  'Chưa sao chép được. Bạn chép link ở trên bằng tay nhé.';

const CODE_MESSAGES: Readonly<Record<string, string>> = {
  invalid_or_expired: 'Mã này không đúng, đã hết hạn hoặc đã được dùng.',
  own_code: 'Đây là mã của chính bạn. Gửi mã này cho người ấy nhé.',
  invalid_format: 'Mã có dạng MEO- và 6 ký tự, ví dụ MEO-7K3QXD.',
};

/** Where an error from redeeming a code is shown. */
export interface RedeemErrorText {
  /** Under the code input: a 422 `code` field error. */
  field: string | null;
  /** Above the form: everything else (409, 429, network, 500). */
  form: string | null;
}

export function redeemErrorText(err: unknown): RedeemErrorText {
  if (err instanceof ApiError) {
    const code = err.fields?.code?.[0];
    if (err.status === 422 && code !== undefined) {
      return {
        field: CODE_MESSAGES[code] ?? CODE_MESSAGES.invalid_format,
        form: null,
      };
    }
  }
  return { field: null, form: linkErrorMessage(err) };
}

/** The server says this user is already in a couple (409). */
export function isAlreadyLinked(err: unknown): boolean {
  return err instanceof ApiError && err.code === 'already_linked';
}

/**
 * Text for a create-invite or redeem error that is not a code field error:
 * `already_linked`, 429 with its wait time, network, or the generic text.
 */
export function linkErrorMessage(err: unknown): string {
  if (isAlreadyLinked(err)) return ALREADY_LINKED_MESSAGE;
  return anyErrorMessage(err);
}

/** At most this many letters, digits, spaces and dashes is shown as a code. */
const PLAUSIBLE_CODE = /^[\sA-Za-z0-9-]{1,20}$/;

/**
 * The `?code` of an invite link, or `null` when it is missing or cannot be a
 * code, so arbitrary text from a link is never shown on the page.
 */
export function linkCodeFromParam(param: string | null): string | null {
  const trimmed = param?.trim() ?? '';
  return trimmed !== '' && PLAUSIBLE_CODE.test(trimmed) ? trimmed : null;
}

export const MISSING_CODE_MESSAGE =
  'Link này thiếu mã mời. Bạn nhập mã ở trang Người ấy nhé.';

/** Error text for saving or clearing the anniversary date. */
export function anniversaryErrorMessage(err: unknown): string {
  if (
    err instanceof ApiError &&
    err.status === 422 &&
    err.fields?.anniversary_on !== undefined
  ) {
    return INVALID_DATE_MESSAGE;
  }
  return anyErrorMessage(err);
}

/** The server's limit for a partner nickname, after cleaning (#34). */
export const NICKNAME_MAX_CHARS = 30;
export const NICKNAME_TOO_LONG_MESSAGE = 'Biệt danh dài tối đa 30 ký tự.';

/**
 * The nickname as the server stores it: NFC, zero-width spaces and BOMs
 * removed, trimmed, inner runs of spaces collapsed to one; `null` when
 * blank (which clears it).
 */
export function cleanNickname(value: string): string | null {
  const cleaned = value
    .normalize('NFC')
    .replace(/[\u200B\uFEFF]/gu, '')
    .trim()
    .replace(/\s+/gu, ' ');
  return cleaned === '' ? null : cleaned;
}

/** True past `NICKNAME_MAX_CHARS` characters (not UTF-16 units). */
export function isNicknameTooLong(nickname: string): boolean {
  return Array.from(nickname).length > NICKNAME_MAX_CHARS;
}

/** Error text for saving or clearing the partner nickname. */
export function nicknameErrorMessage(err: unknown): string {
  if (err instanceof ApiError && err.status === 422) {
    return err.fields?.nickname?.[0] === 'too_long'
      ? NICKNAME_TOO_LONG_MESSAGE
      : 'Giá trị chưa hợp lệ.';
  }
  return anyErrorMessage(err);
}

// Vietnam has no daylight saving time: always UTC+7 (P28). Dates are shifted
// by hand and read with the `getUTC*` methods so the result never depends on
// the device's time zone.
const VN_OFFSET_MS = 7 * 60 * 60 * 1000;

function vnParts(instant: Date) {
  const shifted = new Date(instant.getTime() + VN_OFFSET_MS);
  return {
    year: String(shifted.getUTCFullYear()).padStart(4, '0'),
    month: String(shifted.getUTCMonth() + 1).padStart(2, '0'),
    day: String(shifted.getUTCDate()).padStart(2, '0'),
    hours: String(shifted.getUTCHours()).padStart(2, '0'),
    minutes: String(shifted.getUTCMinutes()).padStart(2, '0'),
  };
}

/** "Mã dùng được tới 14:05 ngày 29/11", from an RFC 3339 timestamp. */
export function inviteExpiryText(expiresAt: string): string {
  const p = vnParts(new Date(expiresAt));
  return `Mã dùng được tới ${p.hours}:${p.minutes} ngày ${p.day}/${p.month}`;
}

/** "Từ ngày 28/11/2026", from an RFC 3339 timestamp, in Vietnam time. */
export function linkedSinceText(linkedAt: string): string {
  const p = vnParts(new Date(linkedAt));
  return `Từ ngày ${p.day}/${p.month}/${p.year}`;
}

/** Today in Vietnam as `YYYY-MM-DD`, the format of `<input type="date">`. */
export function vnTodayIso(now: Date = new Date()): string {
  const p = vnParts(now);
  return `${p.year}-${p.month}-${p.day}`;
}
