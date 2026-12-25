import {
  act,
  fireEvent,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { apiFetch, refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { AdminPlaceDto } from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import {
  currentLocation,
  currentLocationState,
  renderApp,
} from '../../test/renderApp';
import {
  createPlace,
  getAdminPlace,
  listAdminPlaces,
  updatePlace,
} from './placesApi';

// Only the requests are faked; the query keys stay real.
vi.mock('./placesApi', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./placesApi')>()),
  listAdminPlaces: vi.fn(),
  getAdminPlace: vi.fn(),
  createPlace: vi.fn(),
  updatePlace: vi.fn(),
  uploadPlacePhoto: vi.fn(),
  removePlacePhoto: vi.fn(),
}));

vi.mock('../auth/api', () => ({
  login: vi.fn(),
  register: vi.fn(),
  logout: vi.fn(),
}));

// `GET /areas` goes through `apiFetch` (date-plans/api.ts).
vi.mock('../../shared/api/client', () => ({
  apiFetch: vi.fn(),
  refreshAccessToken: vi.fn(),
  onSessionExpired: vi.fn(() => () => {}),
  waitForPendingRefresh: vi.fn(() => Promise.resolve()),
}));

const AREAS = ['Quận 1', 'Quận 3', 'Bình Thạnh'];

function place(overrides: Partial<AdminPlaceDto> = {}): AdminPlaceDto {
  return {
    id: 'p1',
    name: 'Cà phê Mây',
    address: '12 Lê Lợi',
    district: 'Quận 3',
    price_min_vnd: 50000,
    price_max_vnd: 120000,
    rating: 4.3,
    category: 'cafe',
    tags: ['lãng mạn'],
    photo_url: null,
    lat: 10.7769,
    lng: 106.7009,
    hidden: false,
    opening_hours: [{ weekday: 0, opens_at: '08:00', closes_at: '22:00' }],
    ...overrides,
  };
}

function form() {
  return screen.getByRole('form', { name: 'Thông tin địa điểm' });
}

/** Click then paste: one input event, much faster than typing each key. */
async function fill(user: UserEvent, input: HTMLElement, text: string) {
  await user.click(input);
  await user.paste(text);
}

async function fillNewPlace(user: UserEvent, { unknownHours = true } = {}) {
  const f = await screen.findByRole('form', { name: 'Thông tin địa điểm' });
  // First, so the seven weekday rows are not re-rendered on every field.
  if (unknownHours) {
    await user.click(
      within(f).getByRole('checkbox', { name: 'Chưa rõ giờ mở cửa' }),
    );
  }
  await fill(user, within(f).getByLabelText('Tên'), 'Cà phê Mây');
  await fill(user, within(f).getByLabelText('Địa chỉ'), '12 Lê Lợi');
  await screen.findByRole('option', { name: 'Quận 1' });
  await user.selectOptions(within(f).getByLabelText('Quận'), 'Quận 1');
  // How an admin enters it: pasted from Google Maps.
  await fill(user, within(f).getByLabelText('Tọa độ'), '10.7769, 106.7009');
  await fill(
    user,
    within(f).getByLabelText('Giá thấp nhất mỗi người (đ)'),
    '50000',
  );
  await fill(
    user,
    within(f).getByLabelText('Giá cao nhất mỗi người (đ)'),
    '120000',
  );
  await fill(user, within(f).getByLabelText('Điểm (1.0 - 5.0)'), '4.3');
  await user.selectOptions(within(f).getByLabelText('Loại hình'), 'Cà phê');
  await fill(
    user,
    within(f).getByLabelText('Thẻ (cách nhau bằng dấu phẩy)'),
    'lãng mạn, , yên tĩnh',
  );
}

beforeEach(() => {
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('admin@example.com', 'tok-1', { role: 'admin' }),
  );
  vi.mocked(apiFetch).mockImplementation((path: string) =>
    path === '/areas'
      ? Promise.resolve(AREAS)
      : Promise.reject(new Error(`unexpected ${path}`)),
  );
});

afterEach(() => {
  vi.clearAllMocks();
});

test('pasting "10.7769, 106.7009" fills latitude and longitude', async () => {
  vi.mocked(createPlace).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/places/new');
  const user = userEvent.setup();
  await fillNewPlace(user);

  expect(
    screen.getByText('Vĩ độ 10.7769, kinh độ 106.7009'),
  ).toBeInTheDocument();
  const maps = screen.getByRole('link', { name: 'Mở Google Maps' });
  expect(maps).toHaveAttribute(
    'href',
    'https://www.google.com/maps?q=10.7769,106.7009',
  );
  expect(maps).toHaveAttribute('target', '_blank');
  expect(maps).toHaveAttribute('rel', 'noopener noreferrer');

  await user.click(within(form()).getByRole('button', { name: 'Lưu' }));
  expect(createPlace).toHaveBeenCalledWith({
    name: 'Cà phê Mây',
    address: '12 Lê Lợi',
    district: 'Quận 1',
    lat: 10.7769,
    lng: 106.7009,
    price_min_vnd: 50000,
    price_max_vnd: 120000,
    rating: 4.3,
    category: 'cafe',
    tags: ['lãng mạn', 'yên tĩnh'],
    opening_hours: [],
  });
});

test('a coordinate that is not a pair shows an error and sends nothing', async () => {
  renderApp('/admin/places/new');
  const user = userEvent.setup();
  await fillNewPlace(user);
  const coordinates = within(form()).getByLabelText('Tọa độ');
  await user.clear(coordinates);
  await user.type(coordinates, '10.7769');
  expect(
    screen.queryByRole('link', { name: 'Mở Google Maps' }),
  ).not.toBeInTheDocument();

  await user.click(within(form()).getByRole('button', { name: 'Lưu' }));
  expect(createPlace).not.toHaveBeenCalled();
  expect(coordinates).toHaveAccessibleDescription(
    'Tọa độ cần có dạng “10.7769, 106.7009”.',
  );
  expect(coordinates).toHaveFocus();
  // Editing the box clears the message.
  await user.type(coordinates, ', 106.7');
  expect(coordinates).not.toHaveAttribute('aria-invalid', 'true');
});

test('shows min_above_max and out_of_range field errors from the server', async () => {
  vi.mocked(createPlace).mockRejectedValue(
    new ApiError(422, 'validation_error', 'invalid', {
      fields: {
        price_min_vnd: ['min_above_max'],
        rating: ['out_of_range'],
        lng: ['out_of_range'],
      },
    }),
  );
  renderApp('/admin/places/new');
  const user = userEvent.setup();
  await fillNewPlace(user);
  await user.click(within(form()).getByRole('button', { name: 'Lưu' }));

  const priceMin = within(form()).getByLabelText('Giá thấp nhất mỗi người (đ)');
  await waitFor(() => {
    expect(priceMin).toHaveAccessibleDescription(
      'Giá thấp nhất không được lớn hơn giá cao nhất.',
    );
  });
  expect(
    within(form()).getByLabelText('Điểm (1.0 - 5.0)'),
  ).toHaveAccessibleDescription('Điểm từ 1.0 đến 5.0, bước 0.1.');
  expect(within(form()).getByLabelText('Tọa độ')).toHaveAccessibleDescription(
    'Tọa độ phải nằm trong TP.HCM (vĩ độ 10.3 - 11.2, kinh độ 106.3 - 107.1).',
  );
  // The first field with a message gets focus; no extra form alert.
  expect(within(form()).getByLabelText('Tọa độ')).toHaveFocus();
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
});

test('an error that is not about a field shows an alert', async () => {
  vi.mocked(createPlace).mockRejectedValue(
    new ApiError(500, 'internal_error', 'boom'),
  );
  renderApp('/admin/places/new');
  const user = userEvent.setup();
  await fillNewPlace(user);
  await user.click(within(form()).getByRole('button', { name: 'Lưu' }));
  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Đã có lỗi, bạn thử lại sau nhé.',
  );
});

test('create then redirects to the edit page with the photo field', async () => {
  const created = place({
    id: 'p9',
    district: 'Quận 1',
    tags: ['lãng mạn', 'yên tĩnh'],
    opening_hours: [],
  });
  vi.mocked(createPlace).mockResolvedValue(created);
  vi.mocked(getAdminPlace).mockResolvedValue(created);
  renderApp('/admin/places/new');
  const user = userEvent.setup();
  await fillNewPlace(user);
  await user.click(within(form()).getByRole('button', { name: 'Lưu' }));

  expect(
    await screen.findByRole('heading', { level: 1, name: 'Sửa địa điểm' }),
  ).toBeInTheDocument();
  expect(currentLocation()).toBe('/admin/places/p9');
  const notice = screen.getByText(
    'Đã thêm địa điểm. Bạn có thể thêm ảnh ở dưới.',
  );
  expect(notice).toHaveAttribute('role', 'status');
  // Focus is not left on <body> after the form is replaced. An effect moves
  // it, which may run just after the heading is found.
  await waitFor(() => {
    expect(notice).toHaveFocus();
  });
  await waitFor(() => {
    expect(currentLocationState()).toBeNull();
  });
  expect(currentLocation()).toBe('/admin/places/p9');
  // The message stays for this visit.
  expect(notice).toBeInTheDocument();
  expect(screen.getByLabelText('Chọn ảnh')).toHaveAttribute(
    'accept',
    'image/jpeg,image/png,image/webp',
  );
  // The form shows the saved place, not what was left of the new form.
  expect(within(form()).getByLabelText('Tên')).toHaveValue('Cà phê Mây');
  expect(within(form()).getByLabelText('Tọa độ')).toHaveValue(
    '10.7769, 106.7009',
  );
  expect(
    within(form()).getByRole('checkbox', { name: 'Chưa rõ giờ mở cửa' }),
  ).toBeChecked();
});

test('the new place page has no photo field', async () => {
  renderApp('/admin/places/new');
  await screen.findByRole('form', { name: 'Thông tin địa điểm' });
  expect(screen.queryByLabelText('Chọn ảnh')).not.toBeInTheDocument();
});

test('edit loads the place into the form and saves it', async () => {
  const before = place();
  const after = { ...before, name: 'Cà phê Mây 2' };
  vi.mocked(getAdminPlace).mockResolvedValue(before);
  vi.mocked(updatePlace).mockResolvedValue(after);
  renderApp('/admin/places/p1');
  const user = userEvent.setup();

  const f = await screen.findByRole('form', { name: 'Thông tin địa điểm' });
  expect(getAdminPlace).toHaveBeenCalledWith('p1');
  await screen.findByRole('option', { name: 'Quận 3' });
  expect(within(f).getByLabelText('Quận')).toHaveValue('Quận 3');
  expect(within(f).getByLabelText('Giá thấp nhất mỗi người (đ)')).toHaveValue(
    '50000',
  );
  expect(within(f).getByLabelText('Điểm (1.0 - 5.0)')).toHaveValue('4.3');
  expect(within(f).getByLabelText('Loại hình')).toHaveValue('cafe');
  expect(within(f).getByLabelText('Thẻ (cách nhau bằng dấu phẩy)')).toHaveValue(
    'lãng mạn',
  );
  const monday = within(f).getByRole('group', { name: 'Thứ 2' });
  expect(within(monday).getByLabelText('Giờ mở')).toHaveValue('08:00');
  const tuesday = within(f).getByRole('group', { name: 'Thứ 3' });
  expect(
    within(tuesday).getByRole('checkbox', { name: 'Đóng cửa' }),
  ).toBeChecked();

  const name = within(f).getByLabelText('Tên');
  await user.clear(name);
  await user.type(name, 'Cà phê Mây 2');
  await user.click(within(f).getByRole('button', { name: 'Lưu' }));

  expect(updatePlace).toHaveBeenCalledWith('p1', {
    name: 'Cà phê Mây 2',
    address: '12 Lê Lợi',
    district: 'Quận 3',
    lat: 10.7769,
    lng: 106.7009,
    price_min_vnd: 50000,
    price_max_vnd: 120000,
    rating: 4.3,
    category: 'cafe',
    tags: ['lãng mạn'],
    opening_hours: [{ weekday: 0, opens_at: '08:00', closes_at: '22:00' }],
  });
  expect(await screen.findByText('Đã lưu.')).toHaveAttribute('role', 'status');
});

test('a district outside the list shows "Khác…" with the name', async () => {
  vi.mocked(getAdminPlace).mockResolvedValue(place({ district: 'Củ Chi' }));
  renderApp('/admin/places/p1');
  const f = await screen.findByRole('form', { name: 'Thông tin địa điểm' });
  await screen.findByRole('option', { name: 'Quận 3' });
  expect(within(f).getByLabelText('Quận')).toHaveValue('__other__');
  expect(within(f).getByLabelText('Quận khác')).toHaveValue('Củ Chi');
});

test('"Khác…" opens a text box for another district', async () => {
  vi.mocked(createPlace).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/places/new');
  const user = userEvent.setup();
  await fillNewPlace(user);
  const select = within(form()).getByLabelText('Quận');
  expect(
    within(select)
      .getAllByRole('option')
      .map((o) => o.textContent),
  ).toEqual(['Chọn quận', ...AREAS, 'Khác…']);
  expect(within(form()).queryByLabelText('Quận khác')).not.toBeInTheDocument();

  await user.selectOptions(select, 'Khác…');
  const other = within(form()).getByLabelText('Quận khác');
  expect(other).toHaveValue('');
  expect(other).toHaveFocus();
  await user.type(other, 'Củ Chi');
  await user.click(within(form()).getByRole('button', { name: 'Lưu' }));
  expect(createPlace).toHaveBeenCalledWith(
    expect.objectContaining({ district: 'Củ Chi' }),
  );
});

test('while saving, inputs are read-only and Lưu does nothing', async () => {
  vi.mocked(createPlace).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/places/new');
  const user = userEvent.setup();
  await fillNewPlace(user);
  const save = within(form()).getByRole('button', { name: 'Lưu' });
  await user.click(save);
  await user.click(save);

  expect(createPlace).toHaveBeenCalledTimes(1);
  expect(save).toHaveAttribute('aria-disabled', 'true');
  expect(save).not.toBeDisabled();
  for (const label of ['Tên', 'Địa chỉ', 'Tọa độ', 'Điểm (1.0 - 5.0)']) {
    expect(within(form()).getByLabelText(label)).toHaveAttribute('readonly');
  }
  const select = within(form()).getByLabelText('Loại hình');
  expect(select).toHaveAttribute('aria-disabled', 'true');
  fireEvent.change(select, { target: { value: 'bar' } });
  expect(select).toHaveValue('cafe');
});

test('a place that does not exist shows a not-found message', async () => {
  vi.mocked(getAdminPlace).mockRejectedValue(
    new ApiError(404, 'not_found', 'gone'),
  );
  renderApp('/admin/places/khong-co');
  expect(
    await screen.findByText('Không tìm thấy địa điểm này.'),
  ).toBeInTheDocument();
  expect(getAdminPlace).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole('form')).not.toBeInTheDocument();
  expect(
    screen.getByRole('link', { name: 'Về danh sách địa điểm' }),
  ).toHaveAttribute('href', '/admin/places');
});

test('when the area list cannot load, the district can still be typed', async () => {
  vi.mocked(apiFetch).mockRejectedValue(new ApiError(500, 'internal_error'));
  renderApp('/admin/places/new');
  const user = userEvent.setup();
  const f = await screen.findByRole('form', { name: 'Thông tin địa điểm' });
  const select = within(f).getByLabelText('Quận');
  await user.selectOptions(select, 'Khác…');
  expect(within(f).getByLabelText('Quận khác')).toBeInTheDocument();
});

test('leaving before the create answers stays on the list', async () => {
  let answer: (place: AdminPlaceDto) => void = () => {};
  vi.mocked(createPlace).mockReturnValue(
    new Promise((resolve) => {
      answer = resolve;
    }),
  );
  vi.mocked(listAdminPlaces).mockResolvedValue({
    items: [],
    page: 1,
    per_page: 50,
    total: 0,
  });
  renderApp('/admin/places/new');
  const user = userEvent.setup();
  await fillNewPlace(user);
  await user.click(within(form()).getByRole('button', { name: 'Lưu' }));
  await user.click(screen.getByRole('link', { name: 'Về danh sách địa điểm' }));
  expect(
    await screen.findByRole('heading', { level: 1, name: 'Địa điểm' }),
  ).toBeInTheDocument();

  answer(place({ id: 'p9' }));
  // Let the answer and every callback run.
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(currentLocation()).toBe('/admin/places');
  expect(
    screen.getByRole('heading', { level: 1, name: 'Địa điểm' }),
  ).toBeInTheDocument();
});

test('an incomplete day focuses its first empty time, not "Chưa rõ giờ mở cửa"', async () => {
  renderApp('/admin/places/new');
  const user = userEvent.setup();
  await fillNewPlace(user, { unknownHours: false });
  await user.click(within(form()).getByRole('button', { name: 'Lưu' }));

  expect(createPlace).not.toHaveBeenCalled();
  const hours = within(form()).getByRole('group', { name: 'Giờ mở cửa' });
  expect(hours).toHaveAccessibleDescription(
    'Bạn nhập đủ giờ mở và giờ đóng nhé.',
  );
  const monday = within(hours).getByRole('group', { name: 'Thứ 2' });
  expect(within(monday).getByLabelText('Giờ mở')).toHaveFocus();
});

test('maps tags and opening hours errors from the server onto the page', async () => {
  vi.mocked(createPlace)
    .mockRejectedValueOnce(
      new ApiError(422, 'validation_error', 'invalid', {
        fields: {
          tags: ['invalid_tag'],
          opening_hours: ['overlapping_hours'],
        },
      }),
    )
    .mockRejectedValueOnce(
      new ApiError(422, 'validation_error', 'invalid', {
        fields: { tags: ['too_many_tags'] },
      }),
    )
    .mockRejectedValueOnce(
      new ApiError(422, 'validation_error', 'invalid', {
        fields: { opening_hours: ['overlapping_hours'] },
      }),
    );
  renderApp('/admin/places/new');
  const user = userEvent.setup();
  await fillNewPlace(user);
  const tags = within(form()).getByLabelText('Thẻ (cách nhau bằng dấu phẩy)');
  const hours = within(form()).getByRole('group', { name: 'Giờ mở cửa' });
  const save = within(form()).getByRole('button', { name: 'Lưu' });

  await user.click(save);
  await waitFor(() => {
    expect(tags).toHaveAccessibleDescription(
      'Mỗi thẻ tối đa 4 từ và 60 ký tự, không có chữ số.',
    );
  });
  expect(hours).toHaveAccessibleDescription(
    'Các ca bị trùng giờ nhau (kể cả ca qua nửa đêm).',
  );
  expect(tags).toHaveFocus();

  await user.click(save);
  await waitFor(() => {
    expect(tags).toHaveAccessibleDescription('Tối đa 10 thẻ.');
  });
  expect(hours).not.toHaveAccessibleDescription();

  // Only the hours: with no empty time, the group itself takes focus.
  await user.click(save);
  await waitFor(() => {
    expect(hours).toHaveAccessibleDescription(
      'Các ca bị trùng giờ nhau (kể cả ca qua nửa đêm).',
    );
  });
  expect(hours).toHaveFocus();
});

test('a save answered 404 says the place is not there', async () => {
  vi.mocked(getAdminPlace).mockResolvedValue(place());
  vi.mocked(updatePlace).mockRejectedValue(
    new ApiError(404, 'not_found', 'gone'),
  );
  renderApp('/admin/places/p1');
  const user = userEvent.setup();
  const f = await screen.findByRole('form', { name: 'Thông tin địa điểm' });
  await user.click(within(f).getByRole('button', { name: 'Lưu' }));
  expect(await within(f).findByRole('alert')).toHaveTextContent(
    'Không tìm thấy địa điểm này.',
  );
});

test('while the area list loads, a listed district is not shown as free text', async () => {
  let answerAreas: (areas: string[]) => void = () => {};
  vi.mocked(apiFetch).mockImplementation((path: string) =>
    path === '/areas'
      ? new Promise((resolve) => {
          answerAreas = resolve;
        })
      : Promise.reject(new Error(`unexpected ${path}`)),
  );
  vi.mocked(getAdminPlace).mockResolvedValue(place({ district: 'Quận 3' }));
  renderApp('/admin/places/p1');
  const f = await screen.findByRole('form', { name: 'Thông tin địa điểm' });
  expect(within(f).queryByLabelText('Quận khác')).not.toBeInTheDocument();

  answerAreas(AREAS);
  await screen.findByRole('option', { name: 'Quận 3' });
  expect(within(f).getByLabelText('Quận')).toHaveValue('Quận 3');
  expect(within(f).queryByLabelText('Quận khác')).not.toBeInTheDocument();
});

test('when the area list cannot load, a stored district shows as free text', async () => {
  vi.mocked(apiFetch).mockRejectedValue(new ApiError(404, 'not_found'));
  vi.mocked(getAdminPlace).mockResolvedValue(place({ district: 'Quận 3' }));
  renderApp('/admin/places/p1');
  const f = await screen.findByRole('form', { name: 'Thông tin địa điểm' });
  expect(await within(f).findByLabelText('Quận khác')).toHaveValue('Quận 3');
});

test('opening a place again waits for its current values', async () => {
  // Somebody else changes the price between the two visits: a form filled
  // from the cached copy would write the old price back (PATCH replaces
  // every field).
  let answer: (current: AdminPlaceDto) => void = () => {};
  vi.mocked(getAdminPlace)
    .mockResolvedValueOnce(place())
    .mockReturnValueOnce(
      new Promise((resolve) => {
        answer = resolve;
      }),
    );
  vi.mocked(listAdminPlaces).mockResolvedValue({
    items: [place()],
    page: 1,
    per_page: 50,
    total: 1,
  });
  renderApp('/admin/places/p1');
  const user = userEvent.setup();
  await screen.findByRole('form', { name: 'Thông tin địa điểm' });
  await user.click(screen.getByRole('link', { name: 'Về danh sách địa điểm' }));
  await user.click(await screen.findByRole('link', { name: 'Sửa' }));
  expect(
    screen.getByRole('heading', { level: 1, name: 'Sửa địa điểm' }),
  ).toBeInTheDocument();
  expect(screen.queryByRole('form')).not.toBeInTheDocument();

  answer(place({ price_max_vnd: 350000 }));
  const f = await screen.findByRole('form', { name: 'Thông tin địa điểm' });
  expect(within(f).getByLabelText('Giá cao nhất mỗi người (đ)')).toHaveValue(
    '350000',
  );
});

test('opening a place again shows an error, not its cached copy, when the fetch fails', async () => {
  vi.mocked(getAdminPlace)
    .mockResolvedValueOnce(place())
    .mockRejectedValueOnce(new ApiError(403, 'forbidden', 'no'))
    .mockResolvedValueOnce(place({ price_max_vnd: 350000 }))
    .mockRejectedValue(new ApiError(403, 'forbidden', 'no'));
  vi.mocked(listAdminPlaces).mockResolvedValue({
    items: [place()],
    page: 1,
    per_page: 50,
    total: 1,
  });
  renderApp('/admin/places/p1');
  const user = userEvent.setup();
  await screen.findByRole('form', { name: 'Thông tin địa điểm' });
  await user.click(screen.getByRole('link', { name: 'Về danh sách địa điểm' }));
  await user.click(await screen.findByRole('link', { name: 'Sửa' }));
  expect(await screen.findByRole('alert')).toBeInTheDocument();
  expect(screen.queryByRole('form')).not.toBeInTheDocument();

  // Coming back to the tab fetches again: the form opens with the answer.
  const refocus = () => {
    act(() => {
      window.dispatchEvent(new Event('visibilitychange'));
    });
  };
  refocus();
  const f = await screen.findByRole('form', { name: 'Thông tin địa điểm' });
  expect(within(f).getByLabelText('Giá cao nhất mỗi người (đ)')).toHaveValue(
    '350000',
  );

  // A later fetch that fails does not take away what is being typed.
  await fill(user, within(f).getByLabelText('Tên'), ' mới');
  refocus();
  await waitFor(() => {
    expect(getAdminPlace).toHaveBeenCalledTimes(4);
  });
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(within(form()).getByLabelText('Tên')).toHaveValue('Cà phê Mây mới');
});
