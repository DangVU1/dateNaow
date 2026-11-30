import { apiFetch } from '../../shared/api/client';
import type {
  KeywordDto,
  KeywordInput,
  KeywordKind,
  Paged,
  UnrecognizedKeywordDto,
} from '../../shared/api/types';

export interface ListKeywordsParams {
  /** Starts at 1; the server defaults to 1. */
  page?: number;
  /** 1-100; the server defaults to 50. */
  per_page?: number;
  /** Missing: every kind. */
  kind?: KeywordKind;
  /** Keeps phrases that start with this text (at most 60 characters). */
  q?: string;
}

/**
 * Trims `q` and drops a blank one; keeps `page` / `per_page` only when they
 * are integers. Used for both the query key and the URL, so `{ q: '' }` and
 * `{}` share one cache entry.
 */
function normalizeKeywordParams(
  params: ListKeywordsParams,
): ListKeywordsParams {
  const out: ListKeywordsParams = {};
  if (params.kind !== undefined) out.kind = params.kind;
  const q = params.q?.trim();
  if (q !== undefined && q !== '') out.q = q;
  if (Number.isInteger(params.page)) out.page = params.page;
  if (Number.isInteger(params.per_page)) out.per_page = params.per_page;
  return out;
}

export const keywordsQueryKey = (params: ListKeywordsParams) =>
  ['admin', 'keywords', normalizeKeywordParams(params)] as const;

export const unrecognizedQueryKey = (page: number) =>
  ['admin', 'unrecognized', page] as const;

/** `GET /admin/keywords`, ordered by phrase. Empty values are left out. */
export function listKeywords(
  params: ListKeywordsParams = {},
): Promise<Paged<KeywordDto>> {
  const { kind, q, page, per_page } = normalizeKeywordParams(params);
  const search = new URLSearchParams();
  if (kind !== undefined) search.set('kind', kind);
  if (q !== undefined) search.set('q', q);
  if (page !== undefined) search.set('page', String(page));
  if (per_page !== undefined) search.set('per_page', String(per_page));
  const query = search.toString();
  return apiFetch<Paged<KeywordDto>>(
    query === '' ? '/admin/keywords' : `/admin/keywords?${query}`,
  );
}

/** `POST /admin/keywords`. */
export function createKeyword(input: KeywordInput): Promise<KeywordDto> {
  return apiFetch<KeywordDto>('/admin/keywords', {
    method: 'POST',
    json: input,
  });
}

/** `PATCH /admin/keywords/{id}`: replaces every field. */
export function updateKeyword(
  id: string,
  input: KeywordInput,
): Promise<KeywordDto> {
  return apiFetch<KeywordDto>(`/admin/keywords/${encodeURIComponent(id)}`, {
    method: 'PATCH',
    json: input,
  });
}

/** `DELETE /admin/keywords/{id}`. */
export function deleteKeyword(id: string): Promise<void> {
  return apiFetch<void>(`/admin/keywords/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
}

/** `GET /admin/unrecognized-keywords?page=`, most users first. */
export function listUnrecognized(
  page: number,
): Promise<Paged<UnrecognizedKeywordDto>> {
  return apiFetch<Paged<UnrecognizedKeywordDto>>(
    `/admin/unrecognized-keywords?page=${String(page)}`,
  );
}

/** `DELETE /admin/unrecognized-keywords/{id}`. */
export function dismissUnrecognized(id: string): Promise<void> {
  return apiFetch<void>(
    `/admin/unrecognized-keywords/${encodeURIComponent(id)}`,
    { method: 'DELETE' },
  );
}
