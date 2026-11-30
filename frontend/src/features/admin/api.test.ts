import { apiFetch } from '../../shared/api/client';
import { keywordsQueryKey, listKeywords } from './api';

vi.mock('../../shared/api/client', () => ({
  apiFetch: vi.fn(() =>
    Promise.resolve({ items: [], page: 1, per_page: 50, total: 0 }),
  ),
}));

afterEach(() => {
  vi.clearAllMocks();
});

test('listKeywords without params calls the bare path', async () => {
  await listKeywords({});
  expect(apiFetch).toHaveBeenCalledWith('/admin/keywords');
});

test('listKeywords leaves out a blank q', async () => {
  await listKeywords({ q: '  ' });
  expect(apiFetch).toHaveBeenCalledWith('/admin/keywords');
});

test('listKeywords encodes kind, q and page', async () => {
  await listKeywords({ kind: 'gift', q: 'nến thơm', page: 2 });
  expect(apiFetch).toHaveBeenCalledWith(
    '/admin/keywords?kind=gift&q=n%E1%BA%BFn+th%C6%A1m&page=2',
  );
});

test('listKeywords trims q and skips non-integer page and per_page', async () => {
  await listKeywords({ q: ' nến ', page: 1.5, per_page: Number.NaN });
  expect(apiFetch).toHaveBeenCalledWith('/admin/keywords?q=n%E1%BA%BFn');
});

test('keywordsQueryKey treats an empty q like no q', () => {
  expect(keywordsQueryKey({ q: '' })).toEqual(keywordsQueryKey({}));
  expect(keywordsQueryKey({ q: ' nến ' })).toEqual(
    keywordsQueryKey({ q: 'nến' }),
  );
});
