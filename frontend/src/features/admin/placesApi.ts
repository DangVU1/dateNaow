import { apiFetch } from '../../shared/api/client';
import type { AdminPlaceDto, Paged, PlaceInput } from '../../shared/api/types';

export interface ListAdminPlacesParams {
  /** Starts at 1; the server defaults to 1. */
  page?: number;
  /** 1-100; the server defaults to 50. */
  per_page?: number;
  /** Name, address or district contains this text (at most 60 characters). */
  q?: string;
  /** `true`: hidden only; `false`: visible only; missing: both. */
  hidden?: boolean;
}

/**
 * Trims `q` and drops a blank one; keeps `page` / `per_page` only when they
 * are integers. Used for both the query key and the URL, so `{ q: '' }` and
 * `{}` share one cache entry (like `normalizeKeywordParams`).
 */
function normalizeAdminPlacesParams(
  params: ListAdminPlacesParams,
): ListAdminPlacesParams {
  const out: ListAdminPlacesParams = {};
  const q = params.q?.trim();
  if (q !== undefined && q !== '') out.q = q;
  if (params.hidden !== undefined) out.hidden = params.hidden;
  if (Number.isInteger(params.page)) out.page = params.page;
  if (Number.isInteger(params.per_page)) out.per_page = params.per_page;
  return out;
}

/** Every admin place query starts with this: invalidate it after a change. */
export const adminPlacesRootKey = ['admin-places'] as const;

export const adminPlacesQueryKey = (params: ListAdminPlacesParams) =>
  [...adminPlacesRootKey, 'list', normalizeAdminPlacesParams(params)] as const;

export const adminPlaceQueryKey = (id: string) =>
  [...adminPlacesRootKey, 'detail', id] as const;

const placePath = (id: string) => `/admin/places/${encodeURIComponent(id)}`;

/** `GET /admin/places`, hidden places included, ordered by name. */
export function listAdminPlaces(
  params: ListAdminPlacesParams = {},
): Promise<Paged<AdminPlaceDto>> {
  const { q, hidden, page, per_page } = normalizeAdminPlacesParams(params);
  const search = new URLSearchParams();
  if (q !== undefined) search.set('q', q);
  if (hidden !== undefined) search.set('hidden', String(hidden));
  if (page !== undefined) search.set('page', String(page));
  if (per_page !== undefined) search.set('per_page', String(per_page));
  const query = search.toString();
  return apiFetch<Paged<AdminPlaceDto>>(
    query === '' ? '/admin/places' : `/admin/places?${query}`,
  );
}

/** `GET /admin/places/{id}`, hidden or not. */
export function getAdminPlace(id: string): Promise<AdminPlaceDto> {
  return apiFetch<AdminPlaceDto>(placePath(id));
}

/** `POST /admin/places`: visible and without a photo. */
export function createPlace(input: PlaceInput): Promise<AdminPlaceDto> {
  return apiFetch<AdminPlaceDto>('/admin/places', {
    method: 'POST',
    json: input,
  });
}

/** `PATCH /admin/places/{id}`: replaces every field and the opening hours. */
export function updatePlace(
  id: string,
  input: PlaceInput,
): Promise<AdminPlaceDto> {
  return apiFetch<AdminPlaceDto>(placePath(id), {
    method: 'PATCH',
    json: input,
  });
}

/** `POST /admin/places/{id}/hide`. Hiding a hidden place changes nothing. */
export function hidePlace(id: string): Promise<AdminPlaceDto> {
  return apiFetch<AdminPlaceDto>(`${placePath(id)}/hide`, { method: 'POST' });
}

/** `POST /admin/places/{id}/unhide`. */
export function unhidePlace(id: string): Promise<AdminPlaceDto> {
  return apiFetch<AdminPlaceDto>(`${placePath(id)}/unhide`, {
    method: 'POST',
  });
}

/**
 * `PUT /admin/places/{id}/photo` as `multipart/form-data` with one `photo`
 * part (JPEG, PNG or WebP, at most 2 MiB; 413 above, 422 `unsupported_type`
 * when the first bytes are not an image).
 */
export function uploadPlacePhoto(
  id: string,
  photo: File,
): Promise<AdminPlaceDto> {
  const formData = new FormData();
  formData.append('photo', photo);
  return apiFetch<AdminPlaceDto>(`${placePath(id)}/photo`, {
    method: 'PUT',
    formData,
  });
}

/** `DELETE /admin/places/{id}/photo`: `photo_url` becomes `null`. */
export function removePlacePhoto(id: string): Promise<AdminPlaceDto> {
  return apiFetch<AdminPlaceDto>(`${placePath(id)}/photo`, {
    method: 'DELETE',
  });
}
