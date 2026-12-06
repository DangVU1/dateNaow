import { cancelledText, closedText, isPlanReadOnly } from './planStatus';

const NOW = new Date('2026-12-06T10:00:00Z');

const plan = (
  starts_at: string,
  status: 'active' | 'cancelled' = 'active',
  cancel_reason: 'by_user' | 'unlinked' | null = null,
) => ({ starts_at, status, cancel_reason });

test('a plan is read-only once it has started or was cancelled', () => {
  expect(isPlanReadOnly(plan('2026-12-06T10:01:00Z'), NOW)).toBe(false);
  expect(isPlanReadOnly(plan('2026-12-06T10:00:00Z'), NOW)).toBe(true);
  expect(isPlanReadOnly(plan('2026-12-01T10:00:00Z'), NOW)).toBe(true);
  expect(
    isPlanReadOnly(plan('2026-12-26T12:30:00Z', 'cancelled', 'by_user'), NOW),
  ).toBe(true);
});

test('cancelled text names an unlink', () => {
  expect(cancelledText(plan('x'))).toBeNull();
  expect(cancelledText(plan('x', 'cancelled', 'by_user'))).toBe('Đã hủy');
  expect(cancelledText(plan('x', 'cancelled', 'unlinked'))).toBe(
    'Đã hủy vì đã hủy liên kết',
  );
});

test('closed text prefers cancelled over past', () => {
  expect(closedText(plan('2026-12-26T12:30:00Z'), NOW)).toBeNull();
  expect(closedText(plan('2026-12-01T12:30:00Z'), NOW)).toBe(
    'Buổi hẹn này đã qua.',
  );
  expect(
    closedText(plan('2026-12-01T12:30:00Z', 'cancelled', 'unlinked'), NOW),
  ).toBe('Đã hủy vì đã hủy liên kết');
});
