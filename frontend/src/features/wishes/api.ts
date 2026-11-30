import { apiFetch } from '../../shared/api/client';
import type { WishDto, WishesDto } from '../../shared/api/types';

export const wishesQueryKey = ['wishes'] as const;

/** `GET /wishes`: the owner's own wishes. */
export function getWishes(): Promise<WishesDto> {
  return apiFetch<WishesDto>('/wishes');
}

/** `POST /wishes`. */
export function createWish(body: string): Promise<WishDto> {
  return apiFetch<WishDto>('/wishes', { method: 'POST', json: { body } });
}

/** `PATCH /wishes/{id}`. */
export function updateWish(id: string, body: string): Promise<WishDto> {
  return apiFetch<WishDto>(`/wishes/${encodeURIComponent(id)}`, {
    method: 'PATCH',
    json: { body },
  });
}

/** `DELETE /wishes/{id}`. */
export function deleteWish(id: string): Promise<void> {
  return apiFetch<void>(`/wishes/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
}
