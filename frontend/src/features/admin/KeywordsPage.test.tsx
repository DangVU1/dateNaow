import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { KeywordDto, Paged } from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import { renderApp } from '../../test/renderApp';
import {
  createKeyword,
  deleteKeyword,
  listKeywords,
  updateKeyword,
} from './api';

// Only the requests are faked; the query keys stay real.
vi.mock('./api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./api')>()),
  listKeywords: vi.fn(),
  createKeyword: vi.fn(),
  updateKeyword: vi.fn(),
  deleteKeyword: vi.fn(),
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

function keyword(
  id: string,
  phrase: string,
  overrides: Partial<KeywordDto> = {},
): KeywordDto {
  return {
    id,
    kind: 'context',
    phrase,
    gift_name: null,
    tags: [],
    replacement: null,
    ...overrides,
  };
}

function paged(
  items: KeywordDto[],
  page = 1,
  total = items.length,
  per_page = 50,
): Paged<KeywordDto> {
  return { items, page, per_page, total };
}

async function findList() {
  return screen.findByRole('list', { name: 'Danh sách từ khóa' });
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

test('shows each keyword with its kind, gift name, tags and replacement', async () => {
  vi.mocked(listKeywords).mockResolvedValue(
    paged([
      keyword('k1', 'nến thơm', {
        kind: 'gift',
        gift_name: 'Nến thơm',
        tags: ['thư giãn', 'mùi hương'],
      }),
      keyword('k2', 'ko', { kind: 'alias', replacement: 'không' }),
    ]),
  );
  renderApp('/admin/keywords');

  const list = await findList();
  const [gift, alias] = within(list).getAllByRole('listitem');
  expect(within(gift).getByText('nến thơm')).toBeInTheDocument();
  expect(within(gift).getByText('Món quà')).toBeInTheDocument();
  expect(within(gift).getByText('Nến thơm')).toBeInTheDocument();
  expect(within(gift).getByText('thư giãn, mùi hương')).toBeInTheDocument();
  expect(within(alias).getByText('Teencode')).toBeInTheDocument();
  expect(within(alias).getByText('không')).toBeInTheDocument();
  expect(within(alias).queryByText('Tên món')).not.toBeInTheDocument();
  expect(listKeywords).toHaveBeenCalledWith({ page: 1 });
});

test('creating a keyword refreshes the list', async () => {
  const created = keyword('k1', 'nến thơm', {
    kind: 'gift',
    gift_name: 'Nến thơm',
  });
  vi.mocked(listKeywords)
    .mockResolvedValueOnce(paged([]))
    .mockResolvedValue(paged([created]));
  vi.mocked(createKeyword).mockResolvedValue(created);
  renderApp('/admin/keywords');
  const user = userEvent.setup();

  expect(await screen.findByText('Chưa có từ khóa nào.')).toBeInTheDocument();
  const add = screen.getByRole('button', { name: 'Thêm từ khóa' });
  await user.click(add);
  const form = screen.getByRole('form', { name: 'Thêm từ khóa' });
  expect(within(form).getByRole('combobox', { name: 'Nhóm' })).toHaveFocus();
  await user.type(
    within(form).getByRole('textbox', { name: 'Cụm từ' }),
    'nến thơm',
  );
  await user.type(
    within(form).getByRole('textbox', { name: 'Tên món' }),
    'Nến thơm',
  );
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));

  const list = await findList();
  expect(within(list).getByText('nến thơm')).toBeInTheDocument();
  expect(listKeywords).toHaveBeenCalledTimes(2);
  expect(
    screen.queryByRole('form', { name: 'Thêm từ khóa' }),
  ).not.toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Thêm từ khóa' })).toHaveFocus();
  expect(screen.getByText('Đã thêm từ khóa.')).toHaveAttribute(
    'role',
    'status',
  );
});

test('Thôi closes the add form and returns focus', async () => {
  vi.mocked(listKeywords).mockResolvedValue(paged([]));
  renderApp('/admin/keywords');
  const user = userEvent.setup();
  await user.click(await screen.findByRole('button', { name: 'Thêm từ khóa' }));
  await user.click(screen.getByRole('button', { name: 'Thôi' }));
  expect(
    screen.queryByRole('form', { name: 'Thêm từ khóa' }),
  ).not.toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Thêm từ khóa' })).toHaveFocus();
  expect(createKeyword).not.toHaveBeenCalled();
});

test('filtering by kind sends the kind parameter', async () => {
  vi.mocked(listKeywords).mockResolvedValue(
    paged([keyword('k1', 'a')], 1, 120),
  );
  renderApp('/admin/keywords');
  const user = userEvent.setup();
  await findList();
  await user.click(screen.getByRole('button', { name: 'Trang sau' }));
  await waitFor(() => {
    expect(listKeywords).toHaveBeenLastCalledWith({ page: 2 });
  });

  const filter = screen.getByRole('combobox', { name: 'Lọc theo nhóm' });
  expect(
    within(filter)
      .getAllByRole('option')
      .map((o) => o.textContent),
  ).toEqual([
    'Tất cả',
    'Món quà',
    'Ngữ cảnh',
    'Mức độ muốn',
    'Phủ định',
    'Từ bỏ qua',
    'Teencode',
  ]);
  await user.selectOptions(filter, 'Món quà');
  // A new filter starts again from page 1.
  await waitFor(() => {
    expect(listKeywords).toHaveBeenLastCalledWith({ kind: 'gift', page: 1 });
  });
  await user.selectOptions(filter, 'Tất cả');
  await waitFor(() => {
    expect(listKeywords).toHaveBeenLastCalledWith({ page: 1 });
  });
});

test('search sends q only on submit and resets the page', async () => {
  vi.mocked(listKeywords).mockResolvedValue(
    paged([keyword('k1', 'a')], 1, 120),
  );
  renderApp('/admin/keywords');
  const user = userEvent.setup();
  await findList();
  await user.click(screen.getByRole('button', { name: 'Trang sau' }));
  await waitFor(() => {
    expect(listKeywords).toHaveBeenLastCalledWith({ page: 2 });
  });
  const calls = vi.mocked(listKeywords).mock.calls.length;

  const search = screen.getByRole('searchbox', { name: 'Tìm cụm từ' });
  await user.type(search, 'nến');
  // Typing alone sends nothing.
  expect(listKeywords).toHaveBeenCalledTimes(calls);
  await user.keyboard('{Enter}');
  await waitFor(() => {
    expect(listKeywords).toHaveBeenLastCalledWith({ q: 'nến', page: 1 });
  });
  expect(search).toHaveFocus();
  // The server counts characters itself, so the box has no maxLength.
  expect(search).not.toHaveAttribute('maxLength');
});

test('a search the server finds too long shows a message on the box', async () => {
  vi.mocked(listKeywords).mockImplementation((params = {}) =>
    params.q === undefined
      ? Promise.resolve(paged([keyword('k1', 'đi biển')]))
      : Promise.reject(
          new ApiError(422, 'validation_error', 'invalid', {
            fields: { q: ['too_long'] },
          }),
        ),
  );
  renderApp('/admin/keywords');
  const user = userEvent.setup();
  await findList();
  const search = screen.getByRole('searchbox', { name: 'Tìm cụm từ' });
  await user.type(search, `${'a'.repeat(61)}{Enter}`);

  await waitFor(() => {
    expect(search).toHaveAccessibleDescription('Cụm tìm dài tối đa 60 ký tự.');
  });
  // One request: a 4xx is not retried.
  expect(
    vi.mocked(listKeywords).mock.calls.filter(([p]) => p?.q !== undefined),
  ).toHaveLength(1);
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  expect(screen.queryByRole('list')).not.toBeInTheDocument();
});

test('paginates with Trang trước and Trang sau', async () => {
  vi.mocked(listKeywords).mockImplementation((params = {}) =>
    Promise.resolve(
      paged(
        [keyword(`k${String(params.page)}`, `cụm ${String(params.page)}`)],
        params.page ?? 1,
        120,
      ),
    ),
  );
  renderApp('/admin/keywords');
  const user = userEvent.setup();
  await findList();
  const prev = screen.getByRole('button', { name: 'Trang trước' });
  const next = screen.getByRole('button', { name: 'Trang sau' });
  expect(screen.getByText('Trang 1 / 3')).toHaveAttribute(
    'aria-live',
    'polite',
  );
  expect(prev).toHaveAttribute('aria-disabled', 'true');
  await user.click(prev);
  expect(listKeywords).toHaveBeenCalledTimes(1);

  await user.click(next);
  expect(await screen.findByText('cụm 2')).toBeInTheDocument();
  await user.click(next);
  expect(await screen.findByText('cụm 3')).toBeInTheDocument();
  expect(screen.getByText('Trang 3 / 3')).toBeInTheDocument();
  expect(next).toHaveAttribute('aria-disabled', 'true');
  expect(next).toHaveFocus();
  await user.click(next);
  expect(listKeywords).toHaveBeenCalledTimes(3);
  await user.click(prev);
  expect(await screen.findByText('cụm 2')).toBeInTheDocument();
});

test('deletes a keyword after confirming', async () => {
  vi.mocked(listKeywords)
    .mockResolvedValueOnce(
      paged([keyword('k1', 'đi biển'), keyword('k2', 'xem phim')]),
    )
    .mockResolvedValue(paged([keyword('k2', 'xem phim')]));
  vi.mocked(deleteKeyword).mockResolvedValue(undefined);
  renderApp('/admin/keywords');
  const user = userEvent.setup();

  const first = within(await findList()).getAllByRole('listitem')[0];
  await user.click(within(first).getByRole('button', { name: 'Xóa' }));
  const dialog = within(first).getByRole('alertdialog', {
    name: 'Xóa từ khóa này?',
  });
  expect(dialog).toHaveAccessibleDescription('đi biển');
  expect(within(dialog).getByRole('button', { name: 'Thôi' })).toHaveFocus();
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(within(first).getByRole('button', { name: 'Xóa' })).toHaveFocus();

  await user.click(within(first).getByRole('button', { name: 'Xóa' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', {
      name: 'Xóa',
    }),
  );
  expect(deleteKeyword).toHaveBeenCalledWith('k1');
  await waitFor(() => {
    expect(screen.queryByText('đi biển')).not.toBeInTheDocument();
  });
  expect(screen.getByRole('button', { name: 'Thêm từ khóa' })).toHaveFocus();
  await waitFor(() => {
    expect(listKeywords).toHaveBeenCalledTimes(2);
  });
});

test('a delete that already happened elsewhere still removes the row', async () => {
  vi.mocked(listKeywords)
    .mockResolvedValueOnce(paged([keyword('k1', 'đi biển')]))
    .mockResolvedValue(paged([]));
  vi.mocked(deleteKeyword).mockRejectedValue(
    new ApiError(404, 'not_found', 'gone'),
  );
  renderApp('/admin/keywords');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Xóa' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', {
      name: 'Xóa',
    }),
  );
  expect(await screen.findByText('Chưa có từ khóa nào.')).toBeInTheDocument();
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
});

test('a delete that empties the last page steps back a page', async () => {
  // 51 keywords, 50 per page; after the delete, 50.
  vi.mocked(listKeywords).mockImplementation((params = {}) => {
    const total = vi.mocked(deleteKeyword).mock.calls.length > 0 ? 50 : 51;
    return Promise.resolve(
      params.page === 2
        ? paged(total === 51 ? [keyword('k51', 'cụm cuối')] : [], 2, total)
        : paged([keyword('k1', 'cụm đầu')], 1, total),
    );
  });
  vi.mocked(deleteKeyword).mockResolvedValue(undefined);
  renderApp('/admin/keywords');
  const user = userEvent.setup();
  await findList();
  await user.click(screen.getByRole('button', { name: 'Trang sau' }));
  // The page 1 list stays on screen until page 2 arrives.
  expect(await screen.findByText('cụm cuối')).toBeInTheDocument();
  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Xóa' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', {
      name: 'Xóa',
    }),
  );
  expect(await screen.findByText('cụm đầu')).toBeInTheDocument();
  expect(screen.getByText('Trang 1 / 1')).toBeInTheDocument();
});

test('edits a keyword with the same form', async () => {
  const before = keyword('k1', 'ko', { kind: 'alias', replacement: 'khong' });
  const after = { ...before, replacement: 'không' };
  vi.mocked(listKeywords)
    .mockResolvedValueOnce(paged([before]))
    .mockResolvedValue(paged([after]));
  vi.mocked(updateKeyword).mockResolvedValue(after);
  renderApp('/admin/keywords');
  const user = userEvent.setup();

  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Sửa' }));
  const form = within(item).getByRole('form', { name: 'Sửa từ khóa' });
  expect(within(form).getByRole('combobox', { name: 'Nhóm' })).toHaveFocus();
  const replacement = within(form).getByRole('textbox', { name: 'Thay bằng' });
  await user.clear(replacement);
  await user.type(replacement, 'không{Enter}');
  expect(updateKeyword).toHaveBeenCalledWith('k1', {
    kind: 'alias',
    phrase: 'ko',
    gift_name: null,
    tags: null,
    replacement: 'không',
  });
  expect(await within(item).findByText('không')).toBeInTheDocument();
  expect(within(item).queryByRole('form')).not.toBeInTheDocument();
  expect(within(item).getByRole('button', { name: 'Sửa' })).toHaveFocus();
});

test('editing a keyword deleted elsewhere removes it and says so', async () => {
  vi.mocked(listKeywords)
    .mockResolvedValueOnce(paged([keyword('k1', 'đi biển')]))
    .mockResolvedValue(paged([]));
  vi.mocked(updateKeyword).mockRejectedValue(
    new ApiError(404, 'not_found', 'gone'),
  );
  renderApp('/admin/keywords');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Sửa' }));
  await user.click(within(item).getByRole('button', { name: 'Lưu' }));

  const announced = await screen.findByText('Từ khóa này đã bị xóa.');
  expect(announced).toHaveAttribute('role', 'status');
  expect(screen.queryByText('đi biển')).not.toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Thêm từ khóa' })).toHaveFocus();
});

test('rows of the previous page cannot be acted on while the next page loads', async () => {
  vi.mocked(listKeywords).mockImplementation((params = {}) =>
    params.page === 2
      ? new Promise(() => {})
      : Promise.resolve(paged([keyword('k1', 'đi biển')], 1, 120)),
  );
  renderApp('/admin/keywords');
  const user = userEvent.setup();
  await findList();
  await user.click(screen.getByRole('button', { name: 'Trang sau' }));

  const list = await findList();
  await waitFor(() => {
    expect(list).toHaveAttribute('aria-busy', 'true');
  });
  const item = within(list).getByRole('listitem');
  const edit = within(item).getByRole('button', { name: 'Sửa' });
  const del = within(item).getByRole('button', { name: 'Xóa' });
  expect(edit).toHaveAttribute('aria-disabled', 'true');
  expect(del).toHaveAttribute('aria-disabled', 'true');
  expect(del).not.toBeDisabled();
  await user.click(edit);
  await user.click(del);
  expect(within(item).queryByRole('form')).not.toBeInTheDocument();
  expect(within(item).queryByRole('alertdialog')).not.toBeInTheDocument();
});

test('while a delete runs its buttons stay focusable but do nothing', async () => {
  vi.mocked(listKeywords).mockResolvedValue(paged([keyword('k1', 'đi biển')]));
  vi.mocked(deleteKeyword).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/keywords');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Xóa' }));
  const dialog = within(item).getByRole('alertdialog');
  const confirm = within(dialog).getByRole('button', { name: 'Xóa' });
  const cancel = within(dialog).getByRole('button', { name: 'Thôi' });
  await user.click(confirm);
  await user.click(confirm);

  expect(deleteKeyword).toHaveBeenCalledTimes(1);
  for (const button of [confirm, cancel]) {
    expect(button).toHaveAttribute('aria-disabled', 'true');
    expect(button).not.toBeDisabled();
  }
  expect(confirm).toHaveFocus();
  await user.keyboard('{Escape}');
  await user.click(cancel);
  expect(within(item).getByRole('alertdialog')).toBeInTheDocument();
  expect(cancel).toHaveFocus();
});

test('a delete that fails keeps the question open with an alert', async () => {
  vi.mocked(listKeywords).mockResolvedValue(paged([keyword('k1', 'đi biển')]));
  vi.mocked(deleteKeyword).mockRejectedValue(
    new ApiError(500, 'internal_error', 'boom'),
  );
  renderApp('/admin/keywords');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Xóa' }));
  const dialog = within(item).getByRole('alertdialog');
  await user.click(within(dialog).getByRole('button', { name: 'Xóa' }));

  expect(await within(dialog).findByRole('alert')).toHaveTextContent(
    'Đã có lỗi, bạn thử lại sau nhé.',
  );
  expect(within(item).getByRole('alertdialog')).toBeInTheDocument();
  expect(screen.getByText('đi biển')).toBeInTheDocument();
});
