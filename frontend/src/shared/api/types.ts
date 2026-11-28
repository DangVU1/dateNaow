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
