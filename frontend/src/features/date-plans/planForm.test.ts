import { checkGiftBudget, checkOutingBudget, checkStartsAt } from './planForm';

const RANGE_TIME = 'Chọn thời gian sau bây giờ và không quá 1 năm tới.';
const RANGE_OUTING = 'Ngân sách đi chơi từ 50k đến 100tr.';
const RANGE_GIFT = 'Ngân sách quà từ 0 đến 100tr.';
const FORMAT = 'Ngân sách là số nguyên, ví dụ 500000.';

const BOUNDS = { now: '2026-12-06T17:00', max: '2027-12-06T17:00' };

test('start time must be after the current minute and at most the max', () => {
  expect(checkStartsAt('', BOUNDS)).toEqual({
    ok: false,
    error: 'Bạn chọn ngày giờ nhé.',
  });
  expect(checkStartsAt('2026-12-06T17:00', BOUNDS)).toEqual({
    ok: false,
    error: RANGE_TIME,
  });
  expect(checkStartsAt('2027-12-06T17:01', BOUNDS)).toEqual({
    ok: false,
    error: RANGE_TIME,
  });
  expect(checkStartsAt('2026-12-06T17:01', BOUNDS)).toEqual({
    ok: true,
    value: '2026-12-06T17:01:00+07:00',
  });
  expect(checkStartsAt('2027-12-06T17:00', BOUNDS)).toEqual({
    ok: true,
    value: '2027-12-06T17:00:00+07:00',
  });
});

test('outing budget is required, whole and 50k to 100tr', () => {
  expect(checkOutingBudget('')).toEqual({
    ok: false,
    error: 'Bạn nhập ngân sách đi chơi nhé.',
  });
  expect(checkOutingBudget('1.5')).toEqual({ ok: false, error: FORMAT });
  expect(checkOutingBudget('49999')).toEqual({
    ok: false,
    error: RANGE_OUTING,
  });
  expect(checkOutingBudget('1000000000')).toEqual({
    ok: false,
    error: RANGE_OUTING,
  });
  expect(checkOutingBudget('100000001')).toEqual({
    ok: false,
    error: RANGE_OUTING,
  });
  expect(checkOutingBudget('500.000')).toEqual({ ok: true, value: 500000 });
});

test('gift budget is optional, whole and 0 to 100tr', () => {
  expect(checkGiftBudget('  ')).toEqual({ ok: true, value: null });
  expect(checkGiftBudget('0')).toEqual({ ok: true, value: 0 });
  expect(checkGiftBudget('abc')).toEqual({ ok: false, error: FORMAT });
  expect(checkGiftBudget('100000001')).toEqual({
    ok: false,
    error: RANGE_GIFT,
  });
  expect(checkGiftBudget('1.000.000.000')).toEqual({
    ok: false,
    error: RANGE_GIFT,
  });
  expect(checkGiftBudget('200000')).toEqual({ ok: true, value: 200000 });
});
