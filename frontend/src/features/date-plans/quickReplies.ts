import type { QuickReplyCode } from '../../shared/api/types';

export interface QuickReply {
  code: QuickReplyCode;
  text: string;
}

/**
 * The chat's quick replies in P35 order. Only the code is sent; the text
 * lives here, so the chat has no free text (spec §6.6).
 */
export const QUICK_REPLIES: readonly QuickReply[] = [
  { code: 'too_far', text: 'Chỗ này xa quá' },
  { code: 'too_pricey', text: 'Đắt quá nè' },
  { code: 'somewhere_else', text: 'Đi chỗ khác nha' },
  { code: 'looks_good', text: 'Chỗ này được đó!' },
  { code: 'let_me_look', text: 'Để mình xem thêm' },
  { code: 'next_time', text: 'Để hôm khác đi chỗ này nha' },
];

/**
 * The text of a quick reply code from the server, or `null` for a code this
 * app does not know (a newer server may add one): such a line is not shown.
 */
export function quickReplyText(code: string): string | null {
  return QUICK_REPLIES.find((reply) => reply.code === code)?.text ?? null;
}
