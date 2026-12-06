import { screen, waitFor, within } from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { apiFetch, refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { AdminPlaceDto } from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import { renderApp } from '../../test/renderApp';
import { MAX_PHOTO_BYTES } from './PlacePhotoField';
import { getAdminPlace, removePlacePhoto, uploadPlacePhoto } from './placesApi';

// Only the requests are faked; the query keys stay real.
vi.mock('./placesApi', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./placesApi')>()),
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

vi.mock('../../shared/api/client', () => ({
  apiFetch: vi.fn(),
  refreshAccessToken: vi.fn(),
  onSessionExpired: vi.fn(() => () => {}),
  waitForPendingRefresh: vi.fn(() => Promise.resolve()),
}));

const REMINDER =
  'Nên dùng ảnh đã xuất lại hoặc chụp màn hình; ảnh gốc từ điện thoại có thể chứa vị trí nơi chụp.';

function place(overrides: Partial<AdminPlaceDto> = {}): AdminPlaceDto {
  return {
    id: 'p1',
    name: 'Cà phê Mây',
    address: '12 Lê Lợi',
    district: 'Quận 1',
    price_min_vnd: 50000,
    price_max_vnd: 120000,
    rating: 4.3,
    category: 'cafe',
    tags: [],
    photo_url: null,
    lat: 10.7769,
    lng: 106.7009,
    hidden: false,
    opening_hours: [],
    ...overrides,
  };
}

function photo(bytes: number, type = 'image/jpeg', name = 'quan.jpg'): File {
  return new File([new Uint8Array(bytes)], name, { type });
}

// jsdom has no object URLs; these stand in for them.
const createObjectURL = vi.fn<(file: Blob) => string>(() => 'blob:preview');
const revokeObjectURL = vi.fn<(url: string) => void>();

async function findPhotoGroup() {
  return screen.findByRole('group', { name: 'Ảnh' });
}

beforeEach(() => {
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('admin@example.com', 'tok-1', { role: 'admin' }),
  );
  vi.mocked(apiFetch).mockResolvedValue(['Quận 1']);
  URL.createObjectURL = createObjectURL;
  URL.revokeObjectURL = revokeObjectURL;
});

afterEach(() => {
  vi.clearAllMocks();
});

/** Picks `file`; the preview then waits for "Lưu ảnh". */
async function pick(user: UserEvent, group: HTMLElement, file: File) {
  await user.upload(within(group).getByLabelText('Chọn ảnh'), file);
}

test('photo over 2 MB is rejected before upload', async () => {
  vi.mocked(getAdminPlace).mockResolvedValue(place());
  renderApp('/admin/places/p1');
  const user = userEvent.setup();
  const group = await findPhotoGroup();
  expect(within(group).getByText(REMINDER)).toBeInTheDocument();
  const input = within(group).getByLabelText('Chọn ảnh');

  await pick(user, group, photo(MAX_PHOTO_BYTES + 1));
  expect(uploadPlacePhoto).not.toHaveBeenCalled();
  expect(createObjectURL).not.toHaveBeenCalled();
  expect(input).toHaveAccessibleDescription('Ảnh lớn hơn 2 MB.');
  expect(within(group).getByRole('alert')).toHaveTextContent(
    'Ảnh lớn hơn 2 MB.',
  );
  expect(
    within(group).queryByRole('button', { name: 'Lưu ảnh' }),
  ).not.toBeInTheDocument();
  expect(MAX_PHOTO_BYTES).toBe(2 * 1024 * 1024);
});

test('a picked photo is previewed and only uploaded on "Lưu ảnh"', async () => {
  const after = place({ photo_url: '/media/places/new.jpg' });
  vi.mocked(getAdminPlace)
    .mockResolvedValueOnce(place())
    // The refetch never answers: the photo can only appear through the cache.
    .mockReturnValue(new Promise(() => {}));
  vi.mocked(uploadPlacePhoto).mockResolvedValue(after);
  renderApp('/admin/places/p1');
  const user = userEvent.setup();
  const group = await findPhotoGroup();
  expect(within(group).getByText('Chưa có ảnh.')).toBeInTheDocument();

  // Exactly 2 MiB is allowed.
  const file = photo(MAX_PHOTO_BYTES);
  await pick(user, group, file);
  expect(createObjectURL).toHaveBeenCalledWith(file);
  expect(
    within(group).getByRole('img', { name: 'Ảnh mới chọn' }),
  ).toHaveAttribute('src', 'blob:preview');
  expect(uploadPlacePhoto).not.toHaveBeenCalled();
  const save = within(group).getByRole('button', { name: 'Lưu ảnh' });
  expect(within(group).getByRole('status')).toHaveTextContent(
    'Đã chọn ảnh. Bấm “Lưu ảnh” để tải lên.',
  );

  await user.click(save);
  expect(uploadPlacePhoto).toHaveBeenCalledWith('p1', file);
  expect(
    await within(group).findByRole('img', { name: 'Ảnh của Cà phê Mây' }),
  ).toHaveAttribute('src', '/media/places/new.jpg');
  expect(within(group).getByText('Đã lưu ảnh.')).toHaveAttribute(
    'role',
    'status',
  );
  expect(
    within(group).queryByRole('img', { name: 'Ảnh mới chọn' }),
  ).not.toBeInTheDocument();
  expect(revokeObjectURL).toHaveBeenCalledWith('blob:preview');
  expect(within(group).getByLabelText('Chọn ảnh')).toHaveFocus();
  // The detail is refetched too, so a late answer cannot leave old data.
  await waitFor(() => {
    expect(getAdminPlace).toHaveBeenCalledTimes(2);
  });
});

test('"Thôi" drops the picked photo without uploading', async () => {
  vi.mocked(getAdminPlace).mockResolvedValue(
    place({ photo_url: '/media/places/a.jpg' }),
  );
  renderApp('/admin/places/p1');
  const user = userEvent.setup();
  const group = await findPhotoGroup();
  await pick(user, group, photo(10));
  await user.click(within(group).getByRole('button', { name: 'Thôi' }));

  expect(uploadPlacePhoto).not.toHaveBeenCalled();
  expect(
    within(group).queryByRole('img', { name: 'Ảnh mới chọn' }),
  ).not.toBeInTheDocument();
  // The stored photo is untouched.
  expect(
    within(group).getByRole('img', { name: 'Ảnh của Cà phê Mây' }),
  ).toHaveAttribute('src', '/media/places/a.jpg');
  expect(revokeObjectURL).toHaveBeenCalledWith('blob:preview');
  expect(within(group).getByLabelText('Chọn ảnh')).toHaveFocus();
});

test('leaving the page frees the preview', async () => {
  vi.mocked(getAdminPlace).mockResolvedValue(place());
  const { unmount } = renderApp('/admin/places/p1');
  const user = userEvent.setup();
  const group = await findPhotoGroup();
  await pick(user, group, photo(10));
  expect(revokeObjectURL).not.toHaveBeenCalled();
  unmount();
  expect(revokeObjectURL).toHaveBeenCalledWith('blob:preview');
});

test('upload errors are announced with their own messages', async () => {
  vi.mocked(getAdminPlace).mockResolvedValue(place());
  vi.mocked(uploadPlacePhoto)
    .mockRejectedValueOnce(
      new ApiError(422, 'validation_error', 'invalid', {
        fields: { photo: ['unsupported_type'] },
      }),
    )
    .mockRejectedValueOnce(new ApiError(413, 'payload_too_large', 'big'))
    .mockRejectedValueOnce(new ApiError(500, 'internal_error', 'boom'));
  renderApp('/admin/places/p1');
  const user = userEvent.setup();
  const group = await findPhotoGroup();
  const input = within(group).getByLabelText('Chọn ảnh');

  await pick(user, group, photo(10, 'image/png', 'trang.png'));
  await user.click(within(group).getByRole('button', { name: 'Lưu ảnh' }));
  expect(await within(group).findByRole('alert')).toHaveTextContent(
    'Chỉ nhận ảnh JPG, PNG hoặc WebP.',
  );
  expect(input).toHaveAccessibleDescription('Chỉ nhận ảnh JPG, PNG hoặc WebP.');

  // The preview stays, so "Lưu ảnh" can be tried again.
  await user.click(within(group).getByRole('button', { name: 'Lưu ảnh' }));
  await waitFor(() => {
    expect(within(group).getByRole('alert')).toHaveTextContent(
      'Ảnh lớn hơn 2 MB.',
    );
  });

  await user.click(within(group).getByRole('button', { name: 'Lưu ảnh' }));
  await waitFor(() => {
    expect(within(group).getByRole('alert')).toHaveTextContent(
      'Đã có lỗi, bạn thử lại sau nhé.',
    );
  });
});

test('while uploading, picking and saving again do nothing', async () => {
  vi.mocked(getAdminPlace).mockResolvedValue(place());
  vi.mocked(uploadPlacePhoto).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/places/p1');
  const user = userEvent.setup();
  const group = await findPhotoGroup();
  const input = within(group).getByLabelText('Chọn ảnh');
  await pick(user, group, photo(10));
  const save = within(group).getByRole('button', { name: 'Lưu ảnh' });
  await user.click(save);
  expect(within(group).getByText('Đang tải ảnh lên…')).toBeInTheDocument();
  expect(input).toHaveAttribute('aria-disabled', 'true');
  expect(save).toHaveAttribute('aria-disabled', 'true');
  await user.click(save);
  await user.click(within(group).getByRole('button', { name: 'Thôi' }));
  await pick(user, group, photo(20));
  expect(uploadPlacePhoto).toHaveBeenCalledTimes(1);
  expect(
    within(group).getByRole('img', { name: 'Ảnh mới chọn' }),
  ).toBeInTheDocument();
  expect(createObjectURL).toHaveBeenCalledTimes(1);
});

test('removing the photo asks first', async () => {
  const withPhoto = place({ photo_url: '/media/places/a.jpg' });
  const without = place();
  vi.mocked(getAdminPlace)
    .mockResolvedValueOnce(withPhoto)
    .mockReturnValue(new Promise(() => {}));
  vi.mocked(removePlacePhoto).mockResolvedValue(without);
  renderApp('/admin/places/p1');
  const user = userEvent.setup();
  const group = await findPhotoGroup();
  expect(
    within(group).getByRole('img', { name: 'Ảnh của Cà phê Mây' }),
  ).toHaveAttribute('src', '/media/places/a.jpg');

  await user.click(within(group).getByRole('button', { name: 'Xóa ảnh' }));
  const dialog = within(group).getByRole('alertdialog', {
    name: 'Xóa ảnh này?',
  });
  expect(within(dialog).getByRole('button', { name: 'Thôi' })).toHaveFocus();
  await user.keyboard('{Escape}');
  expect(within(group).queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(within(group).getByRole('button', { name: 'Xóa ảnh' })).toHaveFocus();
  expect(removePlacePhoto).not.toHaveBeenCalled();

  await user.click(within(group).getByRole('button', { name: 'Xóa ảnh' }));
  await user.click(
    within(within(group).getByRole('alertdialog')).getByRole('button', {
      name: 'Xóa',
    }),
  );
  expect(removePlacePhoto).toHaveBeenCalledWith('p1');
  expect(await within(group).findByText('Chưa có ảnh.')).toBeInTheDocument();
  expect(within(group).getByText('Đã xóa ảnh.')).toHaveAttribute(
    'role',
    'status',
  );
  expect(within(group).getByLabelText('Chọn ảnh')).toHaveFocus();
});

test('while removing, the question stays open and its buttons do nothing', async () => {
  vi.mocked(getAdminPlace).mockResolvedValue(
    place({ photo_url: '/media/places/a.jpg' }),
  );
  vi.mocked(removePlacePhoto).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/places/p1');
  const user = userEvent.setup();
  const group = await findPhotoGroup();
  await user.click(within(group).getByRole('button', { name: 'Xóa ảnh' }));
  const dialog = within(group).getByRole('alertdialog');
  const confirm = within(dialog).getByRole('button', { name: 'Xóa' });
  const cancel = within(dialog).getByRole('button', { name: 'Thôi' });
  await user.click(confirm);
  await user.click(confirm);
  expect(removePlacePhoto).toHaveBeenCalledTimes(1);
  for (const button of [confirm, cancel]) {
    expect(button).toHaveAttribute('aria-disabled', 'true');
  }
  await user.keyboard('{Escape}');
  await user.click(cancel);
  expect(within(group).getByRole('alertdialog')).toBeInTheDocument();
});

test('a failed removal keeps the question open with an alert', async () => {
  vi.mocked(getAdminPlace).mockResolvedValue(
    place({ photo_url: '/media/places/a.jpg' }),
  );
  vi.mocked(removePlacePhoto).mockRejectedValue(
    new ApiError(500, 'internal_error', 'boom'),
  );
  renderApp('/admin/places/p1');
  const user = userEvent.setup();
  const group = await findPhotoGroup();
  await user.click(within(group).getByRole('button', { name: 'Xóa ảnh' }));
  const dialog = within(group).getByRole('alertdialog');
  await user.click(within(dialog).getByRole('button', { name: 'Xóa' }));
  expect(await within(dialog).findByRole('alert')).toHaveTextContent(
    'Đã có lỗi, bạn thử lại sau nhé.',
  );
});
