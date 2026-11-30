import type { KeywordKind } from '../../shared/api/types';

/** Every kind, in the order the filter and the form list them. */
export const KEYWORD_KINDS: readonly KeywordKind[] = [
  'gift',
  'context',
  'intensity',
  'negation',
  'stopword',
  'alias',
];

export const KIND_LABELS: Record<KeywordKind, string> = {
  gift: 'Món quà',
  context: 'Ngữ cảnh',
  intensity: 'Mức độ muốn',
  negation: 'Phủ định',
  stopword: 'Từ bỏ qua',
  alias: 'Teencode',
};

export function isKeywordKind(value: string): value is KeywordKind {
  return (KEYWORD_KINDS as readonly string[]).includes(value);
}

/** `gift_name` is only for gift (P19). */
export const takesGiftName = (kind: KeywordKind) => kind === 'gift';
/** Tags are only for gift and context (P19). */
export const takesTags = (kind: KeywordKind) =>
  kind === 'gift' || kind === 'context';
/** `replacement` is only for alias (P19). */
export const takesReplacement = (kind: KeywordKind) => kind === 'alias';

/** 409 `keyword_exists`: same kind and phrase already stored. */
export const KEYWORD_EXISTS_MESSAGE = 'Từ khóa này đã có trong nhóm.';
