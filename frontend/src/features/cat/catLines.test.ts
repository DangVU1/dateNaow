import {
  BIRTHDAY,
  gift,
  occasionItem,
  reminder,
  VALENTINE,
} from '../../test/cat';
import type { GiftReasonKind } from '../../shared/api/types';
import {
  budgetQuestion,
  noFitLine,
  occasionRow,
  reminderLine,
  suggestionLine,
} from './catLines';
import { casualTarget, occasionTarget, planTarget } from './giftFlow';

const valentine = occasionTarget(VALENTINE);
const birthday = occasionTarget(BIRTHDAY);
const plan = planTarget({ id: 'plan-1', starts_at: '2026-12-26T12:30:00Z' });

test('reminder lines follow the stage and what is prepared (P50)', () => {
  expect(reminderLine(reminder())).toBe(
    'Còn 5 ngày nữa là sinh nhật người ấy, bạn muốn chuẩn bị gì không?',
  );
  const late = { stage: 'late', days_left: 2, occasion: VALENTINE } as const;
  expect(
    reminderLine(reminder({ ...late, prepared: true, has_plan: true })),
  ).toBe('Còn 2 ngày nữa, bạn đã sẵn sàng cho buổi date chưa?');
  expect(reminderLine(reminder({ ...late, prepared: true }))).toBe(
    'Còn 2 ngày nữa là Valentine, bạn đã sẵn sàng chưa?',
  );
  expect(reminderLine(reminder(late))).toBe(
    'Chỉ còn 2 ngày nữa thôi, bạn chưa chuẩn bị gì nè!',
  );
});

test('suggestion lines use the template of each reason (P55)', () => {
  const line = (
    kind: GiftReasonKind,
    tag: string | null = null,
    target = valentine,
  ) => suggestionLine(gift({ reason: { kind, tag } }), target);

  expect(line('very_wanted')).toBe(
    'Người ấy đang rất muốn có nến thơm đó. Tầm 300k là vừa đẹp!',
  );
  expect(line('liked_tag', 'thư giãn')).toBe(
    'Người ấy từng nói thích thư giãn. Nến thơm tầm 300k là vừa đẹp!',
  );
  expect(line('occasion')).toBe(
    'Valentine mà tặng nến thơm tầm 300k là hợp lắm!',
  );
  expect(line('occasion', null, birthday)).toBe(
    'Sinh nhật người ấy mà tặng nến thơm tầm 300k là hợp lắm!',
  );
  expect(line('budget_fit')).toBe(
    'Nến thơm tầm 300k là vừa đẹp với ngân sách của bạn!',
  );
  // The server always sends the tag; without one the price is the reason.
  expect(line('liked_tag', null)).toBe(line('budget_fit'));
});

test('a price range is written once per end', () => {
  expect(
    suggestionLine(
      gift({
        price: { min_vnd: 200_000, max_vnd: 300_000 },
        reason: { kind: 'budget_fit', tag: null },
      }),
      valentine,
    ),
  ).toBe('Nến thơm tầm 200k-300k là vừa đẹp với ngân sách của bạn!');
});

test('names with their own capitals are left alone', () => {
  const lines = (gift_name: string) => [
    suggestionLine(gift({ gift_name }), valentine),
    suggestionLine(
      gift({ gift_name, reason: { kind: 'budget_fit', tag: null } }),
      valentine,
    ),
  ];
  expect(lines('LEGO xe hơi')[0]).toContain('muốn có LEGO xe hơi đó');
  expect(lines('iPhone')[1]).toMatch(/^iPhone tầm/);
  expect(lines('đèn ngủ')[1]).toMatch(/^Đèn ngủ tầm/);
  expect(lines('Đèn ngủ')[0]).toContain('muốn có đèn ngủ đó');
});

test('the budget question names the occasion (P53)', () => {
  expect(budgetQuestion(birthday)).toBe(
    'Bạn định dành bao nhiêu cho quà sinh nhật người ấy này?',
  );
  expect(budgetQuestion(plan)).toBe(
    'Bạn định dành bao nhiêu cho quà buổi hẹn tối thứ 7 này?',
  );
  expect(budgetQuestion(casualTarget())).toBe(
    'Bạn định dành bao nhiêu cho quà date thường này?',
  );
});

test('nothing fits: the line says the budget when it is known', () => {
  expect(noFitLine({ ...valentine, budgetVnd: 50_000 })).toBe(
    'Mèo chưa tìm được món nào vừa 50k. Bạn thử đổi ngân sách nhé.',
  );
  expect(noFitLine(valentine)).toBe(
    'Mèo chưa tìm được món nào vừa ngân sách của bạn. Bạn thử đổi ngân sách nhé.',
  );
});

test('an occasion row has its name, date and days left (P52)', () => {
  expect(occasionRow(occasionItem({ days_left: 64 }))).toBe(
    'Valentine · 14/02 · còn 64 ngày',
  );
  expect(
    occasionRow({
      kind: 'holiday',
      holiday: 'womens_day',
      date: '2027-03-08',
      days_left: 0,
    }),
  ).toBe('Ngày 8/3 · 08/03 · hôm nay');
});
