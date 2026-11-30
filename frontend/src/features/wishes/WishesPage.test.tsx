import { focusManager } from '@tanstack/react-query';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { WishDto } from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import { renderApp } from '../../test/renderApp';
import { createWish, deleteWish, getWishes, updateWish } from './api';

// Only the requests are faked; the query key stays real.
vi.mock('./api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./api')>()),
  getWishes: vi.fn(),
  createWish: vi.fn(),
  updateWish: vi.fn(),
  deleteWish: vi.fn(),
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

const ADD_LABEL = 'Thêm mong muốn';
const BODY = 'Dạo này mệt quá, rất muốn có hộp nến thơm tầm 300k';

function wish(id: string, body: string): WishDto {
  return {
    id,
    body,
    created_at: '2026-11-28T03:00:00Z',
    updated_at: '2026-11-28T03:00:00Z',
  };
}

async function findAddForm() {
  return screen.findByRole('form', { name: ADD_LABEL });
}

beforeEach(() => {
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('an@example.com', 'tok-1'),
  );
});

afterEach(() => {
  vi.clearAllMocks();
});

test('the add form has exactly one text input', async () => {
  vi.mocked(getWishes).mockResolvedValue({ wishes: [] });
  renderApp('/wishes');

  const form = await findAddForm();
  const inputs = form.querySelectorAll('input, textarea, select');
  expect(inputs).toHaveLength(1);
  const input = within(form).getByRole('textbox', { name: ADD_LABEL });
  expect(input.tagName).toBe('INPUT');
  expect(input).toHaveAttribute('maxLength', '200');
  expect(input).toHaveAttribute(
    'placeholder',
    'Ví dụ: Dạo này mệt quá, rất muốn có hộp nến thơm tầm 300k',
  );
  expect(within(form).getByRole('button', { name: 'Lưu' })).toBeVisible();
  expect(
    screen.getByRole('heading', { level: 1, name: 'Mong muốn của mình' }),
  ).toBeInTheDocument();
  expect(
    screen.getByText(
      'Người ấy không bao giờ thấy danh sách này. Mèo chỉ chọn sẵn một món hợp ngân sách cho người ấy.',
    ),
  ).toBeInTheDocument();
  expect(
    await screen.findByText('Chưa có mong muốn nào. Bạn muốn được tặng gì?'),
  ).toBeInTheDocument();
});

test('saving a wish shows it immediately with no analysis preview', async () => {
  // First load, then the refetch after saving (server truth).
  vi.mocked(getWishes)
    .mockResolvedValueOnce({ wishes: [] })
    .mockResolvedValue({ wishes: [wish('w1', BODY)] });
  vi.mocked(createWish).mockResolvedValue(wish('w1', BODY));
  renderApp('/wishes');
  const user = userEvent.setup();

  const form = await findAddForm();
  const input = within(form).getByRole('textbox', { name: ADD_LABEL });
  // Typing alone shows nothing but the text itself: no preview.
  await user.type(input, BODY);
  expect(screen.queryByRole('list')).not.toBeInTheDocument();
  await user.keyboard('{Enter}');

  const item = await screen.findByRole('listitem');
  expect(createWish).toHaveBeenCalledTimes(1);
  expect(createWish).toHaveBeenCalledWith(BODY);
  // The item is the sentence as written plus its two actions, nothing else.
  expect(within(item).getByText(BODY)).toBeInTheDocument();
  expect(
    within(item)
      .getAllByRole('button')
      .map((b) => b.textContent),
  ).toEqual(['Sửa', 'Xóa']);
  expect(item.textContent).toBe(`${BODY}SửaXóa`);
  expect(input).toHaveValue('');
  expect(input).toHaveFocus();
  expect(
    screen.queryByText('Chưa có mong muốn nào. Bạn muốn được tặng gì?'),
  ).not.toBeInTheDocument();
  await waitFor(() => {
    expect(getWishes).toHaveBeenCalledTimes(2);
  });
  expect(screen.getAllByRole('listitem')).toHaveLength(1);
});

test('edits and deletes a wish', async () => {
  const edited = wish('w1', 'Muốn đi xem phim ma');
  vi.mocked(getWishes)
    .mockResolvedValueOnce({
      wishes: [wish('w1', 'Muốn đi xem phim'), wish('w2', 'Thích son đỏ')],
    })
    .mockResolvedValueOnce({ wishes: [edited, wish('w2', 'Thích son đỏ')] })
    .mockResolvedValue({ wishes: [edited] });
  vi.mocked(updateWish).mockResolvedValue(edited);
  vi.mocked(deleteWish).mockResolvedValue(undefined);
  renderApp('/wishes');
  const user = userEvent.setup();

  // Edit in place: focus goes to the input, "Thôi" gives it back to "Sửa".
  const first = (await screen.findAllByRole('listitem'))[0];
  await user.click(within(first).getByRole('button', { name: 'Sửa' }));
  const edit = within(first).getByRole('textbox', { name: 'Sửa mong muốn' });
  expect(edit).toHaveFocus();
  expect(edit).toHaveValue('Muốn đi xem phim');
  expect(edit.tagName).toBe('INPUT');
  expect(edit).toHaveAttribute('maxLength', '200');
  await user.click(within(first).getByRole('button', { name: 'Thôi' }));
  expect(within(first).getByRole('button', { name: 'Sửa' })).toHaveFocus();
  expect(updateWish).not.toHaveBeenCalled();

  await user.click(within(first).getByRole('button', { name: 'Sửa' }));
  await user.type(
    within(first).getByRole('textbox', { name: 'Sửa mong muốn' }),
    ' ma{Enter}',
  );
  expect(updateWish).toHaveBeenCalledWith('w1', 'Muốn đi xem phim ma');
  expect(
    await within(first).findByText('Muốn đi xem phim ma'),
  ).toBeInTheDocument();
  expect(within(first).queryByRole('textbox')).not.toBeInTheDocument();
  expect(within(first).getByRole('button', { name: 'Sửa' })).toHaveFocus();
  await waitFor(() => {
    expect(getWishes).toHaveBeenCalledTimes(2);
  });

  // Delete asks first; "Thôi" keeps the wish and returns focus.
  const second = screen.getAllByRole('listitem')[1];
  await user.click(within(second).getByRole('button', { name: 'Xóa' }));
  const dialog = within(second).getByRole('alertdialog', {
    name: 'Xóa mong muốn này?',
  });
  expect(dialog).toHaveAccessibleDescription('Thích son đỏ');
  expect(within(dialog).getByRole('button', { name: 'Thôi' })).toHaveFocus();
  await user.click(within(dialog).getByRole('button', { name: 'Thôi' }));
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(within(second).getByRole('button', { name: 'Xóa' })).toHaveFocus();
  expect(deleteWish).not.toHaveBeenCalled();

  await user.click(within(second).getByRole('button', { name: 'Xóa' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', {
      name: 'Xóa',
    }),
  );
  expect(deleteWish).toHaveBeenCalledWith('w2');
  await waitFor(() => {
    expect(screen.queryByText('Thích son đỏ')).not.toBeInTheDocument();
  });
  expect(screen.getAllByRole('listitem')).toHaveLength(1);
  expect(screen.getByText('Muốn đi xem phim ma')).toBeInTheDocument();
  // The deleted item took the focus with it: it goes to the add input.
  expect(screen.getByRole('textbox', { name: ADD_LABEL })).toHaveFocus();
});

test('shows the limit_reached message', async () => {
  vi.mocked(getWishes).mockResolvedValue({ wishes: [] });
  vi.mocked(createWish).mockRejectedValue(
    new ApiError(409, 'limit_reached', 'limit'),
  );
  renderApp('/wishes');
  const user = userEvent.setup();

  const form = await findAddForm();
  const input = within(form).getByRole('textbox', { name: ADD_LABEL });
  await user.type(input, 'Muốn có gấu bông{Enter}');

  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Bạn đã có 100 mong muốn rồi. Xóa bớt rồi thêm nhé.',
  );
  // The text stays so nothing typed is lost; typing again clears the error.
  expect(input).toHaveValue('Muốn có gấu bông');
  await user.type(input, '!');
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
});

test('typing while a save runs does not allow a second request', async () => {
  vi.mocked(getWishes).mockResolvedValue({ wishes: [] });
  vi.mocked(createWish).mockReturnValue(new Promise(() => {}));
  renderApp('/wishes');
  const user = userEvent.setup();

  const form = await findAddForm();
  const input = within(form).getByRole('textbox', { name: ADD_LABEL });
  await user.type(input, 'Muốn có gấu bông{Enter}');
  await user.type(input, '!{Enter}');

  expect(createWish).toHaveBeenCalledTimes(1);
  expect(input).toHaveAttribute('readonly');
  expect(input).toHaveValue('Muốn có gấu bông');
  expect(within(form).getByRole('button', { name: 'Lưu' })).toHaveAttribute(
    'aria-disabled',
    'true',
  );
});

test('typing while an edit saves does not allow a second request', async () => {
  vi.mocked(getWishes).mockResolvedValue({
    wishes: [wish('w1', 'Muốn đi xem phim')],
  });
  vi.mocked(updateWish).mockReturnValue(new Promise(() => {}));
  renderApp('/wishes');
  const user = userEvent.setup();

  const item = await screen.findByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Sửa' }));
  const edit = within(item).getByRole('textbox', { name: 'Sửa mong muốn' });
  await user.type(edit, ' ma{Enter}');
  await user.type(edit, '!{Enter}');

  expect(updateWish).toHaveBeenCalledTimes(1);
  expect(edit).toHaveAttribute('readonly');
  expect(within(item).getByRole('button', { name: 'Lưu' })).toHaveAttribute(
    'aria-disabled',
    'true',
  );
});

test('a refetch running during a save does not drop the new wish', async () => {
  let answerStale: (value: { wishes: WishDto[] }) => void = () => {};
  vi.mocked(getWishes)
    .mockResolvedValueOnce({ wishes: [] })
    // A background refetch that started before the save, answered late.
    .mockReturnValueOnce(
      new Promise((resolve) => {
        answerStale = resolve;
      }),
    )
    .mockResolvedValue({ wishes: [wish('w1', BODY)] });
  vi.mocked(createWish).mockResolvedValue(wish('w1', BODY));
  renderApp('/wishes');
  const user = userEvent.setup();

  const form = await findAddForm();
  await screen.findByText('Chưa có mong muốn nào. Bạn muốn được tặng gì?');
  act(() => {
    focusManager.setFocused(false);
    focusManager.setFocused(true);
  });
  await waitFor(() => {
    expect(getWishes).toHaveBeenCalledTimes(2);
  });
  await user.type(
    within(form).getByRole('textbox', { name: ADD_LABEL }),
    `${BODY}{Enter}`,
  );
  expect(await screen.findByText(BODY)).toBeInTheDocument();

  await act(async () => {
    answerStale({ wishes: [] });
    await Promise.resolve();
  });
  await waitFor(() => {
    expect(getWishes).toHaveBeenCalledTimes(3);
  });
  expect(screen.getByText(BODY)).toBeInTheDocument();
  focusManager.setFocused(undefined);
});

test('a blank wish is not sent', async () => {
  vi.mocked(getWishes).mockResolvedValue({ wishes: [] });
  renderApp('/wishes');
  const user = userEvent.setup();

  const form = await findAddForm();
  await user.type(
    within(form).getByRole('textbox', { name: ADD_LABEL }),
    '   {Enter}',
  );

  await user.click(within(form).getByRole('button', { name: 'Lưu' }));

  expect(createWish).not.toHaveBeenCalled();
});

test('saving with the "Lưu" button keeps keyboard focus on the page', async () => {
  let answer: (value: WishDto) => void = () => {};
  vi.mocked(getWishes)
    .mockResolvedValueOnce({ wishes: [] })
    .mockResolvedValue({ wishes: [wish('w1', BODY)] });
  vi.mocked(createWish).mockReturnValue(
    new Promise((resolve) => {
      answer = resolve;
    }),
  );
  renderApp('/wishes');
  const user = userEvent.setup();

  const form = await findAddForm();
  const save = within(form).getByRole('button', { name: 'Lưu' });
  await user.type(within(form).getByRole('textbox', { name: ADD_LABEL }), BODY);
  await user.click(save);
  // While saving the button is marked busy but keeps focus.
  expect(save).toHaveAttribute('aria-disabled', 'true');
  expect(save).toHaveFocus();

  await act(async () => {
    answer(wish('w1', BODY));
    await Promise.resolve();
  });
  expect(await screen.findByText(BODY)).toBeInTheDocument();
  expect(save).toHaveFocus();
  expect(save).toHaveAttribute('aria-disabled', 'false');
});

test('saving an edit with the "Lưu" button gives focus back to "Sửa"', async () => {
  const edited = wish('w1', 'Muốn đi xem phim ma');
  vi.mocked(getWishes)
    .mockResolvedValueOnce({ wishes: [wish('w1', 'Muốn đi xem phim')] })
    .mockResolvedValue({ wishes: [edited] });
  vi.mocked(updateWish).mockResolvedValue(edited);
  renderApp('/wishes');
  const user = userEvent.setup();

  const item = await screen.findByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Sửa' }));
  await user.type(
    within(item).getByRole('textbox', { name: 'Sửa mong muốn' }),
    ' ma',
  );
  await user.click(within(item).getByRole('button', { name: 'Lưu' }));

  expect(
    await within(item).findByText('Muốn đi xem phim ma'),
  ).toBeInTheDocument();
  expect(within(item).getByRole('button', { name: 'Sửa' })).toHaveFocus();
});

test('Escape closes the edit form and the delete question', async () => {
  vi.mocked(getWishes).mockResolvedValue({
    wishes: [wish('w1', 'Muốn đi xem phim')],
  });
  renderApp('/wishes');
  const user = userEvent.setup();

  const item = await screen.findByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Sửa' }));
  await user.type(
    within(item).getByRole('textbox', { name: 'Sửa mong muốn' }),
    ' ma',
  );
  await user.keyboard('{Escape}');
  expect(within(item).queryByRole('textbox')).not.toBeInTheDocument();
  expect(within(item).getByText('Muốn đi xem phim')).toBeInTheDocument();
  expect(within(item).getByRole('button', { name: 'Sửa' })).toHaveFocus();

  await user.click(within(item).getByRole('button', { name: 'Xóa' }));
  expect(within(item).getByRole('alertdialog')).toBeInTheDocument();
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(within(item).getByRole('button', { name: 'Xóa' })).toHaveFocus();
  expect(updateWish).not.toHaveBeenCalled();
  expect(deleteWish).not.toHaveBeenCalled();
});

test('a wish deleted elsewhere disappears when deleting it here', async () => {
  vi.mocked(getWishes)
    .mockResolvedValueOnce({ wishes: [wish('w1', 'Muốn đi xem phim')] })
    .mockResolvedValue({ wishes: [] });
  vi.mocked(deleteWish).mockRejectedValue(
    new ApiError(404, 'not_found', 'gone'),
  );
  renderApp('/wishes');
  const user = userEvent.setup();

  const item = await screen.findByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Xóa' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', {
      name: 'Xóa',
    }),
  );

  expect(
    await screen.findByText('Chưa có mong muốn nào. Bạn muốn được tặng gì?'),
  ).toBeInTheDocument();
  expect(screen.getByRole('textbox', { name: ADD_LABEL })).toHaveFocus();
});

test('editing a wish deleted elsewhere removes it and says so', async () => {
  vi.mocked(getWishes)
    .mockResolvedValueOnce({ wishes: [wish('w1', 'Muốn đi xem phim')] })
    .mockResolvedValue({ wishes: [] });
  vi.mocked(updateWish).mockRejectedValue(
    new ApiError(404, 'not_found', 'gone'),
  );
  renderApp('/wishes');
  const user = userEvent.setup();

  const item = await screen.findByRole('listitem');
  // The live region is already on the page (empty) before anything is said.
  const status = screen.getByRole('status');
  expect(status).toBeEmptyDOMElement();
  await user.click(within(item).getByRole('button', { name: 'Sửa' }));
  await user.type(
    within(item).getByRole('textbox', { name: 'Sửa mong muốn' }),
    ' ma{Enter}',
  );

  expect(
    await screen.findByText('Chưa có mong muốn nào. Bạn muốn được tặng gì?'),
  ).toBeInTheDocument();
  const announced = screen.getByText('Mong muốn này đã bị xóa.');
  expect(announced).toHaveAttribute('role', 'status');
  // The live region was on the page before the message, outside the list.
  expect(announced).toBe(status);
  expect(screen.queryByRole('listitem')).not.toBeInTheDocument();
  expect(screen.getByRole('textbox', { name: ADD_LABEL })).toHaveFocus();
});

test('a failed delete shows the error inside the question', async () => {
  vi.mocked(getWishes).mockResolvedValue({
    wishes: [wish('w1', 'Muốn đi xem phim')],
  });
  vi.mocked(deleteWish).mockRejectedValue(new ApiError(500, 'internal_error'));
  renderApp('/wishes');
  const user = userEvent.setup();

  const item = await screen.findByRole('listitem');
  await user.click(within(item).getByRole('button', { name: 'Xóa' }));
  const dialog = within(item).getByRole('alertdialog');
  await user.click(within(dialog).getByRole('button', { name: 'Xóa' }));

  expect(await within(dialog).findByRole('alert')).toHaveTextContent(
    'Đã có lỗi, bạn thử lại sau nhé.',
  );
  expect(within(item).getByText('Muốn đi xem phim')).toBeInTheDocument();
  expect(within(dialog).getByRole('button', { name: 'Xóa' })).toHaveAttribute(
    'aria-disabled',
    'false',
  );
});

test('shows a load error', async () => {
  vi.mocked(getWishes).mockRejectedValue(new ApiError(500, 'internal_error'));
  renderApp('/wishes');

  // The query retries once (providers.tsx) before it shows the error.
  expect(
    await screen.findByRole('alert', undefined, { timeout: 4000 }),
  ).toHaveTextContent('Đã có lỗi, bạn thử lại sau nhé.');
  expect(getWishes).toHaveBeenCalledTimes(2);
});
