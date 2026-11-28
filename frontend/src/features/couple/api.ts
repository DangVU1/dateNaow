import { apiFetch } from '../../shared/api/client';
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

/** `DELETE /couple`. */
export function unlink(): Promise<void> {
  return apiFetch<void>('/couple', { method: 'DELETE' });
}
