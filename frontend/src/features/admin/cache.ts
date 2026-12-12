import type { QueryClient, QueryKey } from '@tanstack/react-query';
import type { AdminPlaceDto, Paged } from '../../shared/api/types';
import { adminPlaceQueryKey, adminPlacesRootKey } from './placesApi';

/** Prefix of every keyword list page (any kind, search or page). */
export const KEYWORD_LISTS_KEY = ['admin', 'keywords'] as const;
/** Prefix of every unrecognised-phrase page. */
export const UNRECOGNIZED_LISTS_KEY = ['admin', 'unrecognized'] as const;

/**
 * Cancels list fetches already running, so their older answers cannot
 * overwrite a change written to the cache next.
 */
export async function stopAdminListFetches(queryClient: QueryClient) {
  await Promise.all([
    queryClient.cancelQueries({ queryKey: KEYWORD_LISTS_KEY }),
    queryClient.cancelQueries({ queryKey: UNRECOGNIZED_LISTS_KEY }),
  ]);
}

/**
 * Marks every keyword and unrecognised page stale and refetches the ones on
 * screen. Both, because creating a keyword also removes that phrase from the
 * unrecognised list on the server.
 */
export function refreshAdminLists(queryClient: QueryClient) {
  void queryClient.invalidateQueries({ queryKey: KEYWORD_LISTS_KEY });
  void queryClient.invalidateQueries({ queryKey: UNRECOGNIZED_LISTS_KEY });
}

/** Drops row `id` from one cached page and lowers its total. */
export function dropFromPage(
  queryClient: QueryClient,
  queryKey: QueryKey,
  id: string,
) {
  queryClient.setQueryData<Paged<{ id: string }>>(queryKey, (current) => {
    if (current === undefined) return current;
    const items = current.items.filter((item) => item.id !== id);
    if (items.length === current.items.length) return current;
    return { ...current, items, total: Math.max(0, current.total - 1) };
  });
}

/** Stops running fetches, drops the row, then refetches both lists. */
export async function removeFromPage(
  queryClient: QueryClient,
  queryKey: QueryKey,
  id: string,
) {
  await stopAdminListFetches(queryClient);
  dropFromPage(queryClient, queryKey, id);
  refreshAdminLists(queryClient);
}

/** Prefix of every admin place list page (any filter, search or page). */
export const ADMIN_PLACE_LISTS_KEY = [...adminPlacesRootKey, 'list'] as const;

/**
 * After the server returned a changed place: stops running place fetches,
 * writes the place into its detail entry and into every cached list page
 * that shows it (or drops it from `dropFrom`, a filtered page it no longer
 * matches), then refetches the lists and the detail. The detail is
 * refetched too because two answers can cross: a late PATCH answer must
 * not leave an older `photo_url` on screen.
 */
export async function storeSavedPlace(
  queryClient: QueryClient,
  saved: AdminPlaceDto,
  dropFrom?: QueryKey,
) {
  await queryClient.cancelQueries({ queryKey: adminPlacesRootKey });
  const detailKey = adminPlaceQueryKey(saved.id);
  queryClient.setQueryData(detailKey, saved);
  queryClient.setQueriesData<Paged<AdminPlaceDto>>(
    { queryKey: ADMIN_PLACE_LISTS_KEY },
    (current) =>
      current === undefined
        ? current
        : {
            ...current,
            items: current.items.map((p) => (p.id === saved.id ? saved : p)),
          },
  );
  if (dropFrom !== undefined) dropFromPage(queryClient, dropFrom, saved.id);
  void queryClient.invalidateQueries({ queryKey: ADMIN_PLACE_LISTS_KEY });
  void queryClient.invalidateQueries({ queryKey: detailKey, exact: true });
}
