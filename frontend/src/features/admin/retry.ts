import { ApiError } from '../../shared/api/errors';

/**
 * `retry` for admin place queries: a 4xx (a 404 for an unknown id, a 422
 * for a too long `q`) will not change on retry; anything else is tried once
 * more.
 */
export function retryUnlessClientError(
  failureCount: number,
  error: unknown,
): boolean {
  if (error instanceof ApiError && error.status >= 400 && error.status < 500) {
    return false;
  }
  return failureCount < 1;
}
