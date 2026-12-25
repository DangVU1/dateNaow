import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { apiFetch, refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { AdminPlaceDto, Paged } from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import { renderApp } from '../../test/renderApp';
import {
  getAdminPlace,
  hidePlace,
  listAdminPlaces,
  unhidePlace,
} from './placesApi';

// Only the requests are faked; the query keys stay real.
vi.mock('./placesApi', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./placesApi')>()),
  listAdminPlaces: vi.fn(),
  getAdminPlace: vi.fn(),
  hidePlace: vi.fn(),
  unhidePlace: vi.fn(),
}));

vi.mock('../auth/api', () => ({
  login: vi.fn(),
  register: vi.fn(),
  logout: vi.fn(),
}));

// `GET /areas` of the edit page goes through `apiFetch`.
vi.mock('../../shared/api/client', () => ({
  apiFetch: vi.fn(),
  refreshAccessToken: vi.fn(),
  onSessionExpired: vi.fn(() => () => {}),
  waitForPendingRefresh: vi.fn(() => Promise.resolve()),
}));

function place(
  id: string,
  name: string,
  overrides: Partial<AdminPlaceDto> = {},
): AdminPlaceDto {
  return {
    id,
    name,
    address: '12 Lê Lợi',
    district: 'Quận 1',
    price_min_vnd: 200000,
    price_max_vnd: 300000,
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

function paged(
  items: AdminPlaceDto[],
  page = 1,
  total = items.length,
): Paged<AdminPlaceDto> {
  return { items, page, per_page: 50, total };
}

async function findList() {
  return screen.findByRole('list', { name: 'Danh sách địa điểm' });
}

beforeEach(() => {
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('admin@example.com', 'tok-1', { role: 'admin' }),
  );
});

afterEach(() => {
  vi.clearAllMocks();
});

test('shows each place as a card with photo, district, price, rating and state', async () => {
  vi.mocked(listAdminPlaces).mockResolvedValue(
    paged([
      place('p1', 'Cà phê Mây', {
        photo_url: '/media/places/a.jpg',
        district: 'Quận 3',
      }),
      place('p2', 'Phở Hòa', {
        category: 'food',
        hidden: true,
        price_min_vnd: 50000,
        price_max_vnd: 50000,
        rating: 5,
      }),
    ]),
  );
  renderApp('/admin/places');

  const [first, second] = within(await findList()).getAllByRole('listitem');
  expect(within(first).getByText('Cà phê Mây')).toBeInTheDocument();
  expect(within(first).getByText('Quận 3')).toBeInTheDocument();
  expect(within(first).getByText('200k-300k/người')).toBeInTheDocument();
  expect(within(first).getByText('4,3')).toBeInTheDocument();
  expect(within(first).getByText('Cà phê')).toBeInTheDocument();
  expect(first.querySelector('img')).toHaveAttribute(
    'src',
    '/media/places/a.jpg',
  );
  expect(within(first).queryByText('Đã ẩn')).not.toBeInTheDocument();
  expect(within(first).getByRole('button', { name: 'Ẩn' })).toBeInTheDocument();
  expect(within(first).getByRole('link', { name: 'Sửa' })).toHaveAttribute(
    'href',
    '/admin/places/p1',
  );

  expect(within(second).getByText('Đã ẩn')).toBeInTheDocument();
  expect(within(second).getByText('50k/người')).toBeInTheDocument();
  expect(within(second).getByText('5,0')).toBeInTheDocument();
  expect(second.querySelector('img')).toBeNull();
  expect(
    within(second).getByRole('button', { name: 'Hiện' }),
  ).toBeInTheDocument();

  expect(screen.getByRole('link', { name: 'Thêm địa điểm' })).toHaveAttribute(
    'href',
    '/admin/places/new',
  );
  expect(listAdminPlaces).toHaveBeenCalledWith({ page: 1 });
});

test('the filter maps to the hidden parameter and resets the page', async () => {
  vi.mocked(listAdminPlaces).mockResolvedValue(
    paged([place('p1', 'Cà phê Mây')], 1, 120),
  );
  renderApp('/admin/places');
  const user = userEvent.setup();
  await findList();
  await user.click(screen.getByRole('button', { name: 'Trang sau' }));
  await waitFor(() => {
    expect(listAdminPlaces).toHaveBeenLastCalledWith({ page: 2 });
  });

  const filter = screen.getByRole('combobox', { name: 'Trạng thái' });
  expect(
    within(filter)
      .getAllByRole('option')
      .map((o) => o.textContent),
  ).toEqual(['Đang hiện', 'Đã ẩn', 'Tất cả']);
  // The plan's order, but everything is shown until a filter is picked.
  expect(filter).toHaveValue('all');
  await user.selectOptions(filter, 'Đang hiện');
  await waitFor(() => {
    expect(listAdminPlaces).toHaveBeenLastCalledWith({
      hidden: false,
      page: 1,
    });
  });
  await user.selectOptions(filter, 'Đã ẩn');
  await waitFor(() => {
    expect(listAdminPlaces).toHaveBeenLastCalledWith({ hidden: true, page: 1 });
  });
  await user.selectOptions(filter, 'Tất cả');
  await waitFor(() => {
    expect(listAdminPlaces).toHaveBeenLastCalledWith({ page: 1 });
  });
});

test('search sends q only on submit', async () => {
  vi.mocked(listAdminPlaces).mockResolvedValue(paged([place('p1', 'Phở Hòa')]));
  renderApp('/admin/places');
  const user = userEvent.setup();
  await findList();
  const calls = vi.mocked(listAdminPlaces).mock.calls.length;
  const search = screen.getByRole('searchbox', { name: 'Tìm địa điểm' });
  await user.type(search, 'pho');
  expect(listAdminPlaces).toHaveBeenCalledTimes(calls);
  await user.keyboard('{Enter}');
  await waitFor(() => {
    expect(listAdminPlaces).toHaveBeenLastCalledWith({ q: 'pho', page: 1 });
  });
});

test('a search the server finds too long shows a message on the box', async () => {
  vi.mocked(listAdminPlaces).mockImplementation((params = {}) =>
    params.q === undefined
      ? Promise.resolve(paged([place('p1', 'Phở Hòa')]))
      : Promise.reject(
          new ApiError(422, 'validation_error', 'invalid', {
            fields: { q: ['too_long'] },
          }),
        ),
  );
  renderApp('/admin/places');
  const user = userEvent.setup();
  await findList();
  const search = screen.getByRole('searchbox', { name: 'Tìm địa điểm' });
  await user.type(search, `${'a'.repeat(61)}{Enter}`);
  await waitFor(() => {
    expect(search).toHaveAccessibleDescription('Cụm tìm dài tối đa 60 ký tự.');
  });
  expect(screen.queryByRole('list')).not.toBeInTheDocument();
});

test('shows a message when there is no place yet', async () => {
  vi.mocked(listAdminPlaces).mockResolvedValue(paged([]));
  renderApp('/admin/places');
  expect(await screen.findByText('Chưa có địa điểm nào.')).toBeInTheDocument();
});

test('hide asks for confirmation and updates the card', async () => {
  const visible = place('p1', 'Cà phê Mây');
  const hidden = { ...visible, hidden: true };
  vi.mocked(listAdminPlaces)
    .mockResolvedValueOnce(paged([visible]))
    // The refetch never answers: the card can only change through the cache.
    .mockReturnValue(new Promise(() => {}));
  vi.mocked(hidePlace).mockResolvedValue(hidden);
  renderApp('/admin/places');
  const user = userEvent.setup();

  const item = within(await findList()).getByRole('listitem');
  const hide = within(item).getByRole('button', { name: 'Ẩn' });
  await user.click(hide);
  const dialog = within(item).getByRole('alertdialog', {
    name: 'Ẩn địa điểm này?',
  });
  expect(dialog).toHaveAccessibleDescription('Cà phê Mây');
  expect(within(dialog).getByRole('button', { name: 'Thôi' })).toHaveFocus();
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(within(item).getByRole('button', { name: 'Ẩn' })).toHaveFocus();
  expect(hidePlace).not.toHaveBeenCalled();

  await user.click(within(item).getByRole('button', { name: 'Ẩn' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Ẩn' }),
  );
  expect(hidePlace).toHaveBeenCalledWith('p1');
  expect(await within(item).findByText('Đã ẩn')).toBeInTheDocument();
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(within(item).getByRole('button', { name: 'Hiện' })).toHaveFocus();
  await waitFor(() => {
    expect(listAdminPlaces).toHaveBeenCalledTimes(2);
  });
});

test('unhide needs no confirmation', async () => {
  const hidden = place('p1', 'Cà phê Mây', { hidden: true });
  const visible = { ...hidden, hidden: false };
  vi.mocked(listAdminPlaces)
    .mockResolvedValueOnce(paged([hidden]))
    .mockReturnValue(new Promise(() => {}));
  vi.mocked(unhidePlace).mockResolvedValue(visible);
  renderApp('/admin/places');
  const user = userEvent.setup();

  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Hiện' }));
  expect(unhidePlace).toHaveBeenCalledWith('p1');
  await waitFor(() => {
    expect(within(item).queryByText('Đã ẩn')).not.toBeInTheDocument();
  });
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(within(item).getByRole('button', { name: 'Ẩn' })).toHaveFocus();
});

test('hiding the last card of a filtered page steps back and keeps focus on the page', async () => {
  // "Đang hiện": 51 visible places, 50 per page; page 2 holds one.
  const last = place('p51', 'Chỗ cuối');
  vi.mocked(listAdminPlaces).mockImplementation((params = {}) => {
    if (params.hidden !== false) {
      return Promise.resolve(paged([place('p0', 'Chỗ đầu')], 1, 51));
    }
    if (vi.mocked(hidePlace).mock.calls.length > 0) {
      return params.page === 1
        ? Promise.resolve(paged([place('p1', 'Chỗ đầu')], 1, 50))
        : new Promise(() => {});
    }
    return Promise.resolve(
      params.page === 2
        ? paged([last], 2, 51)
        : paged([place('p1', 'Chỗ đầu')], 1, 51),
    );
  });
  vi.mocked(hidePlace).mockResolvedValue({ ...last, hidden: true });
  renderApp('/admin/places');
  const user = userEvent.setup();
  await findList();
  await user.selectOptions(
    screen.getByRole('combobox', { name: 'Trạng thái' }),
    'Đang hiện',
  );
  await user.click(screen.getByRole('button', { name: 'Trang sau' }));
  expect(await screen.findByText('Chỗ cuối')).toBeInTheDocument();

  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Ẩn' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Ẩn' }),
  );

  expect(await screen.findByText('Chỗ đầu')).toBeInTheDocument();
  expect(screen.queryByText('Chỗ cuối')).not.toBeInTheDocument();
  expect(screen.getByText('Trang 1 / 1')).toBeInTheDocument();
  expect(
    screen.getByRole('heading', { level: 1, name: 'Địa điểm' }),
  ).toHaveFocus();
  expect(screen.getByText('Đã ẩn địa điểm.')).toHaveAttribute('role', 'status');
});

test('while a hide runs its buttons stay focusable but do nothing', async () => {
  vi.mocked(listAdminPlaces).mockResolvedValue(
    paged([place('p1', 'Cà phê Mây')]),
  );
  vi.mocked(hidePlace).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/places');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Ẩn' }));
  const dialog = within(item).getByRole('alertdialog');
  const confirm = within(dialog).getByRole('button', { name: 'Ẩn' });
  const cancel = within(dialog).getByRole('button', { name: 'Thôi' });
  await user.click(confirm);
  await user.click(confirm);

  expect(hidePlace).toHaveBeenCalledTimes(1);
  for (const button of [confirm, cancel]) {
    expect(button).toHaveAttribute('aria-disabled', 'true');
    expect(button).not.toBeDisabled();
  }
  await user.keyboard('{Escape}');
  await user.click(cancel);
  expect(within(item).getByRole('alertdialog')).toBeInTheDocument();
});

test('while an unhide runs the button does nothing', async () => {
  vi.mocked(listAdminPlaces).mockResolvedValue(
    paged([place('p1', 'Cà phê Mây', { hidden: true })]),
  );
  vi.mocked(unhidePlace).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/places');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  const show = within(item).getByRole('button', { name: 'Hiện' });
  await user.click(show);
  await user.click(show);
  expect(unhidePlace).toHaveBeenCalledTimes(1);
  expect(show).toHaveAttribute('aria-disabled', 'true');
});

test('a hide that fails keeps the question open with an alert', async () => {
  vi.mocked(listAdminPlaces).mockResolvedValue(
    paged([place('p1', 'Cà phê Mây')]),
  );
  vi.mocked(hidePlace).mockRejectedValue(
    new ApiError(500, 'internal_error', 'boom'),
  );
  renderApp('/admin/places');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Ẩn' }));
  const dialog = within(item).getByRole('alertdialog');
  await user.click(within(dialog).getByRole('button', { name: 'Ẩn' }));
  expect(await within(dialog).findByRole('alert')).toHaveTextContent(
    'Đã có lỗi, bạn thử lại sau nhé.',
  );
  expect(within(item).queryByText('Đã ẩn')).not.toBeInTheDocument();
});

test('a hide answered 404 closes the question and reloads the list', async () => {
  vi.mocked(listAdminPlaces).mockResolvedValue(
    paged([place('p1', 'Cà phê Mây')]),
  );
  vi.mocked(hidePlace).mockRejectedValue(
    new ApiError(404, 'not_found', 'gone'),
  );
  renderApp('/admin/places');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Ẩn' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Ẩn' }),
  );
  await waitFor(() => {
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  });
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  await waitFor(() => {
    expect(listAdminPlaces).toHaveBeenCalledTimes(2);
  });
});

test('rows of the previous page cannot be acted on while the next page loads', async () => {
  vi.mocked(listAdminPlaces).mockImplementation((params = {}) =>
    params.page === 2
      ? new Promise(() => {})
      : Promise.resolve(paged([place('p1', 'Cà phê Mây')], 1, 120)),
  );
  renderApp('/admin/places');
  const user = userEvent.setup();
  await findList();
  await user.click(screen.getByRole('button', { name: 'Trang sau' }));
  const list = await findList();
  await waitFor(() => {
    expect(list).toHaveAttribute('aria-busy', 'true');
  });
  const hide = within(list).getByRole('button', { name: 'Ẩn' });
  expect(hide).toHaveAttribute('aria-disabled', 'true');
  await user.click(hide);
  expect(within(list).queryByRole('alertdialog')).not.toBeInTheDocument();
});

test('a hide that answers late does not stop another place from loading', async () => {
  const [first, second] = [place('p1', 'Chỗ một'), place('p2', 'Chỗ hai')];
  let answerHide: (saved: AdminPlaceDto) => void = () => {};
  let answerSecond: (current: AdminPlaceDto) => void = () => {};
  vi.mocked(apiFetch).mockResolvedValue(['Quận 1']);
  vi.mocked(listAdminPlaces).mockResolvedValue(paged([first, second]));
  vi.mocked(hidePlace).mockReturnValue(
    new Promise((resolve) => {
      answerHide = resolve;
    }),
  );
  vi.mocked(getAdminPlace).mockReturnValue(
    new Promise((resolve) => {
      answerSecond = resolve;
    }),
  );
  renderApp('/admin/places');
  const user = userEvent.setup();
  const [item, other] = within(await findList()).getAllByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Ẩn' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Ẩn' }),
  );
  await user.click(within(other).getByRole('link', { name: 'Sửa' }));
  await waitFor(() => {
    expect(getAdminPlace).toHaveBeenCalledWith('p2');
  });

  answerHide({ ...first, hidden: true });
  // Let the cache update of the hidden place run first.
  await new Promise((resolve) => setTimeout(resolve, 50));
  answerSecond(second);
  expect(await screen.findByLabelText('Tên')).toHaveValue('Chỗ hai');
});
