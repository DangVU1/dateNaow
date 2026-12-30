import { apiFetch } from '../../shared/api/client';
import type {
  CatNextDto,
  CatNextInput,
  GiftAnswer,
  GiftBudgetDto,
  GiftOccasionsDto,
  GiftSuggestionResponseDto,
  NotePromptKind,
  NotePromptsDto,
} from '../../shared/api/types';

export const notePromptsQueryKey = ['note-prompts'] as const;

/** Mutation key of an answer being sent, so the page can tell. */
export const NOTE_ANSWER_KEY = ['note-prompt-answer'] as const;

/** `GET /note-prompts`: the signed-in user's pending questions. */
export function getNotePrompts(): Promise<NotePromptsDto> {
  return apiFetch<NotePromptsDto>('/note-prompts');
}

/**
 * `POST /note-prompts/{kind}/answer`. `accept: true` to `refresh`
 * permanently deletes the user's partner notes, partner birthday and
 * wishes, so the UI asks for a second confirmation first (P25).
 */
export function answerNotePrompt(
  kind: NotePromptKind,
  accept: boolean,
): Promise<void> {
  return apiFetch<void>(`/note-prompts/${kind}/answer`, {
    method: 'POST',
    json: { accept },
  });
}

export const giftOccasionsQueryKey = ['gift-occasions'] as const;

/**
 * `POST /cat/next`: what the cat says now on this page. The server stores
 * the bubble as shown, so asking again gives the next one or `null`. 404
 * for a plan the user may not see; 429 above 60 calls in 10 minutes.
 */
export function getNextCatBubble(body: CatNextInput): Promise<CatNextDto> {
  return apiFetch<CatNextDto>('/cat/next', { method: 'POST', json: body });
}

/** `GET /gifts/occasions`: the user's calendar occasions of the next year. */
export function getGiftOccasions(): Promise<GiftOccasionsDto> {
  return apiFetch<GiftOccasionsDto>('/gifts/occasions');
}

// `occasion` below is an occasion key: from `GET /gifts/occasions` or a
// bubble, `plan-{id}`, or `casual-{today}`. It may hold the partner's
// birthday, so it is sent in the body and never in a URL (P59). Each call
// answers 404 for a key that is not one of the user's occasions and 409
// `plan_closed` once its plan has started or was cancelled.

/**
 * `PUT /gifts/budget`: the user's own gift budget, `null` to delete it.
 * 422 `out_of_range` on `amount_vnd` outside 0 - 100 000 000.
 */
export function setOccasionBudget(
  occasion: string,
  amountVnd: number | null,
): Promise<GiftBudgetDto> {
  return apiFetch<GiftBudgetDto>('/gifts/budget', {
    method: 'PUT',
    json: { occasion, amount_vnd: amountVnd },
  });
}

/**
 * `POST /gifts/suggestion`: with `restart` the best gift ("Gợi ý quà"),
 * else the next one not shown yet ("Gợi ý khác"). 409 `budget_required`
 * until a budget is set; 429 above 30 calls in 10 minutes.
 */
export function suggestGift(
  occasion: string,
  restart: boolean,
): Promise<GiftSuggestionResponseDto> {
  return apiFetch<GiftSuggestionResponseDto>('/gifts/suggestion', {
    method: 'POST',
    json: { occasion, restart },
  });
}

/**
 * `POST /gifts/answer` (204). `chosen` is about the gift being shown, which
 * the server knows: 409 `no_suggestion` when there is none.
 */
export function answerGift(
  occasion: string,
  answer: GiftAnswer,
): Promise<void> {
  return apiFetch<void>('/gifts/answer', {
    method: 'POST',
    json: { occasion, answer },
  });
}
