import type { UseQueryResult } from '@tanstack/react-query';
import { useState } from 'react';

/**
 * `true` once this visit has loaded the query successfully, and from then on
 * whatever later fetches do. An edit form copies its item once and a save
 * replaces every field: filled from a copy cached earlier, it could write
 * back values somebody has changed since; closed by a failed background
 * fetch, it would lose what was typed. `isFetchedAfterMount` alone is also
 * true after a failed fetch.
 */
export function useOpenedFresh(
  query: Pick<UseQueryResult, 'isFetchedAfterMount' | 'isSuccess'>,
): boolean {
  const [opened, setOpened] = useState(false);
  if (!opened && query.isFetchedAfterMount && query.isSuccess) setOpened(true);
  return opened;
}
