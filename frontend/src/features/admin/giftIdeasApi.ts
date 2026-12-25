import { apiFetch } from '../../shared/api/client';
import type {
  AdminGiftIdeaDto,
  GiftIdeaInput,
  GiftTypesDto,
  Paged,
} from '../../shared/api/types';

export interface ListAdminGiftIdeasParams {
  /** Starts at 1; the server defaults to 1. */
  page?: number;
  /** 1-100; the server defaults to 50. */
  per_page?: number;
  /** The name contains this text (at most 60 characters). */
  q?: string;
  /** `true`: hidden only; `false`: visible only; missing: both. */
  hidden?: boolean;
}

/**
 * Trims `q` and drops a blank one; keeps `page` / `per_page` only when they
 * are integers (like `normalizeAdminPlacesParams`).
 */
function normalizeAdminGiftIdeasParams(
  params: ListAdminGiftIdeasParams,
): ListAdminGiftIdeasParams {
  const out: ListAdminGiftIdeasParams = {};
  const q = params.q?.trim();
  if (q !== undefined && q !== '') out.q = q;
  if (params.hidden !== undefined) out.hidden = params.hidden;
  if (Number.isInteger(params.page)) out.page = params.page;
  if (Number.isInteger(params.per_page)) out.per_page = params.per_page;
  return out;
}

/** Every admin gift idea query starts with this. */
export const adminGiftIdeasRootKey = ['admin-gift-ideas'] as const;

export const adminGiftIdeasQueryKey = (params: ListAdminGiftIdeasParams) =>
  [
    ...adminGiftIdeasRootKey,
    'list',
    normalizeAdminGiftIdeasParams(params),
  ] as const;

export const adminGiftIdeaQueryKey = (id: string) =>
  [...adminGiftIdeasRootKey, 'detail', id] as const;

/**
 * Not under the root above: a saved idea does not change the types. Keyword
 * edits do; the default `staleTime` of 0 refetches them on every page visit.
 */
export const giftTypesQueryKey = ['admin-gift-types'] as const;

const giftIdeaPath = (id: string) =>
  `/admin/gift-ideas/${encodeURIComponent(id)}`;

/** `GET /admin/gift-ideas`, hidden ideas included, ordered by name. */
export function listAdminGiftIdeas(
  params: ListAdminGiftIdeasParams = {},
): Promise<Paged<AdminGiftIdeaDto>> {
  const { q, hidden, page, per_page } = normalizeAdminGiftIdeasParams(params);
  const search = new URLSearchParams();
  if (q !== undefined) search.set('q', q);
  if (hidden !== undefined) search.set('hidden', String(hidden));
  if (page !== undefined) search.set('page', String(page));
  if (per_page !== undefined) search.set('per_page', String(per_page));
  const query = search.toString();
  return apiFetch<Paged<AdminGiftIdeaDto>>(
    query === '' ? '/admin/gift-ideas' : `/admin/gift-ideas?${query}`,
  );
}

/** `GET /admin/gift-ideas/{id}`, hidden or not. */
export function getAdminGiftIdea(id: string): Promise<AdminGiftIdeaDto> {
  return apiFetch<AdminGiftIdeaDto>(giftIdeaPath(id));
}

/** `POST /admin/gift-ideas`: visible. */
export function createGiftIdea(
  input: GiftIdeaInput,
): Promise<AdminGiftIdeaDto> {
  return apiFetch<AdminGiftIdeaDto>('/admin/gift-ideas', {
    method: 'POST',
    json: input,
  });
}

/** `PATCH /admin/gift-ideas/{id}`: replaces every field. */
export function updateGiftIdea(
  id: string,
  input: GiftIdeaInput,
): Promise<AdminGiftIdeaDto> {
  return apiFetch<AdminGiftIdeaDto>(giftIdeaPath(id), {
    method: 'PATCH',
    json: input,
  });
}

/** `POST /admin/gift-ideas/{id}/hide`. Hiding a hidden idea changes nothing. */
export function hideGiftIdea(id: string): Promise<AdminGiftIdeaDto> {
  return apiFetch<AdminGiftIdeaDto>(`${giftIdeaPath(id)}/hide`, {
    method: 'POST',
  });
}

/** `POST /admin/gift-ideas/{id}/unhide`. */
export function unhideGiftIdea(id: string): Promise<AdminGiftIdeaDto> {
  return apiFetch<AdminGiftIdeaDto>(`${giftIdeaPath(id)}/unhide`, {
    method: 'POST',
  });
}

/** `GET /admin/gift-types`: the gift names of the keyword dictionary. */
export function listGiftTypes(): Promise<GiftTypesDto> {
  return apiFetch<GiftTypesDto>('/admin/gift-types');
}
