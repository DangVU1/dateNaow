import { apiFetch } from '../../shared/api/client';
import type { GiftIdeaInput } from '../../shared/api/types';
import {
  adminGiftIdeaQueryKey,
  adminGiftIdeasQueryKey,
  adminGiftIdeasRootKey,
  createGiftIdea,
  getAdminGiftIdea,
  giftTypesQueryKey,
  hideGiftIdea,
  listAdminGiftIdeas,
  listGiftTypes,
  unhideGiftIdea,
  updateGiftIdea,
} from './giftIdeasApi';

vi.mock('../../shared/api/client', () => ({
  apiFetch: vi.fn(() =>
    Promise.resolve({ items: [], page: 1, per_page: 50, total: 0 }),
  ),
}));

afterEach(() => {
  vi.clearAllMocks();
});

const ID = '01936f3a-1b2c-7d4e-8f00-112233445566';

const INPUT: GiftIdeaInput = {
  name: 'Hộp nến thơm handmade',
  gift_type: 'Nến thơm',
  price_min_vnd: 200000,
  price_max_vnd: 400000,
  tags: ['thư giãn'],
  occasions: ['valentine', 'birthday'],
};

test('admin gift idea keys live under one root, gift types under another', () => {
  expect(adminGiftIdeasRootKey).toEqual(['admin-gift-ideas']);
  expect(adminGiftIdeasQueryKey({}).slice(0, 1)).toEqual(adminGiftIdeasRootKey);
  expect(adminGiftIdeaQueryKey(ID).slice(0, 1)).toEqual(adminGiftIdeasRootKey);
  expect(adminGiftIdeasQueryKey({})).not.toEqual(adminGiftIdeaQueryKey(ID));
  expect(giftTypesQueryKey).toEqual(['admin-gift-types']);
});

test('adminGiftIdeasQueryKey normalises params like the place list', () => {
  expect(adminGiftIdeasQueryKey({ q: '  ' })).toEqual(
    adminGiftIdeasQueryKey({}),
  );
  expect(adminGiftIdeasQueryKey({ q: ' nến ', page: 1.5 })).toEqual(
    adminGiftIdeasQueryKey({ q: 'nến' }),
  );
});

test('listAdminGiftIdeas sends only the parameters that are set', async () => {
  await listAdminGiftIdeas({});
  expect(apiFetch).toHaveBeenLastCalledWith('/admin/gift-ideas');
  await listAdminGiftIdeas({ q: 'nến', hidden: false, page: 2, per_page: 20 });
  expect(apiFetch).toHaveBeenLastCalledWith(
    '/admin/gift-ideas?q=n%E1%BA%BFn&hidden=false&page=2&per_page=20',
  );
  await listAdminGiftIdeas({ hidden: true, per_page: Number.NaN });
  expect(apiFetch).toHaveBeenLastCalledWith('/admin/gift-ideas?hidden=true');
});

test('get, create and update use their methods and bodies', async () => {
  await getAdminGiftIdea('a/b');
  expect(apiFetch).toHaveBeenLastCalledWith('/admin/gift-ideas/a%2Fb');

  await createGiftIdea(INPUT);
  expect(apiFetch).toHaveBeenLastCalledWith('/admin/gift-ideas', {
    method: 'POST',
    json: INPUT,
  });

  await updateGiftIdea(ID, INPUT);
  expect(apiFetch).toHaveBeenLastCalledWith(`/admin/gift-ideas/${ID}`, {
    method: 'PATCH',
    json: INPUT,
  });
});

test('hide and unhide post to their paths', async () => {
  await hideGiftIdea(ID);
  expect(apiFetch).toHaveBeenLastCalledWith(`/admin/gift-ideas/${ID}/hide`, {
    method: 'POST',
  });
  await unhideGiftIdea(ID);
  expect(apiFetch).toHaveBeenLastCalledWith(`/admin/gift-ideas/${ID}/unhide`, {
    method: 'POST',
  });
});

test('gift types come from their own path', async () => {
  await listGiftTypes();
  expect(apiFetch).toHaveBeenLastCalledWith('/admin/gift-types');
});
