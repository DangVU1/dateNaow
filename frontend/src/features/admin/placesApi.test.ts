import { apiFetch } from '../../shared/api/client';
import type { PlaceInput } from '../../shared/api/types';
import {
  adminPlaceQueryKey,
  adminPlacesQueryKey,
  adminPlacesRootKey,
  createPlace,
  getAdminPlace,
  hidePlace,
  listAdminPlaces,
  removePlacePhoto,
  unhidePlace,
  updatePlace,
  uploadPlacePhoto,
} from './placesApi';

vi.mock('../../shared/api/client', () => ({
  apiFetch: vi.fn(() =>
    Promise.resolve({ items: [], page: 1, per_page: 50, total: 0 }),
  ),
}));

afterEach(() => {
  vi.clearAllMocks();
});

const ID = '01936f3a-1b2c-7d4e-8f00-112233445566';

const INPUT: PlaceInput = {
  name: 'Cà phê Mây',
  address: '12 Lê Lợi, Bến Nghé',
  district: 'Quận 1',
  lat: 10.7725,
  lng: 106.698,
  price_min_vnd: 50000,
  price_max_vnd: 120000,
  rating: 4.3,
  category: 'cafe',
  tags: ['yên tĩnh'],
  opening_hours: [{ weekday: 5, opens_at: '18:00', closes_at: '02:00' }],
};

test('admin place keys live under one root', () => {
  expect(adminPlacesRootKey).toEqual(['admin-places']);
  expect(adminPlacesQueryKey({}).slice(0, 1)).toEqual(['admin-places']);
  expect(adminPlaceQueryKey(ID).slice(0, 1)).toEqual(['admin-places']);
  expect(adminPlacesQueryKey({})).not.toEqual(adminPlaceQueryKey(ID));
});

test('adminPlacesQueryKey normalises params like the keyword list', () => {
  expect(adminPlacesQueryKey({ q: '  ' })).toEqual(adminPlacesQueryKey({}));
  expect(adminPlacesQueryKey({ q: ' phở ', page: 1.5 })).toEqual(
    adminPlacesQueryKey({ q: 'phở' }),
  );
});

test('listAdminPlaces without params calls the bare path', async () => {
  await listAdminPlaces({});
  expect(apiFetch).toHaveBeenCalledWith('/admin/places');
});

test('listAdminPlaces encodes q, hidden and page', async () => {
  await listAdminPlaces({ q: 'phở', hidden: false, page: 2, per_page: 20 });
  expect(apiFetch).toHaveBeenCalledWith(
    '/admin/places?q=ph%E1%BB%9F&hidden=false&page=2&per_page=20',
  );
  await listAdminPlaces({ hidden: true, per_page: Number.NaN });
  expect(apiFetch).toHaveBeenLastCalledWith('/admin/places?hidden=true');
});

test('get, create and update use their methods and bodies', async () => {
  await getAdminPlace('a/b');
  expect(apiFetch).toHaveBeenLastCalledWith('/admin/places/a%2Fb');

  await createPlace(INPUT);
  expect(apiFetch).toHaveBeenLastCalledWith('/admin/places', {
    method: 'POST',
    json: INPUT,
  });

  await updatePlace(ID, INPUT);
  expect(apiFetch).toHaveBeenLastCalledWith(`/admin/places/${ID}`, {
    method: 'PATCH',
    json: INPUT,
  });
});

test('hide and unhide post to their paths', async () => {
  await hidePlace(ID);
  expect(apiFetch).toHaveBeenLastCalledWith(`/admin/places/${ID}/hide`, {
    method: 'POST',
  });
  await unhidePlace(ID);
  expect(apiFetch).toHaveBeenLastCalledWith(`/admin/places/${ID}/unhide`, {
    method: 'POST',
  });
});

test('photo upload sends one photo part as FormData; delete removes it', async () => {
  const file = new File(['png-bytes'], 'quan.png', { type: 'image/png' });
  await uploadPlacePhoto(ID, file);
  const [path, options] = vi.mocked(apiFetch).mock.lastCall ?? [];
  expect(path).toBe(`/admin/places/${ID}/photo`);
  expect(options?.method).toBe('PUT');
  const form = options?.formData;
  expect(form).toBeInstanceOf(FormData);
  expect([...(form?.keys() ?? [])]).toEqual(['photo']);
  expect((form?.get('photo') as File).name).toBe('quan.png');

  await removePlacePhoto(ID);
  expect(apiFetch).toHaveBeenLastCalledWith(`/admin/places/${ID}/photo`, {
    method: 'DELETE',
  });
});
