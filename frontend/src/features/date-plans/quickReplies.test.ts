import { QUICK_REPLIES, quickReplyText } from './quickReplies';

test('quick replies follow the P35 order with the backend codes', () => {
  expect(QUICK_REPLIES).toEqual([
    { code: 'too_far', text: 'Chỗ này xa quá' },
    { code: 'too_pricey', text: 'Đắt quá nè' },
    { code: 'somewhere_else', text: 'Đi chỗ khác nha' },
    { code: 'looks_good', text: 'Chỗ này được đó!' },
    { code: 'let_me_look', text: 'Để mình xem thêm' },
    { code: 'next_time', text: 'Để hôm khác đi chỗ này nha' },
  ]);
});

test('quickReplyText finds the text of a known code', () => {
  expect(quickReplyText('too_pricey')).toBe('Đắt quá nè');
  expect(quickReplyText('next_time')).toBe('Để hôm khác đi chỗ này nha');
});

test('an unknown quick reply code has no text, so it is not shown', () => {
  expect(quickReplyText('see_you_soon')).toBeNull();
  expect(quickReplyText('TOO_FAR')).toBeNull();
  expect(quickReplyText('')).toBeNull();
  expect(quickReplyText('toString')).toBeNull();
});
