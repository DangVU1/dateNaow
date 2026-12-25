import type { QueryClient, QueryKey } from '@tanstack/react-query';
import type {
  AdminGiftIdeaDto,
  AdminPlaceDto,
  Paged,
} from '../../shared/api/types';
import { adminGiftIdeaQueryKey, adminGiftIdeasRootKey } from './giftIdeasApi';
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
 * After the server returned a changed place: stops running fetches of the
 * lists and of this place, writes it into its detail entry and every list page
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
  const detailKey = adminPlaceQueryKey(saved.id);
  // Only what is written and refetched below: the fetch of another place,
  // whose page may be open by now, must not be stopped for good.
  await Promise.all([
    queryClient.cancelQueries({ queryKey: ADMIN_PLACE_LISTS_KEY }),
    queryClient.cancelQueries({ queryKey: detailKey, exact: true }),
  ]);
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

/** Prefix of every admin gift idea list page (any filter, search or page). */
export const ADMIN_GIFT_IDEA_LISTS_KEY = [
  ...adminGiftIdeasRootKey,
  'list',
] as const;

/**
 * `storeSavedPlace` for a gift idea: stops running fetches of the lists and
 * of this idea, writes it into its detail entry and every list page showing it
 * (or drops it from `dropFrom`), then refetches the lists and the detail.
 */
export async function storeSavedGiftIdea(
  queryClient: QueryClient,
  saved: AdminGiftIdeaDto,
  dropFrom?: QueryKey,
) {
  const detailKey = adminGiftIdeaQueryKey(saved.id);
  // Only what is written and refetched below: the fetch of another idea,
  // whose page may be open by now, must not be stopped for good.
  await Promise.all([
    queryClient.cancelQueries({ queryKey: ADMIN_GIFT_IDEA_LISTS_KEY }),
    queryClient.cancelQueries({ queryKey: detailKey, exact: true }),
  ]);
  queryClient.setQueryData(detailKey, saved);
  queryClient.setQueriesData<Paged<AdminGiftIdeaDto>>(
    { queryKey: ADMIN_GIFT_IDEA_LISTS_KEY },
    (current) =>
      current === undefined
        ? current
        : {
            ...current,
            items: current.items.map((i) => (i.id === saved.id ? saved : i)),
          },
  );
  if (dropFrom !== undefined) dropFromPage(queryClient, dropFrom, saved.id);
  void queryClient.invalidateQueries({ queryKey: ADMIN_GIFT_IDEA_LISTS_KEY });
  void queryClient.invalidateQueries({ queryKey: detailKey, exact: true });
}
