import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type {
  KeywordDto,
  Paged,
  UnrecognizedKeywordDto,
} from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import { renderApp } from '../../test/renderApp';
import { createKeyword, dismissUnrecognized, listUnrecognized } from './api';

vi.mock('./api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./api')>()),
  listKeywords: vi.fn(),
  createKeyword: vi.fn(),
  updateKeyword: vi.fn(),
  deleteKeyword: vi.fn(),
  listUnrecognized: vi.fn(),
  dismissUnrecognized: vi.fn(),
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

const DISMISS_NOTE = 'Cụm này có thể hiện lại nếu lại có 3 người viết.';

function phrase(
  id: string,
  text: string,
  user_count = 3,
): UnrecognizedKeywordDto {
  return { id, phrase: text, user_count };
}

function paged(
  items: UnrecognizedKeywordDto[],
  page = 1,
  total = items.length,
): Paged<UnrecognizedKeywordDto> {
  return { items, page, per_page: 50, total };
}

function stored(overrides: Partial<KeywordDto>): KeywordDto {
  return {
    id: 'k1',
    kind: 'stopword',
    phrase: 'x',
    gift_name: null,
    tags: [],
    replacement: null,
    ...overrides,
  };
}

async function findList() {
  return screen.findByRole('list', { name: 'Danh sách cụm chưa nhận ra' });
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

test('shows phrases with user counts and the explanation', async () => {
  vi.mocked(listUnrecognized).mockResolvedValue(
    paged([phrase('u1', 'nến sáp ong', 5)]),
  );
  renderApp('/admin/unrecognized-keywords');

  expect(
    await screen.findByText(
      'Các cụm từ người dùng hay viết mà từ điển chưa biết. Chỉ hiện cụm có từ 3 người trở lên, không kèm câu gốc.',
    ),
  ).toBeInTheDocument();
  const item = within(await findList()).getByRole('listitem');
  expect(within(item).getByText('nến sáp ong')).toBeInTheDocument();
  expect(within(item).getByText('5 người')).toBeInTheDocument();
  const dismiss = within(item).getByRole('button', { name: 'Bỏ qua' });
  expect(dismiss).toHaveAccessibleDescription(`nến sáp ong ${DISMISS_NOTE}`);
  expect(
    within(item).getByRole('button', { name: 'Thêm vào từ điển' }),
  ).toBeInTheDocument();
  expect(
    within(item).getByRole('button', { name: 'Không bao giờ hiện lại' }),
  ).toBeInTheDocument();
  expect(listUnrecognized).toHaveBeenCalledWith(1);
});

test('add to dictionary prefills the phrase', async () => {
  vi.mocked(listUnrecognized)
    .mockResolvedValueOnce(paged([phrase('u1', 'nến sáp ong')]))
    .mockResolvedValue(paged([]));
  vi.mocked(createKeyword).mockResolvedValue(
    stored({ kind: 'gift', phrase: 'nến sáp ong', gift_name: 'Nến sáp ong' }),
  );
  renderApp('/admin/unrecognized-keywords');
  const user = userEvent.setup();

  const item = within(await findList()).getByRole('listitem');
  await user.click(
    within(item).getByRole('button', { name: 'Thêm vào từ điển' }),
  );
  const form = within(item).getByRole('form', { name: 'Thêm vào từ điển' });
  expect(within(form).getByRole('textbox', { name: 'Cụm từ' })).toHaveValue(
    'nến sáp ong',
  );
  expect(within(form).getByRole('combobox', { name: 'Nhóm' })).toHaveFocus();
  await user.type(
    within(form).getByRole('textbox', { name: 'Tên món' }),
    'Nến sáp ong',
  );
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));

  expect(createKeyword).toHaveBeenCalledWith({
    kind: 'gift',
    phrase: 'nến sáp ong',
    gift_name: 'Nến sáp ong',
    tags: [],
    replacement: null,
  });
  // The backend drops the phrase from the list; the page refetches.
  expect(await screen.findByText('Chưa có cụm nào.')).toBeInTheDocument();
  expect(listUnrecognized).toHaveBeenCalledTimes(2);
  expect(screen.getByText('Đã thêm vào từ điển.')).toHaveAttribute(
    'role',
    'status',
  );
  expect(
    screen.getByRole('heading', { level: 1, name: 'Từ khóa chưa nhận ra' }),
  ).toHaveFocus();
});

test('cancelling add to dictionary returns focus to its button', async () => {
  vi.mocked(listUnrecognized).mockResolvedValue(
    paged([phrase('u1', 'nến sáp ong')]),
  );
  renderApp('/admin/unrecognized-keywords');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  await user.click(
    within(item).getByRole('button', { name: 'Thêm vào từ điển' }),
  );
  await user.keyboard('{Escape}');
  expect(within(item).queryByRole('form')).not.toBeInTheDocument();
  expect(
    within(item).getByRole('button', { name: 'Thêm vào từ điển' }),
  ).toHaveFocus();
});

test('dismiss removes the row', async () => {
  vi.mocked(listUnrecognized)
    .mockResolvedValueOnce(
      paged([phrase('u1', 'nến sáp ong'), phrase('u2', 'bánh tráng trộn')]),
    )
    .mockResolvedValue(paged([phrase('u2', 'bánh tráng trộn')]));
  vi.mocked(dismissUnrecognized).mockResolvedValue(undefined);
  renderApp('/admin/unrecognized-keywords');
  const user = userEvent.setup();

  const first = within(await findList()).getAllByRole('listitem')[0];
  await user.click(within(first).getByRole('button', { name: 'Bỏ qua' }));
  expect(dismissUnrecognized).toHaveBeenCalledWith('u1');
  await waitFor(() => {
    expect(screen.queryByText('nến sáp ong')).not.toBeInTheDocument();
  });
  expect(screen.getByText('bánh tráng trộn')).toBeInTheDocument();
  expect(createKeyword).not.toHaveBeenCalled();
  await waitFor(() => {
    expect(listUnrecognized).toHaveBeenCalledTimes(2);
  });
});

test('dismiss ignores a second press while it runs', async () => {
  vi.mocked(listUnrecognized).mockResolvedValue(
    paged([phrase('u1', 'nến sáp ong')]),
  );
  vi.mocked(dismissUnrecognized).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/unrecognized-keywords');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  const dismiss = within(item).getByRole('button', { name: 'Bỏ qua' });
  await user.click(dismiss);
  await user.click(dismiss);
  await user.click(
    within(item).getByRole('button', { name: 'Không bao giờ hiện lại' }),
  );
  expect(dismissUnrecognized).toHaveBeenCalledTimes(1);
  expect(createKeyword).not.toHaveBeenCalled();
  expect(dismiss).toHaveAttribute('aria-disabled', 'true');
  expect(dismiss).not.toBeDisabled();
});

test('dismissing a phrase already gone still removes the row', async () => {
  vi.mocked(listUnrecognized)
    .mockResolvedValueOnce(paged([phrase('u1', 'nến sáp ong')]))
    .mockResolvedValue(paged([]));
  vi.mocked(dismissUnrecognized).mockRejectedValue(
    new ApiError(404, 'not_found', 'gone'),
  );
  renderApp('/admin/unrecognized-keywords');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Bỏ qua' }));
  expect(await screen.findByText('Chưa có cụm nào.')).toBeInTheDocument();
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
});

test('never show again adds the phrase as a stopword', async () => {
  vi.mocked(listUnrecognized)
    .mockResolvedValueOnce(paged([phrase('u1', 'nến sáp ong')]))
    .mockResolvedValue(paged([]));
  vi.mocked(createKeyword).mockResolvedValue(stored({ phrase: 'nến sáp ong' }));
  renderApp('/admin/unrecognized-keywords');
  const user = userEvent.setup();

  const item = within(await findList()).getByRole('listitem');
  await user.click(
    within(item).getByRole('button', { name: 'Không bao giờ hiện lại' }),
  );
  expect(createKeyword).toHaveBeenCalledWith({
    kind: 'stopword',
    phrase: 'nến sáp ong',
  });
  expect(dismissUnrecognized).not.toHaveBeenCalled();
  expect(await screen.findByText('Chưa có cụm nào.')).toBeInTheDocument();
  expect(screen.getByText('Cụm này sẽ không hiện lại.')).toHaveAttribute(
    'role',
    'status',
  );
});

test('never show again treats keyword_exists as done', async () => {
  vi.mocked(listUnrecognized)
    .mockResolvedValueOnce(paged([phrase('u1', 'nến sáp ong')]))
    .mockResolvedValue(paged([]));
  vi.mocked(createKeyword).mockRejectedValue(
    new ApiError(409, 'keyword_exists', 'exists'),
  );
  renderApp('/admin/unrecognized-keywords');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  await user.click(
    within(item).getByRole('button', { name: 'Không bao giờ hiện lại' }),
  );
  expect(await screen.findByText('Chưa có cụm nào.')).toBeInTheDocument();
  expect(screen.getByText('Cụm này sẽ không hiện lại.')).toHaveAttribute(
    'role',
    'status',
  );
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  expect(listUnrecognized).toHaveBeenCalledTimes(2);
});

test('add to dictionary with an edited phrase keeps the row and says so', async () => {
  vi.mocked(listUnrecognized).mockResolvedValue(
    paged([phrase('u1', 'nến sáp ong')]),
  );
  vi.mocked(createKeyword).mockResolvedValue(
    stored({ kind: 'gift', phrase: 'nến sáp', gift_name: 'Nến sáp' }),
  );
  renderApp('/admin/unrecognized-keywords');
  const user = userEvent.setup();
  const item = within(await findList()).getByRole('listitem');
  await user.click(
    within(item).getByRole('button', { name: 'Thêm vào từ điển' }),
  );
  const form = within(item).getByRole('form', { name: 'Thêm vào từ điển' });
  const input = within(form).getByRole('textbox', { name: 'Cụm từ' });
  await user.clear(input);
  await user.type(input, 'nến sáp');
  await user.type(
    within(form).getByRole('textbox', { name: 'Tên món' }),
    'Nến sáp{Enter}',
  );

  expect(await screen.findByText('Đã thêm vào từ điển.')).toHaveAttribute(
    'role',
    'status',
  );
  expect(within(item).queryByRole('form')).not.toBeInTheDocument();
  expect(within(item).getByText('nến sáp ong')).toBeInTheDocument();
  expect(
    within(item).getByRole('button', { name: 'Thêm vào từ điển' }),
  ).toHaveFocus();
});

test('rows of the previous page cannot be acted on while the next page loads', async () => {
  vi.mocked(listUnrecognized).mockImplementation((page) =>
    page === 2
      ? new Promise(() => {})
      : Promise.resolve(paged([phrase('u1', 'nến sáp ong')], 1, 60)),
  );
  renderApp('/admin/unrecognized-keywords');
  const user = userEvent.setup();
  await findList();
  await user.click(screen.getByRole('button', { name: 'Trang sau' }));
  const list = await findList();
  await waitFor(() => {
    expect(list).toHaveAttribute('aria-busy', 'true');
  });
  const item = within(list).getByRole('listitem');
  for (const name of ['Thêm vào từ điển', 'Bỏ qua', 'Không bao giờ hiện lại']) {
    const button = within(item).getByRole('button', { name });
    expect(button).toHaveAttribute('aria-disabled', 'true');
    await user.click(button);
  }
  expect(within(item).queryByRole('form')).not.toBeInTheDocument();
  expect(dismissUnrecognized).not.toHaveBeenCalled();
  expect(createKeyword).not.toHaveBeenCalled();
});

test('paginates the list', async () => {
  vi.mocked(listUnrecognized).mockImplementation((page) =>
    Promise.resolve(
      paged([phrase(`u${String(page)}`, `cụm ${String(page)}`)], page, 60),
    ),
  );
  renderApp('/admin/unrecognized-keywords');
  const user = userEvent.setup();
  await findList();
  expect(screen.getByText('Trang 1 / 2')).toBeInTheDocument();
  await user.click(screen.getByRole('button', { name: 'Trang sau' }));
  expect(await screen.findByText('cụm 2')).toBeInTheDocument();
  expect(listUnrecognized).toHaveBeenLastCalledWith(2);
  await user.click(screen.getByRole('button', { name: 'Trang trước' }));
  expect(await screen.findByText('cụm 1')).toBeInTheDocument();
});
