import { ApiError } from '../../shared/api/errors';
import {
  datePlanErrorMessage,
  datePlanFieldErrors,
  datePlanFieldMessage,
  isLocationRequired,
  isPickAlreadySettled,
  systemLineText,
} from './messages';

const GENERIC = 'Đã có lỗi, bạn thử lại sau nhé.';

function validation(fields: Record<string, string[]>): ApiError {
  return new ApiError(422, 'validation_error', undefined, { fields });
}

test('maps every server error code to a message', () => {
  const cases: [number, string, string][] = [
    [409, 'not_linked', 'Chế độ cùng chọn cần liên kết với người ấy trước.'],
    [409, 'plan_closed', 'Buổi hẹn này đã qua hoặc đã hủy.'],
    [409, 'pick_pending', 'Người ấy vừa chọn một chỗ, bạn xem nhé.'],
    [409, 'place_unavailable', 'Chỗ này tạm ngưng, bạn chọn chỗ khác nhé.'],
    [409, 'location_required', 'Cho mèo biết bạn đang ở đâu trước nhé.'],
    [409, 'limit_reached', 'Khung chat đã đầy.'],
    [403, 'not_your_turn', 'Đợi người ấy trả lời nhé.'],
    [409, 'wrong_mode', 'Buổi hẹn này không dùng được thao tác đó.'],
  ];
  for (const [status, code, text] of cases) {
    expect(datePlanErrorMessage(new ApiError(status, code))).toBe(text);
  }
});

test('rate limits, network errors and unknown codes use the shared texts', () => {
  expect(
    datePlanErrorMessage(
      new ApiError(429, 'rate_limited', undefined, { retryAfterSecs: 90 }),
    ),
  ).toBe('Bạn thử nhiều lần quá. Đợi khoảng 2 phút rồi thử lại nhé.');
  expect(datePlanErrorMessage(new ApiError(0, 'network_error'))).toBe(
    'Không kết nối được. Bạn kiểm tra mạng rồi thử lại nhé.',
  );
  expect(datePlanErrorMessage(new ApiError(409, 'something_new'))).toBe(
    GENERIC,
  );
  expect(datePlanErrorMessage(new Error('boom'))).toBe(GENERIC);
});

test('a 404 answering a pick means it was already withdrawn or answered', () => {
  expect(isPickAlreadySettled(new ApiError(404, 'not_found'))).toBe(true);
  expect(isPickAlreadySettled(new ApiError(409, 'plan_closed'))).toBe(false);
  expect(isPickAlreadySettled(new ApiError(403, 'not_your_turn'))).toBe(false);
  expect(isPickAlreadySettled(new Error('boom'))).toBe(false);
});

test('field errors map the first code of each field to a text', () => {
  expect(
    datePlanFieldErrors(
      validation({
        starts_at: ['out_of_range'],
        outing_budget_vnd: ['out_of_range'],
        custom_name: ['too_long', 'required'],
      }),
    ),
  ).toEqual({
    starts_at: 'Chọn thời gian sau bây giờ và không quá 1 năm tới.',
    outing_budget_vnd: 'Ngân sách đi chơi từ 50k đến 100tr.',
    custom_name: 'Tên chỗ dài tối đa 100 ký tự.',
  });
});

test('field errors are empty for anything but a 422 with fields', () => {
  expect(datePlanFieldErrors(new ApiError(409, 'plan_closed'))).toEqual({});
  expect(datePlanFieldErrors(new ApiError(422, 'validation_error'))).toEqual(
    {},
  );
  expect(datePlanFieldErrors(new Error('boom'))).toEqual({});
});

test('field messages cover the date plan fields', () => {
  expect(datePlanFieldMessage('gift_budget_vnd', 'out_of_range')).toBe(
    'Ngân sách quà từ 0 đến 100tr.',
  );
  expect(datePlanFieldMessage('amount_vnd', 'out_of_range')).toBe(
    'Ngân sách quà từ 0 đến 100tr.',
  );
  expect(datePlanFieldMessage('partner_area', 'invalid_choice')).toBe(
    'Bạn chọn một quận trong danh sách nhé.',
  );
  expect(datePlanFieldMessage('area', 'invalid_choice')).toBe(
    'Bạn chọn một quận trong danh sách nhé.',
  );
  expect(datePlanFieldMessage('lat', 'out_of_range')).toBe(
    'Vị trí này nằm ngoài TP.HCM. Bạn chọn quận nhé.',
  );
  expect(datePlanFieldMessage('custom_name', 'required')).toBe(
    'Bạn nhập tên chỗ nhé.',
  );
  expect(datePlanFieldMessage('custom_address', 'required')).toBe(
    'Bạn nhập địa chỉ nhé.',
  );
  expect(datePlanFieldMessage('custom_address', 'too_long')).toBe(
    'Địa chỉ dài tối đa 200 ký tự.',
  );
  expect(datePlanFieldMessage('content', 'exactly_one')).toBe(
    'Giá trị chưa hợp lệ.',
  );
});

test('system lines read from the viewer side', () => {
  const cases: [string, 'me' | 'partner' | null, string][] = [
    ['time_changed', 'me', 'Bạn đã đổi giờ hẹn'],
    ['time_changed', 'partner', 'Người ấy đã đổi giờ hẹn'],
    ['time_changed', null, 'Giờ hẹn đã được đổi'],
    ['budget_changed', 'me', 'Bạn đã đổi ngân sách đi chơi'],
    ['budget_changed', 'partner', 'Người ấy đã đổi ngân sách đi chơi'],
    ['budget_changed', null, 'Ngân sách đi chơi đã được đổi'],
    ['pick_declined', 'me', 'Bạn muốn xem chỗ khác'],
    ['pick_declined', 'partner', 'Người ấy muốn xem chỗ khác'],
    ['pick_declined', null, 'Lựa chọn chưa được đồng ý'],
    ['pick_withdrawn', 'me', 'Bạn đã rút lại lựa chọn'],
    ['pick_withdrawn', 'partner', 'Người ấy đã rút lại lựa chọn'],
    ['pick_withdrawn', null, 'Lựa chọn đã được rút lại'],
    ['confirmed', 'me', 'Chốt kèo! 🎉'],
    ['confirmed', null, 'Chốt kèo! 🎉'],
  ];
  for (const [code, author, text] of cases) {
    expect(systemLineText(code, author, null)).toBe(text);
  }
});

test('only a confirmed line takes the place name', () => {
  expect(systemLineText('confirmed', 'partner', 'Cà phê Mây')).toBe(
    'Chốt kèo! 🎉 Cà phê Mây',
  );
  expect(systemLineText('time_changed', 'me', 'Cà phê Mây')).toBe(
    'Bạn đã đổi giờ hẹn',
  );
});

test('an unknown system code is not shown', () => {
  expect(systemLineText('something_new', 'me', null)).toBeNull();
});

test('isLocationRequired is true for that 409 code only', () => {
  expect(isLocationRequired(new ApiError(409, 'location_required'))).toBe(true);
  expect(isLocationRequired(new ApiError(409, 'plan_closed'))).toBe(false);
  expect(isLocationRequired(new Error('location_required'))).toBe(false);
  expect(isLocationRequired(null)).toBe(false);
});
