import { ApiError } from '../../shared/api/errors';
import {
  cleanNickname,
  inviteExpiryText,
  isNicknameTooLong,
  linkedSinceText,
  linkErrorMessage,
  nicknameErrorMessage,
  redeemErrorText,
  vnTodayIso,
} from './messages';

const ALREADY_LINKED = 'Bạn đang liên kết với một người rồi.';

test('vnTodayIso switches day at 17:00 UTC (midnight in Vietnam)', () => {
  expect(vnTodayIso(new Date('2026-11-28T16:59:59Z'))).toBe('2026-11-28');
  expect(vnTodayIso(new Date('2026-11-28T17:00:00Z'))).toBe('2026-11-29');
  // Across a year boundary.
  expect(vnTodayIso(new Date('2026-12-31T17:00:00Z'))).toBe('2027-01-01');
});

test('inviteExpiryText shows Vietnam time', () => {
  expect(inviteExpiryText('2026-11-29T07:05:00Z')).toBe(
    'Mã dùng được tới 14:05 ngày 29/11',
  );
  expect(inviteExpiryText('2026-11-28T17:00:00Z')).toBe(
    'Mã dùng được tới 00:00 ngày 29/11',
  );
});

test('linkedSinceText shows the Vietnam date', () => {
  expect(linkedSinceText('2026-11-27T18:30:00Z')).toBe('Từ ngày 28/11/2026');
  expect(linkedSinceText('2026-01-05T09:00:00Z')).toBe('Từ ngày 05/01/2026');
});

test('linkErrorMessage and redeemErrorText share the already_linked text', () => {
  const conflict = new ApiError(409, 'already_linked');
  expect(linkErrorMessage(conflict)).toBe(ALREADY_LINKED);
  expect(redeemErrorText(conflict)).toEqual({
    field: null,
    form: ALREADY_LINKED,
  });
  expect(linkErrorMessage(new Error('boom'))).toBe(
    'Đã có lỗi, bạn thử lại sau nhé.',
  );
});

test('cleanNickname trims and collapses spaces like the server', () => {
  expect(cleanNickname('  Gấu   nhỏ ')).toBe('Gấu nhỏ');
  expect(cleanNickname('   ')).toBeNull();
  expect(cleanNickname('')).toBeNull();
});

test('cleanNickname composes to NFC and drops zero-width spaces', () => {
  // "ữ" as u + combining horn + combining tilde.
  expect(cleanNickname('u\u031B\u0303')).toBe('ữ');
  expect(cleanNickname('\uFEFFGấu\u200B nhỏ')).toBe('Gấu nhỏ');
  expect(cleanNickname('\u200B')).toBeNull();
});

test('isNicknameTooLong counts characters, not UTF-16 units', () => {
  expect(isNicknameTooLong('a'.repeat(30))).toBe(false);
  expect(isNicknameTooLong('a'.repeat(31))).toBe(true);
  // 30 emoji are 60 UTF-16 units but 30 characters.
  expect(isNicknameTooLong('🐻'.repeat(30))).toBe(false);
});

test('nicknameErrorMessage names the limit for too_long', () => {
  const tooLong = new ApiError(422, 'validation_error', undefined, {
    fields: { nickname: ['too_long'] },
  });
  expect(nicknameErrorMessage(tooLong)).toBe('Biệt danh dài tối đa 30 ký tự.');
  expect(nicknameErrorMessage(new Error('boom'))).toBe(
    'Đã có lỗi, bạn thử lại sau nhé.',
  );
});
