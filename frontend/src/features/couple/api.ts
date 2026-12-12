import type { QueryClient } from '@tanstack/react-query';
import { apiFetch } from '../../shared/api/client';
import { notePromptsQueryKey } from '../cat/api';
import type {
  CoupleStatus,
  InviteDto,
  LinkedCoupleDto,
} from '../../shared/api/types';

export const coupleQueryKey = ['couple'] as const;

/** `GET /couple`: single (with the open invite, if any) or linked. */
export function getCouple(): Promise<CoupleStatus> {
  return apiFetch<CoupleStatus>('/couple');
}

/** `POST /couple/invites`. A new code replaces the previous open one. */
export function createInvite(): Promise<InviteDto> {
  return apiFetch<InviteDto>('/couple/invites', { method: 'POST' });
}

/** `POST /couple/redeem`. Sent as typed; the server normalises the code. */
export function redeemInvite(code: string): Promise<LinkedCoupleDto> {
  return apiFetch<LinkedCoupleDto>('/couple/redeem', {
    method: 'POST',
    json: { code },
  });
}

/** `PATCH /couple`. `date` is `YYYY-MM-DD`; `null` clears it. */
export function updateAnniversary(
  date: string | null,
): Promise<LinkedCoupleDto> {
  return apiFetch<LinkedCoupleDto>('/couple', {
    method: 'PATCH',
    json: { anniversary_on: date },
  });
}

/**
 * `PUT /couple/partner-nickname`: the caller's own private name for the
 * partner (DECISIONS #34), never shown to the partner. The server trims and
 * collapses spaces; `null` (or a blank) clears it. 404 when not in a couple.
 */
export function setPartnerNickname(
  nickname: string | null,
): Promise<LinkedCoupleDto> {
  return apiFetch<LinkedCoupleDto>('/couple/partner-nickname', {
    method: 'PUT',
    json: { nickname },
  });
}

/** `DELETE /couple`. */
export function unlink(): Promise<void> {
  return apiFetch<void>('/couple', { method: 'DELETE' });
}

/**
 * Cancels running queries on `coupleQueryKey`, then stores `next`, so an
 * older refetch cannot overwrite it.
 */
export async function storeCouple(
  queryClient: QueryClient,
  next: CoupleStatus,
): Promise<void> {
  await queryClient.cancelQueries({ queryKey: coupleQueryKey });
  queryClient.setQueryData<CoupleStatus>(coupleQueryKey, next);
}

/**
 * Linking or unlinking changes the couple and may queue a cat question
 * (P25), so both are fetched again.
 */
export function refreshAfterLinkChange(queryClient: QueryClient): void {
  void queryClient.invalidateQueries({ queryKey: coupleQueryKey });
  void queryClient.invalidateQueries({ queryKey: notePromptsQueryKey });
}
