// What the cat says about gifts (P50, P52, P53, P55). Built from gift names,
// tags, prices and occasion names only: the server never sends a wish's text.
import type {
  CatReminderBubbleDto,
  GiftOccasionItemDto,
  GiftSuggestionDto,
} from '../../shared/api/types';
import { formatVnd, formatVndRange } from '../../shared/money';
import type { GiftTarget } from './giftFlow';
import { capitalizeFirst, occasionDate, occasionLabel } from './occasions';

export const ASK_KIND_LINE = 'Quà này cho dịp lễ hay đi date thường?';
export const PICK_OCCASION_LINE = 'Dịp nào vậy bạn?';
export const PICK_PLAN_LINE = 'Quà cho buổi hẹn nào?';
export const THINKING_LINE = 'Mèo đang nghĩ…';
export const EXHAUSTED_LINE =
  'Mèo hết ý rồi. Bạn thử đổi ngân sách hoặc tự lo quà nhé.';
export const GONE_LINES = {
  plan: 'Buổi hẹn này đã qua hoặc đã hủy.',
  occasion: 'Dịp này không còn nữa, bạn chọn lại nhé.',
} as const;

/** "LEGO", "iPhone": a name with capitals of its own is left as it is. */
function hasOwnCapitals(text: string): boolean {
  const rest = text.split(/\s/, 1)[0].slice(1);
  return rest !== rest.toLowerCase();
}

/** {Món}: a name at the start of a sentence. */
function atStart(name: string): string {
  return hasOwnCapitals(name) ? name : capitalizeFirst(name);
}

/** {món}: a name inside a sentence. */
function inside(name: string): string {
  return hasOwnCapitals(name)
    ? name
    : name.charAt(0).toLowerCase() + name.slice(1);
}

/** P50: the line of an early or late reminder. */
export function reminderLine({
  stage,
  prepared,
  has_plan,
  days_left,
  occasion,
}: CatReminderBubbleDto): string {
  const days = String(days_left);
  const label = occasionLabel(occasion);
  if (stage === 'early') {
    return `Còn ${days} ngày nữa là ${label}, bạn muốn chuẩn bị gì không?`;
  }
  if (!prepared) {
    return `Chỉ còn ${days} ngày nữa thôi, bạn chưa chuẩn bị gì nè!`;
  }
  return has_plan
    ? `Còn ${days} ngày nữa, bạn đã sẵn sàng cho buổi date chưa?`
    : `Còn ${days} ngày nữa là ${label}, bạn đã sẵn sàng chưa?`;
}

/** P55: one template per reason; the price is the reason of last resort. */
export function suggestionLine(
  { gift_name, price, reason }: GiftSuggestionDto,
  target: GiftTarget,
): string {
  const cost = `tầm ${formatVndRange(price.min_vnd, price.max_vnd)}`;
  switch (reason.kind) {
    case 'very_wanted':
      return `Người ấy đang rất muốn có ${inside(gift_name)} đó. ${capitalizeFirst(cost)} là vừa đẹp!`;
    case 'occasion':
      return `${atStart(target.label)} mà tặng ${inside(gift_name)} ${cost} là hợp lắm!`;
    case 'liked_tag':
      if (reason.tag !== null) {
        return `Người ấy từng nói thích ${inside(reason.tag)}. ${atStart(gift_name)} ${cost} là vừa đẹp!`;
      }
  }
  return `${atStart(gift_name)} ${cost} là vừa đẹp với ngân sách của bạn!`;
}

/** P53: the first question for an occasion without a budget. */
export function budgetQuestion(target: GiftTarget): string {
  return `Bạn định dành bao nhiêu cho quà ${target.label} này?`;
}

/** P53: no gift fits the budget. */
export function noFitLine({ budgetVnd }: GiftTarget): string {
  const budget =
    budgetVnd === null ? 'ngân sách của bạn' : formatVnd(budgetVnd);
  return `Mèo chưa tìm được món nào vừa ${budget}. Bạn thử đổi ngân sách nhé.`;
}

/** "Valentine · 14/02 · còn 64 ngày" (P52). */
export function occasionRow(
  item: Pick<GiftOccasionItemDto, 'kind' | 'holiday' | 'date' | 'days_left'>,
): string {
  const days =
    item.days_left === 0 ? 'hôm nay' : `còn ${String(item.days_left)} ngày`;
  return `${capitalizeFirst(occasionLabel(item))} · ${occasionDate(item)} · ${days}`;
}
