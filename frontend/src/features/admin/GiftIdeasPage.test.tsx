import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { AdminGiftIdeaDto, Paged } from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import { renderApp } from '../../test/renderApp';
import {
  getAdminGiftIdea,
  hideGiftIdea,
  listAdminGiftIdeas,
  listGiftTypes,
  unhideGiftIdea,
} from './giftIdeasApi';

// Only the requests are faked; the query keys stay real.
vi.mock('./giftIdeasApi', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./giftIdeasApi')>()),
  listAdminGiftIdeas: vi.fn(),
  getAdminGiftIdea: vi.fn(),
  listGiftTypes: vi.fn(),
  hideGiftIdea: vi.fn(),
  unhideGiftIdea: vi.fn(),
}));

vi.mock('../auth/api', () => ({
  login: vi.fn(),
  register: vi.fn(),
  logout: vi.fn(),
}));

vi.mock('../../shared/api/client', () => ({
  refreshAccessToken: vi.fn(),
  onSessionExpired: vi.fn(() => () => {}),
  waitForPendingRefresh: vi.fn(() => Promise.resolve()),
}));

function idea(
  id: string,
  name: string,
  overrides: Partial<AdminGiftIdeaDto> = {},
): AdminGiftIdeaDto {
  return {
    id,
    name,
    gift_type: 'Nến thơm',
    price_min_vnd: 200000,
    price_max_vnd: 400000,
    tags: [],
    occasions: [],
    hidden: false,
    ...overrides,
  };
}

function paged(
  items: AdminGiftIdeaDto[],
  page = 1,
  total = items.length,
): Paged<AdminGiftIdeaDto> {
  return { items, page, per_page: 50, total };
}

async function findList() {
  return screen.findByRole('list', { name: 'Danh sách ý tưởng quà' });
}

/** The `<dd>` next to the `<dt>` with this text. */
function fact(card: HTMLElement, term: string) {
  return within(card).getByText(term, { selector: 'dt' }).nextElementSibling;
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

test('shows each idea as a card with type, price, tags, occasions and state', async () => {
  vi.mocked(listAdminGiftIdeas).mockResolvedValue(
    paged([
      idea('g1', 'Hộp nến thơm handmade', {
        tags: ['thư giãn', 'handmade'],
        occasions: ['womens_day', 'valentine', 'birthday'],
      }),
      idea('g2', 'Vé xem phim', {
        gift_type: null,
        price_min_vnd: 300000,
        price_max_vnd: 300000,
        hidden: true,
      }),
    ]),
  );
  renderApp('/admin/gift-ideas');

  const [first, second] = within(await findList()).getAllByRole('listitem');
  expect(within(first).getByText('Hộp nến thơm handmade')).toBeInTheDocument();
  expect(fact(first, 'Loại quà')).toHaveTextContent(/^Nến thơm$/);
  expect(fact(first, 'Giá')).toHaveTextContent(/^200k-400k$/);
  expect(fact(first, 'Thẻ')).toHaveTextContent(/^thư giãn, handmade$/);
  expect(fact(first, 'Dịp phù hợp')).toHaveTextContent(
    /^Ngày 8\/3, Valentine, sinh nhật người ấy$/,
  );
  expect(within(first).queryByText('Đã ẩn')).not.toBeInTheDocument();
  expect(within(first).getByRole('button', { name: 'Ẩn' })).toBeInTheDocument();
  expect(within(first).getByRole('link', { name: 'Sửa' })).toHaveAttribute(
    'href',
    '/admin/gift-ideas/g1',
  );

  expect(within(second).getByText('Đã ẩn')).toBeInTheDocument();
  expect(fact(second, 'Loại quà')).toHaveTextContent(/^Không gắn loại$/);
  expect(fact(second, 'Giá')).toHaveTextContent(/^300k$/);
  expect(fact(second, 'Thẻ')).toHaveTextContent(/^Chưa có$/);
  expect(fact(second, 'Dịp phù hợp')).toHaveTextContent(/^Chưa có$/);
  expect(
    within(second).getByRole('button', { name: 'Hiện' }),
  ).toBeInTheDocument();

  expect(
    screen.getByRole('link', { name: 'Thêm ý tưởng quà' }),
  ).toHaveAttribute('href', '/admin/gift-ideas/new');
  expect(
    screen.getByRole('link', { name: 'Về trang quản trị' }),
  ).toHaveAttribute('href', '/admin');
  expect(listAdminGiftIdeas).toHaveBeenCalledWith({ page: 1 });
});

test('the filter maps to the hidden parameter and resets the page', async () => {
  vi.mocked(listAdminGiftIdeas).mockResolvedValue(
    paged([idea('g1', 'Hộp nến')], 1, 120),
  );
  renderApp('/admin/gift-ideas');
  const user = userEvent.setup();
  await findList();
  await user.click(screen.getByRole('button', { name: 'Trang sau' }));
  await waitFor(() => {
    expect(listAdminGiftIdeas).toHaveBeenLastCalledWith({ page: 2 });
  });

  const filter = screen.getByRole('combobox', { name: 'Trạng thái' });
  expect(
    within(filter)
      .getAllByRole('option')
      .map((o) => o.textContent),
  ).toEqual(['Đang hiện', 'Đã ẩn', 'Tất cả']);
  expect(filter).toHaveValue('all');
  await user.selectOptions(filter, 'Đang hiện');
  await waitFor(() => {
    expect(listAdminGiftIdeas).toHaveBeenLastCalledWith({
      hidden: false,
      page: 1,
    });
  });
  await user.selectOptions(filter, 'Đã ẩn');
  await waitFor(() => {
    expect(listAdminGiftIdeas).toHaveBeenLastCalledWith({
      hidden: true,
      page: 1,
    });
  });
  await user.selectOptions(filter, 'Tất cả');
  await waitFor(() => {
    expect(listAdminGiftIdeas).toHaveBeenLastCalledWith({ page: 1 });
  });
});

test('search sends q only on submit', async () => {
  vi.mocked(listAdminGiftIdeas).mockResolvedValue(
    paged([idea('g1', 'Hộp nến')]),
  );
  renderApp('/admin/gift-ideas');
  const user = userEvent.setup();
  await findList();
  const calls = vi.mocked(listAdminGiftIdeas).mock.calls.length;
  const search = screen.getByRole('searchbox', { name: 'Tìm ý tưởng quà' });
  await user.type(search, 'nen');
  expect(listAdminGiftIdeas).toHaveBeenCalledTimes(calls);
  await user.keyboard('{Enter}');
  await waitFor(() => {
    expect(listAdminGiftIdeas).toHaveBeenLastCalledWith({ q: 'nen', page: 1 });
  });
});

test.each([
  ['too_long', 'Cụm tìm dài tối đa 60 ký tự.'],
  // Only punctuation: nothing is left to search for.
  ['invalid', 'Giá trị chưa hợp lệ.'],
])('a search answered %s shows a message on the box', async (code, message) => {
  vi.mocked(listAdminGiftIdeas).mockImplementation((params = {}) =>
    params.q === undefined
      ? Promise.resolve(paged([idea('g1', 'Hộp nến')]))
      : Promise.reject(
          new ApiError(422, 'validation_error', 'invalid', {
            fields: { q: [code] },
          }),
        ),
  );
  renderApp('/admin/gift-ideas');
  const user = userEvent.setup();
  await findList();
  const search = screen.getByRole('searchbox', { name: 'Tìm ý tưởng quà' });
  await user.type(search, '%%{Enter}');
  await waitFor(() => {
    expect(search).toHaveAccessibleDescription(message);
  });
  expect(screen.queryByRole('list')).not.toBeInTheDocument();
});

test('shows a message when there is no idea yet', async () => {
  vi.mocked(listAdminGiftIdeas).mockResolvedValue(paged([]));
  renderApp('/admin/gift-ideas');
  expect(
    await screen.findByText('Chưa có ý tưởng quà nào.'),
  ).toBeInTheDocument();
});

test('a list that cannot load shows an alert', async () => {
  vi.mocked(listAdminGiftIdeas).mockRejectedValue(
    new ApiError(403, 'forbidden', 'no'),
  );
  renderApp('/admin/gift-ideas');
  expect(await screen.findByRole('alert')).toBeInTheDocument();
});

test('hide asks for confirmation and updates the card', async () => {
  const visible = idea('g1', 'Hộp nến');
  const hidden = { ...visible, hidden: true };
  vi.mocked(listAdminGiftIdeas)
    .mockResolvedValueOnce(paged([visible]))
    // The refetch never answers: the card can only change through the cache.
    .mockReturnValue(new Promise(() => {}));
  vi.mocked(hideGiftIdea).mockResolvedValue(hidden);
  renderApp('/admin/gift-ideas');
  const user = userEvent.setup();

  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Ẩn' }));
  const dialog = within(item).getByRole('alertdialog', {
    name: 'Ẩn ý tưởng quà này?',
  });
  expect(dialog).toHaveAccessibleDescription('Hộp nến');
  expect(
    within(dialog).getByText('Mèo sẽ không gợi ý món này nữa.'),
  ).toBeInTheDocument();
  expect(within(dialog).getByRole('button', { name: 'Thôi' })).toHaveFocus();
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(within(item).getByRole('button', { name: 'Ẩn' })).toHaveFocus();
  expect(hideGiftIdea).not.toHaveBeenCalled();

  await user.click(within(item).getByRole('button', { name: 'Ẩn' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Ẩn' }),
  );
  expect(hideGiftIdea).toHaveBeenCalledWith('g1');
  expect(await within(item).findByText('Đã ẩn')).toBeInTheDocument();
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(within(item).getByRole('button', { name: 'Hiện' })).toHaveFocus();
  await waitFor(() => {
    expect(listAdminGiftIdeas).toHaveBeenCalledTimes(2);
  });
});

test('unhide needs no confirmation', async () => {
  const hidden = idea('g1', 'Hộp nến', { hidden: true });
  vi.mocked(listAdminGiftIdeas)
    .mockResolvedValueOnce(paged([hidden]))
    .mockReturnValue(new Promise(() => {}));
  vi.mocked(unhideGiftIdea).mockResolvedValue({ ...hidden, hidden: false });
  renderApp('/admin/gift-ideas');
  const user = userEvent.setup();

  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Hiện' }));
  expect(unhideGiftIdea).toHaveBeenCalledWith('g1');
  await waitFor(() => {
    expect(within(item).queryByText('Đã ẩn')).not.toBeInTheDocument();
  });
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(within(item).getByRole('button', { name: 'Ẩn' })).toHaveFocus();
});

test('hiding the last card of a filtered page steps back and keeps focus on the page', async () => {
  // "Đang hiện": 51 visible ideas, 50 per page; page 2 holds one.
  const last = idea('g51', 'Món cuối');
  vi.mocked(listAdminGiftIdeas).mockImplementation((params = {}) => {
    if (params.hidden !== false) {
      return Promise.resolve(paged([idea('g0', 'Món đầu')], 1, 51));
    }
    if (vi.mocked(hideGiftIdea).mock.calls.length > 0) {
      return params.page === 1
        ? Promise.resolve(paged([idea('g1', 'Món đầu')], 1, 50))
        : new Promise(() => {});
    }
    return Promise.resolve(
      params.page === 2
        ? paged([last], 2, 51)
        : paged([idea('g1', 'Món đầu')], 1, 51),
    );
  });
  vi.mocked(hideGiftIdea).mockResolvedValue({ ...last, hidden: true });
  renderApp('/admin/gift-ideas');
  const user = userEvent.setup();
  await findList();
  await user.selectOptions(
    screen.getByRole('combobox', { name: 'Trạng thái' }),
    'Đang hiện',
  );
  await user.click(screen.getByRole('button', { name: 'Trang sau' }));
  expect(await screen.findByText('Món cuối')).toBeInTheDocument();

  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Ẩn' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Ẩn' }),
  );

  expect(await screen.findByText('Món đầu')).toBeInTheDocument();
  expect(screen.queryByText('Món cuối')).not.toBeInTheDocument();
  expect(screen.getByText('Trang 1 / 1')).toBeInTheDocument();
  expect(
    screen.getByRole('heading', { level: 1, name: 'Kho quà' }),
  ).toHaveFocus();
  expect(screen.getByText('Đã ẩn ý tưởng quà.')).toHaveAttribute(
    'role',
    'status',
  );
});

test('a card hidden on a filtered page leaves it before the refetch answers', async () => {
  const [first, second] = [idea('g1', 'Món một'), idea('g2', 'Món hai')];
  vi.mocked(listAdminGiftIdeas).mockImplementation(() =>
    // The refetch never answers: the card can only leave through the cache.
    vi.mocked(hideGiftIdea).mock.calls.length > 0
      ? new Promise(() => {})
      : Promise.resolve(paged([first, second])),
  );
  vi.mocked(hideGiftIdea).mockResolvedValue({ ...first, hidden: true });
  renderApp('/admin/gift-ideas');
  const user = userEvent.setup();
  await findList();
  await user.selectOptions(
    screen.getByRole('combobox', { name: 'Trạng thái' }),
    'Đang hiện',
  );
  await waitFor(() => {
    expect(
      screen.getByRole('list', { name: 'Danh sách ý tưởng quà' }),
    ).toHaveAttribute('aria-busy', 'false');
  });

  const [item] = within(await findList()).getAllByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Ẩn' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Ẩn' }),
  );

  await waitFor(() => {
    expect(screen.queryByText('Món một')).not.toBeInTheDocument();
  });
  expect(screen.getByText('Món hai')).toBeInTheDocument();
  expect(
    screen.getByRole('heading', { level: 1, name: 'Kho quà' }),
  ).toHaveFocus();
});

test('while a hide runs its buttons stay focusable but do nothing', async () => {
  vi.mocked(listAdminGiftIdeas).mockResolvedValue(
    paged([idea('g1', 'Hộp nến')]),
  );
  vi.mocked(hideGiftIdea).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/gift-ideas');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Ẩn' }));
  const dialog = within(item).getByRole('alertdialog');
  const confirm = within(dialog).getByRole('button', { name: 'Ẩn' });
  const cancel = within(dialog).getByRole('button', { name: 'Thôi' });
  await user.click(confirm);
  await user.click(confirm);

  expect(hideGiftIdea).toHaveBeenCalledTimes(1);
  for (const button of [confirm, cancel]) {
    expect(button).toHaveAttribute('aria-disabled', 'true');
    expect(button).not.toBeDisabled();
  }
  await user.keyboard('{Escape}');
  await user.click(cancel);
  expect(within(item).getByRole('alertdialog')).toBeInTheDocument();
});

test('while an unhide runs the button does nothing', async () => {
  vi.mocked(listAdminGiftIdeas).mockResolvedValue(
    paged([idea('g1', 'Hộp nến', { hidden: true })]),
  );
  vi.mocked(unhideGiftIdea).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/gift-ideas');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  const show = within(item).getByRole('button', { name: 'Hiện' });
  await user.click(show);
  await user.click(show);
  expect(unhideGiftIdea).toHaveBeenCalledTimes(1);
  expect(show).toHaveAttribute('aria-disabled', 'true');
});

test('a hide that fails keeps the question open with an alert', async () => {
  vi.mocked(listAdminGiftIdeas).mockResolvedValue(
    paged([idea('g1', 'Hộp nến')]),
  );
  vi.mocked(hideGiftIdea).mockRejectedValue(
    new ApiError(500, 'internal_error', 'boom'),
  );
  renderApp('/admin/gift-ideas');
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
  vi.mocked(listAdminGiftIdeas).mockResolvedValue(
    paged([idea('g1', 'Hộp nến')]),
  );
  vi.mocked(hideGiftIdea).mockRejectedValue(
    new ApiError(404, 'not_found', 'gone'),
  );
  renderApp('/admin/gift-ideas');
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
    expect(listAdminGiftIdeas).toHaveBeenCalledTimes(2);
  });
});

test('rows of the previous page cannot be acted on while the next page loads', async () => {
  vi.mocked(listAdminGiftIdeas).mockImplementation((params = {}) =>
    params.page === 2
      ? new Promise(() => {})
      : Promise.resolve(paged([idea('g1', 'Hộp nến')], 1, 120)),
  );
  renderApp('/admin/gift-ideas');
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

test('a hide that answers late does not stop another idea from loading', async () => {
  const [first, second] = [idea('g1', 'Món một'), idea('g2', 'Món hai')];
  let answerHide: (saved: AdminGiftIdeaDto) => void = () => {};
  let answerSecond: (current: AdminGiftIdeaDto) => void = () => {};
  vi.mocked(listAdminGiftIdeas).mockResolvedValue(paged([first, second]));
  vi.mocked(listGiftTypes).mockResolvedValue({ items: [] });
  vi.mocked(hideGiftIdea).mockReturnValue(
    new Promise((resolve) => {
      answerHide = resolve;
    }),
  );
  vi.mocked(getAdminGiftIdea).mockReturnValue(
    new Promise((resolve) => {
      answerSecond = resolve;
    }),
  );
  renderApp('/admin/gift-ideas');
  const user = userEvent.setup();
  const [item, other] = within(await findList()).getAllByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Ẩn' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Ẩn' }),
  );
  await user.click(within(other).getByRole('link', { name: 'Sửa' }));
  await waitFor(() => {
    expect(getAdminGiftIdea).toHaveBeenCalledWith('g2');
  });

  answerHide({ ...first, hidden: true });
  // Let the cache update of the hidden idea run first.
  await new Promise((resolve) => setTimeout(resolve, 50));
  answerSecond(second);
  expect(await screen.findByLabelText('Tên')).toHaveValue('Món hai');
});
