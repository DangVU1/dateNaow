// Pure helpers of the admin gift idea form: mapping what the admin types to
// `GiftIdeaInput` and back, and the Vietnamese field messages.

import type { FieldErrors } from '../../shared/api/errors';
import type {
  AdminGiftIdeaDto,
  GiftIdeaInput,
  GiftOccasionCode,
} from '../../shared/api/types';
import { parseVnd } from '../../shared/money';
import { GIFT_OCCASIONS } from '../cat/occasions';
import {
  MAX_TAGS,
  parseTags,
  PRICE_FORMAT_MESSAGE,
  PRICE_RANGE_MESSAGE,
  TOO_MANY_TAGS_MESSAGE,
} from './placeForm';

export interface GiftIdeaDraft {
  name: string;
  /** `''` for no type. */
  giftType: string;
  priceMin: string;
  priceMax: string;
  /** Comma separated. */
  tags: string;
  /** In the order they were ticked. */
  occasions: GiftOccasionCode[];
}

export function emptyGiftIdeaDraft(): GiftIdeaDraft {
  return {
    name: '',
    giftType: '',
    priceMin: '',
    priceMax: '',
    tags: '',
    occasions: [],
  };
}

export function draftFromGiftIdea(idea: AdminGiftIdeaDto): GiftIdeaDraft {
  return {
    name: idea.name,
    giftType: idea.gift_type ?? '',
    priceMin: String(idea.price_min_vnd),
    priceMax: String(idea.price_max_vnd),
    tags: idea.tags.join(', '),
    occasions: idea.occasions,
  };
}

/** Form fields that can carry a message, named like the server's. */
const FIELDS = [
  'name',
  'gift_type',
  'price_min_vnd',
  'price_max_vnd',
  'tags',
  'occasions',
] as const;

export type GiftIdeaField = (typeof FIELDS)[number];

export type GiftIdeaFieldErrors = Partial<Record<GiftIdeaField, string>>;

/**
 * Checks only what the server cannot read (whole numbers) and the number of
 * tags; ranges and lengths are the server's (422).
 */
export function toGiftIdeaInput(
  draft: GiftIdeaDraft,
): { input: GiftIdeaInput } | { errors: GiftIdeaFieldErrors } {
  const errors: GiftIdeaFieldErrors = {};
  const priceMin = parseVnd(draft.priceMin);
  if (!priceMin.ok) errors.price_min_vnd = PRICE_FORMAT_MESSAGE;
  const priceMax = parseVnd(draft.priceMax);
  if (!priceMax.ok) errors.price_max_vnd = PRICE_FORMAT_MESSAGE;
  const tags = parseTags(draft.tags);
  if (tags.length > MAX_TAGS) errors.tags = TOO_MANY_TAGS_MESSAGE;

  // Every check above has run, so one submit shows every client error.
  if (Object.keys(errors).length > 0) return { errors };
  return {
    input: {
      name: draft.name,
      gift_type: draft.giftType === '' ? null : draft.giftType,
      price_min_vnd: priceMin.ok ? priceMin.value : null,
      price_max_vnd: priceMax.ok ? priceMax.value : null,
      tags,
      occasions: GIFT_OCCASIONS.filter((o) => draft.occasions.includes(o)),
    },
  };
}

/**
 * Vietnamese text for a 422 field code of `POST`/`PATCH /admin/gift-ideas`
 * (`create_gift_idea/command.rs`, `gift_idea_fields.rs`).
 */
function fieldMessage(field: GiftIdeaField, code: string): string {
  switch (field) {
    case 'name':
      if (code === 'required') return 'Bạn nhập tên nhé.';
      if (code === 'too_long') return 'Tên dài tối đa 60 ký tự.';
      if (code === 'invalid') return 'Tên có ký tự không hợp lệ.';
      break;
    case 'gift_type':
      if (code === 'too_long') return 'Loại quà dài tối đa 60 ký tự.';
      if (code === 'invalid') return 'Loại quà có ký tự không hợp lệ.';
      break;
    case 'price_min_vnd':
      if (code === 'required') return 'Bạn nhập giá thấp nhất nhé.';
      if (code === 'out_of_range') return PRICE_RANGE_MESSAGE;
      break;
    case 'price_max_vnd':
      if (code === 'required') return 'Bạn nhập giá cao nhất nhé.';
      if (code === 'out_of_range') return PRICE_RANGE_MESSAGE;
      // Unlike places, reported on the highest price.
      if (code === 'min_above_max') {
        return 'Giá cao nhất không được nhỏ hơn giá thấp nhất.';
      }
      break;
    case 'tags':
      if (code === 'too_many_tags') return TOO_MANY_TAGS_MESSAGE;
      if (code === 'invalid_tag') {
        return 'Mỗi thẻ tối đa 4 từ và 60 ký tự, không có chữ số.';
      }
      break;
    case 'occasions':
      if (code === 'invalid_occasion') return 'Có dịp không hợp lệ.';
      break;
  }
  return 'Giá trị chưa hợp lệ.';
}

/** A 422 `fields` map → one message per form field; unknown fields dropped. */
export function giftIdeaFieldErrors(fields: FieldErrors): GiftIdeaFieldErrors {
  const out: GiftIdeaFieldErrors = {};
  for (const field of FIELDS) {
    const code = fields[field]?.[0];
    if (code !== undefined) out[field] = fieldMessage(field, code);
  }
  return out;
}

/** What the backend compares gift types on (`GiftKey`, `gift_key.rs`). */
const foldGiftType = (name: string) =>
  name.trim().toLowerCase().normalize('NFC');

/**
 * No gift name of the dictionary matches this type any more. "son" still
 * matches "Son". No type (`''`) is never stale.
 */
export function isStaleGiftType(
  giftType: string,
  dictionaryTypes: readonly string[],
): boolean {
  const folded = foldGiftType(giftType);
  return (
    folded !== '' && !dictionaryTypes.some((t) => foldGiftType(t) === folded)
  );
}
