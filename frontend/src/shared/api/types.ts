// Mirrors the backend response DTOs (`UserResponse`, auth `AuthResponse`, and
// the plan 2 modules below).

export type Gender = 'male' | 'female' | 'other' | 'prefer_not_to_say';

export interface UserDto {
  id: string;
  email: string;
  role: 'user' | 'admin';
  gender: Gender | null;
}

export interface AuthResponse {
  access_token: string;
  token_type: 'Bearer';
  /** Access-token lifetime in seconds. */
  expires_in: number;
  user: UserDto;
}

// Plan 2: couples, partner notes, wishes, note prompts and the admin
// dictionary. Dates are ISO strings: `…_at` fields are RFC 3339 date-times,
// `…_on` fields are `YYYY-MM-DD`.

/** The signed-in user's open invite code (`InviteResponse`). */
export interface InviteDto {
  /** Canonical form, `MEO-` plus 6 characters. */
  code: string;
  /** `{APP_BASE_URL}/link?code=MEO-XXXXXX`. */
  link: string;
  expires_at: string;
}

export interface SingleCoupleDto {
  status: 'single';
  invite: InviteDto | null;
}

/** Only these three facts about the partner are ever sent (P24). */
export interface LinkedCoupleDto {
  status: 'linked';
  partner_email: string;
  linked_at: string;
  anniversary_on: string | null;
  /**
   * The signed-in user's own private nickname for the partner (plan 3,
   * DECISIONS #34), or `null` (the app shows "Người ấy"). Never the one the
   * partner chose.
   */
  partner_nickname: string | null;
}

/** `GET /couple` (`CoupleResponse`, tagged by `status`). */
export type CoupleStatus = SingleCoupleDto | LinkedCoupleDto;

export interface PartnerNoteDto {
  id: string;
  body: string;
  created_at: string;
  updated_at: string;
}

export interface PartnerBirthdayDto {
  day: number;
  month: number;
  /** `null` when the author does not know the year. */
  year: number | null;
}

/** `GET /partner-notes`. */
export interface PartnerNotesDto {
  birthday: PartnerBirthdayDto | null;
  /** Oldest first, at most 100. */
  notes: PartnerNoteDto[];
}

export interface WishDto {
  id: string;
  body: string;
  created_at: string;
  updated_at: string;
}

/** `GET /wishes`. */
export interface WishesDto {
  wishes: WishDto[];
}

export type NotePromptKind = 'refresh' | 'update';

/** `GET /note-prompts`: pending questions, `refresh` first. */
export interface NotePromptsDto {
  prompts: NotePromptKind[];
}

export type KeywordKind =
  'gift' | 'context' | 'intensity' | 'negation' | 'stopword' | 'alias';

export interface KeywordDto {
  id: string;
  kind: KeywordKind;
  /** Normalised: lower case, NFC, single spaces. */
  phrase: string;
  /** Only for `gift`. */
  gift_name: string | null;
  tags: string[];
  /** Only for `alias`. */
  replacement: string | null;
}

/**
 * Body of `POST /admin/keywords` and `PATCH /admin/keywords/{id}` (PATCH
 * replaces every field). `gift_name` only for `gift`, `tags` only for
 * `gift` and `context`, `replacement` only for `alias`.
 */
export interface KeywordInput {
  kind: KeywordKind;
  phrase: string;
  gift_name?: string | null;
  tags?: string[] | null;
  replacement?: string | null;
}

/** A phrase written by at least 3 users; never a sentence or a user (P15). */
export interface UnrecognizedKeywordDto {
  id: string;
  phrase: string;
  user_count: number;
}

/** One page of an admin list. */
export interface Paged<T> {
  items: T[];
  page: number;
  per_page: number;
  /** Matching rows over all pages. */
  total: number;
}

// Plan 3: places and date plans. Money is whole VND. No response holds a
// user id, coordinates the partner sent, or the partner's gift budget:
// people are `me` / `partner`, locations are flags (P33, P43).

export type PlaceCategory = 'food' | 'cafe' | 'bar' | 'activity' | 'other';

/**
 * A visible place as any signed-in user sees it (`PlaceCardResponse`): no
 * coordinates and no opening hours.
 */
export interface PlaceCardDto {
  id: string;
  name: string;
  address: string;
  district: string;
  /** Per person. */
  price_min_vnd: number;
  /** Per person, at least `price_min_vnd`. */
  price_max_vnd: number;
  /** 1.0-5.0 in steps of 0.1. */
  rating: number;
  category: PlaceCategory;
  tags: string[];
  /** `/media/places/{file}`, or `null` without a photo. */
  photo_url: string | null;
}

/**
 * One opening range (`OpeningHoursEntry`). `closes_at` at or before
 * `opens_at` means it closes after midnight, on the next day.
 */
export interface OpeningHoursEntryDto {
  /** 0 = Monday ... 6 = Sunday. */
  weekday: number;
  /** `HH:MM`. */
  opens_at: string;
  /** `HH:MM`, different from `opens_at`. */
  closes_at: string;
}

/** Every field of a place, for admins (`AdminPlaceResponse`). */
export interface AdminPlaceDto extends PlaceCardDto {
  lat: number;
  lng: number;
  /** Hidden places are never recommended nor found by users. */
  hidden: boolean;
  /** Ordered by weekday, then opening time. Empty: hours unknown. */
  opening_hours: OpeningHoursEntryDto[];
}

/**
 * Body of `POST /admin/places` and `PATCH /admin/places/{id}` (PATCH
 * replaces every field and the opening hours). A `null` number or an empty
 * text answers 422 `required` for that field.
 */
export interface PlaceInput {
  /** 1-100 characters. */
  name: string;
  /** 1-200 characters. */
  address: string;
  /** A usual district name or any other 1-50 characters. */
  district: string;
  /** 10.3-11.2. */
  lat: number | null;
  /** 106.3-107.1. */
  lng: number | null;
  /** 0 - 100 000 000. */
  price_min_vnd: number | null;
  /** At least `price_min_vnd`. */
  price_max_vnd: number | null;
  /** 1.0-5.0 in steps of 0.1. */
  rating: number | null;
  category: PlaceCategory;
  /** At most 10. Missing or `null`: no tags. */
  tags?: string[] | null;
  /** At most two ranges a day. Missing, `null` or empty: hours unknown. */
  opening_hours?: OpeningHoursEntryDto[] | null;
}

export type DatePlanMode = 'together' | 'surprise';

/** `upcoming`: active, not started yet. `past`: started or cancelled. */
export type DatePlanScope = 'upcoming' | 'past';

/** An `active` plan whose start time has passed is history (read only). */
export type DatePlanStatus = 'active' | 'cancelled';

export type CancelReason = 'by_user' | 'unlinked';

/** Who wrote a chat line, or who acted for a system line. */
export type ChatAuthor = 'me' | 'partner';

export type ChatItemKind = 'place' | 'quick_reply' | 'system';

/** The quick reply codes the server accepts (P35), in display order. */
export type QuickReplyCode =
  | 'too_far'
  | 'too_pricey'
  | 'somewhere_else'
  | 'looks_good'
  | 'let_me_look'
  | 'next_time';

/** A catalogue place card in the chat. */
export interface ChatPlaceDto extends PlaceCardDto {
  /**
   * `false` once an admin has hidden the place: shown dimmed with "Chỗ này
   * tạm ngưng" and cannot be picked (P35).
   */
  available: boolean;
}

/** A place typed in by hand. */
export interface CustomPlaceDto {
  name: string;
  address: string;
}

/**
 * One chat line (`ChatItemResponse`). A `place` line has `place` or
 * `custom`; in theory both may be `null` if its catalogue place cannot be
 * read (the server's foreign key rules this out).
 */
export interface ChatItemDto {
  id: string;
  /** 1, 2, 3... within the plan; lines are ordered by `seq`, not by time. */
  seq: number;
  kind: ChatItemKind;
  /** `null` once that account is gone. */
  author: ChatAuthor | null;
  place: ChatPlaceDto | null;
  custom: CustomPlaceDto | null;
  /**
   * A `QuickReplyCode` today. Typed as text because a newer server may send
   * a code this app does not know; such a line is not shown.
   */
  quick_code: string | null;
  /**
   * `time_changed`, `budget_changed`, `pick_declined`, `pick_withdrawn` or
   * `confirmed` today; text for the same reason as `quick_code`.
   */
  system_code: string | null;
  created_at: string;
}

/** The plan's one pending pick (P36). */
export interface PendingPickDto {
  id: string;
  /** The proposed place card. */
  item_id: string;
  proposed_by: ChatAuthor;
}

/** `GET /date-plans/{id}`: a plan as the signed-in user may see it. */
export interface DatePlanDto {
  id: string;
  mode: DatePlanMode;
  starts_at: string;
  /** Shared by the plan. */
  outing_budget_vnd: number;
  status: DatePlanStatus;
  /** Set when `status` is `cancelled`. */
  cancel_reason: CancelReason | null;
  /** The signed-in user's own gift budget, never the partner's. */
  my_gift_budget_vnd: number | null;
  /**
   * The signed-in user's own nickname for the partner on a together plan,
   * else `null` (the app shows "Người ấy"). Always `null` on a surprise plan.
   */
  partner_label: string | null;
  /** Surprise plans only (seen by their creator only), else `null`. */
  partner_area: string | null;
  my_location_set: boolean;
  /**
   * Together plans only: whether the partner shared a location for this plan
   * (never where). `null` on a surprise plan.
   */
  partner_location_set: boolean | null;
  /** Every chat line in `seq` order. */
  items: ChatItemDto[];
  pending_pick: PendingPickDto | null;
  /** The chat line of the chosen place, or `null`. */
  confirmed_item_id: string | null;
}

/** One row of `GET /date-plans` (`PlanSummaryResponse`). */
export interface DatePlanSummaryDto {
  id: string;
  mode: DatePlanMode;
  starts_at: string;
  outing_budget_vnd: number;
  status: DatePlanStatus;
  /** Same as the detail's: set when `status` is `cancelled` (#47). */
  cancel_reason: CancelReason | null;
  /** The confirmed place, or `null` before one is chosen. */
  confirmed_place_name: string | null;
}

/** Body of `POST /date-plans`. */
export interface CreateDatePlanInput {
  /** `together` needs a couple (else 409 `not_linked`). */
  mode: DatePlanMode;
  /** RFC 3339, after now and at most one year ahead. */
  starts_at: string;
  /** 50 000 - 100 000 000. */
  outing_budget_vnd: number;
  /** 0 - 100 000 000. Only the creator ever sees it. */
  gift_budget_vnd?: number | null;
  /** Surprise only: one of `GET /areas` exactly. */
  partner_area?: string | null;
}

/** Body of `PATCH /date-plans/{id}`. A missing field keeps its value. */
export interface UpdateDatePlanInput {
  starts_at?: string;
  outing_budget_vnd?: number;
  /** Surprise only (409 `wrong_mode` otherwise). `null` clears it. */
  partner_area?: string | null;
}

/**
 * `PUT /date-plans/{id}/my-gift-budget` and `PUT /gifts/budget`: the
 * caller's own amount as stored.
 */
export interface GiftBudgetDto {
  /** `null` when not set. */
  amount_vnd: number | null;
}

/**
 * Body of `PUT /date-plans/{id}/my-location`: coordinates ("Dùng vị trí
 * hiện tại") or an area of `GET /areas` ("Chọn quận"), never both.
 */
export type LocationInput = { lat: number; lng: number } | { area: string };

/**
 * Body of `POST /date-plans/{id}/items`: a catalogue place, a place typed
 * in, or a quick reply. There is no free-text field (P35).
 */
export type AddChatItemInput =
  | { place_id: string }
  | { custom_name: string; custom_address: string }
  | { quick_code: QuickReplyCode };

/** Body of `POST /date-plans/{id}/confirm` (surprise plans only). */
export type ConfirmPlaceInput =
  { place_id: string } | { custom_name: string; custom_address: string };

/** `GET /date-plans/{id}/suggestions`: at most 10, best first. */
export interface SuggestionsDto {
  items: PlaceCardDto[];
}

// Plan 4: gifts, occasions and the cat. An occasion `key` may hold the
// partner's birthday: it goes in request bodies only, never in a URL (P59).
// No response holds a wish's text or id, an idea's id, or anybody else's
// budget.

export type HolidayCode =
  | 'valentine'
  | 'white_valentine'
  | 'womens_day'
  | 'vn_womens_day'
  | 'mens_day'
  | 'christmas'
  | 'qixi';

/** The occasions a gift idea can fit (P56). */
export type GiftOccasionCode = HolidayCode | 'birthday' | 'anniversary';

/** The occasion of a cat bubble (`CatOccasion`). */
export interface OccasionDto {
  /** Sent back as `occasion` to the gift routes, in the body. */
  key: string;
  kind: 'holiday' | 'birthday' | 'anniversary' | 'date_plan';
  /** Set when `kind` is `holiday`. */
  holiday: HolidayCode | null;
  /** `YYYY-MM-DD`; `null` for a plan. */
  date: string | null;
  /** Set when `kind` is `date_plan`. */
  plan_id: string | null;
}

/** One calendar occasion of the signed-in user (`GiftOccasionItemResponse`). */
export interface GiftOccasionItemDto {
  /** Sent back as `occasion` to the gift routes, in the body. */
  key: string;
  kind: 'holiday' | 'birthday' | 'anniversary';
  /** Set when `kind` is `holiday`. */
  holiday: HolidayCode | null;
  /** `YYYY-MM-DD`. */
  date: string;
  /** Days from today in Vietnam time, 0 on the day. */
  days_left: number;
  /** The signed-in user's own gift budget for it, `null` when not set. */
  my_budget_vnd: number | null;
}

/** `GET /gifts/occasions`: the next 365 days, by date. */
export interface GiftOccasionsDto {
  items: GiftOccasionItemDto[];
}

/** The main reason of a suggestion; the app writes the sentence (P55). */
export type GiftReasonKind =
  'very_wanted' | 'liked_tag' | 'occasion' | 'budget_fit';

/** A suggested gift: never where it comes from (P59). */
export interface GiftSuggestionDto {
  gift_name: string;
  /** Both ends are equal for a single price. */
  price: { min_vnd: number; max_vnd: number };
  reason: {
    kind: GiftReasonKind;
    /** The liked tag for `liked_tag`, else `null`. */
    tag: string | null;
  };
}

/** `POST /gifts/suggestion`. */
export interface GiftSuggestionResponseDto {
  /** `null`: nothing fits, or every gift of this round was shown. */
  suggestion: GiftSuggestionDto | null;
}

/**
 * Body field of `POST /gifts/answer`. `dismiss` and `ready` are only for a
 * holiday, birthday or anniversary.
 */
export type GiftAnswer = 'chosen' | 'self' | 'none' | 'dismiss' | 'ready';

/** A reminder before a holiday, birthday or anniversary. */
export interface CatReminderBubbleDto {
  kind: 'reminder';
  /** `early`: 7 to 4 days before; `late`: 3 to 1. */
  stage: 'early' | 'late';
  /** A plan on that day or a budget for it. Always `false` for `early`. */
  prepared: boolean;
  /**
   * A plan is on that day; `prepared` without it means a budget only.
   * Always `false` for `early`.
   */
  has_plan: boolean;
  /** 1-7. */
  days_left: number;
  occasion: OccasionDto;
}

/** A random gift suggestion for an upcoming plan. */
export interface CatGiftBubbleDto {
  kind: 'gift';
  occasion: OccasionDto;
  /** No gift budget yet: ask for it first; `suggestion` is then `null`. */
  budget_required: boolean;
  /** `null` also when nothing fits the budget. */
  suggestion: GiftSuggestionDto | null;
}

/** One bubble of the cat (`CatBubble`, tagged by `kind`). */
export type CatBubbleDto = CatReminderBubbleDto | CatGiftBubbleDto;

/** `POST /cat/next`. */
export interface CatNextDto {
  /** `null`: the cat has nothing to say now. */
  bubble: CatBubbleDto | null;
}

/** Body of `POST /cat/next`: the page asking. */
export type CatNextInput =
  { context: 'home' } | { context: 'date_plan'; plan_id: string };

/** Every field of a gift idea, for admins (`AdminGiftIdeaResponse`). */
export interface AdminGiftIdeaDto {
  id: string;
  name: string;
  /** A gift name of the dictionary when it was saved, or `null`. */
  gift_type: string | null;
  price_min_vnd: number;
  /** At least `price_min_vnd`. */
  price_max_vnd: number;
  tags: string[];
  occasions: GiftOccasionCode[];
  /** Hidden ideas are never suggested. */
  hidden: boolean;
}

/**
 * Body of `POST /admin/gift-ideas` and `PATCH /admin/gift-ideas/{id}`
 * (PATCH replaces every field). A `null` price or an empty name answers 422
 * `required` for that field.
 */
export interface GiftIdeaInput {
  /** 1-60 characters. */
  name: string;
  /** One of `GET /admin/gift-types`, or `null` for none. */
  gift_type: string | null;
  /** 0 - 100 000 000. */
  price_min_vnd: number | null;
  /** At least `price_min_vnd` (else `min_above_max` on this field). */
  price_max_vnd: number | null;
  /** At most 10. */
  tags: string[];
  occasions: GiftOccasionCode[];
}

/** `GET /admin/gift-types`: the dictionary's gift names, sorted. */
export interface GiftTypesDto {
  items: string[];
}
