import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type {
  PartnerBirthdayDto,
  PartnerNoteDto,
  PartnerNotesDto,
} from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import { renderApp } from '../../test/renderApp';
import {
  clearPartnerBirthday,
  createPartnerNote,
  deletePartnerNote,
  getPartnerNotes,
  setPartnerBirthday,
  updatePartnerNote,
} from './api';

// Only the requests are faked; the query key stays real.
vi.mock('./api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./api')>()),
  getPartnerNotes: vi.fn(),
  createPartnerNote: vi.fn(),
  updatePartnerNote: vi.fn(),
  deletePartnerNote: vi.fn(),
  setPartnerBirthday: vi.fn(),
  clearPartnerBirthday: vi.fn(),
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

const ADD_LABEL = 'Thêm ghi chú';
const EMPTY_TEXT = 'Chưa có ghi chú nào.';
const SAVED_TEXT = 'Đã lưu ngày sinh.';
const GONE_TEXT = 'Ghi chú này đã bị xóa.';

/** A request that never answers, to test what happens while it is pending. */
function never<T>(): Promise<T> {
  return new Promise<T>(() => {});
}

function note(id: string, body: string): PartnerNoteDto {
  return {
    id,
    body,
    created_at: '2026-11-27T10:00:00Z',
    updated_at: '2026-11-27T10:00:00Z',
  };
}

/**
 * A tiny in-memory server, so a refetch after a mutation returns what the
 * mutation stored, like the real backend.
 */
function fakeServer(initial: Partial<PartnerNotesDto> = {}) {
  const state: PartnerNotesDto = {
    birthday: initial.birthday ?? null,
    notes: [...(initial.notes ?? [])],
  };
  let nextId = 1;
  vi.mocked(getPartnerNotes).mockImplementation(() =>
    Promise.resolve({ birthday: state.birthday, notes: [...state.notes] }),
  );
  vi.mocked(createPartnerNote).mockImplementation((body) => {
    const created = note(`new-${nextId++}`, body.trim());
    state.notes.push(created);
    return Promise.resolve(created);
  });
  vi.mocked(updatePartnerNote).mockImplementation((id, body) => {
    const updated = note(id, body.trim());
    state.notes = state.notes.map((n) => (n.id === id ? updated : n));
    return Promise.resolve(updated);
  });
  vi.mocked(deletePartnerNote).mockImplementation((id) => {
    state.notes = state.notes.filter((n) => n.id !== id);
    return Promise.resolve();
  });
  vi.mocked(setPartnerBirthday).mockImplementation(
    (birthday: PartnerBirthdayDto) => {
      state.birthday = birthday;
      return Promise.resolve(birthday);
    },
  );
  vi.mocked(clearPartnerBirthday).mockImplementation(() => {
    state.birthday = null;
    return Promise.resolve();
  });
  return state;
}

function birthdayForm() {
  return screen.getByRole('form', { name: 'Ngày sinh của người ấy' });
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

test('adds a note with Enter and shows it in the list', async () => {
  fakeServer();
  renderApp('/partner-notes');
  const user = userEvent.setup();

  expect(
    await screen.findByRole('heading', { name: 'Về người ấy' }),
  ).toBeInTheDocument();
  expect(
    screen.getByText(
      'Chỉ mình bạn thấy những ghi chú này, kể cả khi đã liên kết.',
    ),
  ).toBeInTheDocument();
  expect(await screen.findByText(EMPTY_TEXT)).toBeInTheDocument();

  const input = screen.getByRole('textbox', { name: ADD_LABEL });
  expect(input).toHaveAttribute(
    'placeholder',
    'Ví dụ: Thích đồ ngọt, dị ứng tôm',
  );
  expect(input).toHaveAttribute('maxLength', '500');

  await user.type(input, 'Thích đồ ngọt{Enter}');

  const list = await screen.findByRole('list', { name: 'Ghi chú' });
  expect(await within(list).findByText('Thích đồ ngọt')).toBeInTheDocument();
  expect(createPartnerNote).toHaveBeenCalledTimes(1);
  expect(createPartnerNote).toHaveBeenCalledWith('Thích đồ ngọt');
  expect(input).toHaveValue('');
  expect(screen.queryByText(EMPTY_TEXT)).not.toBeInTheDocument();
});

test('the Thêm button saves too and a blank note is never sent', async () => {
  fakeServer();
  renderApp('/partner-notes');
  const user = userEvent.setup();
  const input = await screen.findByRole('textbox', { name: ADD_LABEL });
  const add = screen.getByRole('button', { name: 'Thêm' });

  expect(add).toHaveAttribute('aria-disabled', 'true');
  await user.type(input, '   {Enter}');
  await user.click(add);
  expect(createPartnerNote).not.toHaveBeenCalled();

  await user.clear(input);
  await user.type(input, 'Dị ứng tôm');
  await user.click(add);
  expect(await screen.findByText('Dị ứng tôm')).toBeInTheDocument();
  expect(createPartnerNote).toHaveBeenCalledTimes(1);
  // The button was focused; focus goes back to the input for the next note.
  await waitFor(() => {
    expect(input).toHaveFocus();
  });
  expect(input).toHaveValue('');
});

test('edits and deletes a note after confirmation', async () => {
  fakeServer({ notes: [note('n1', 'Thích trà sữa')] });
  renderApp('/partner-notes');
  const user = userEvent.setup();

  const item = (await screen.findByText('Thích trà sữa')).closest('li');
  if (item === null) throw new Error('note is not in a list item');

  // Edit in place: the input takes focus, "Thôi" gives it back to "Sửa".
  await user.click(within(item).getByRole('button', { name: 'Sửa' }));
  const edit = within(item).getByRole('textbox', { name: 'Sửa ghi chú' });
  expect(edit).toHaveFocus();
  expect(edit).toHaveValue('Thích trà sữa');
  await user.click(within(item).getByRole('button', { name: 'Thôi' }));
  expect(within(item).getByRole('button', { name: 'Sửa' })).toHaveFocus();
  // Escape is the same as "Thôi".
  await user.click(within(item).getByRole('button', { name: 'Sửa' }));
  await user.keyboard('{Escape}');
  expect(
    within(item).queryByRole('textbox', { name: 'Sửa ghi chú' }),
  ).not.toBeInTheDocument();
  expect(within(item).getByRole('button', { name: 'Sửa' })).toHaveFocus();
  expect(updatePartnerNote).not.toHaveBeenCalled();

  await user.click(within(item).getByRole('button', { name: 'Sửa' }));
  const editAgain = within(item).getByRole('textbox', { name: 'Sửa ghi chú' });
  await user.clear(editAgain);
  await user.type(editAgain, 'Thích trà sữa ít đường');
  await user.click(within(item).getByRole('button', { name: 'Lưu' }));

  expect(
    await within(item).findByText('Thích trà sữa ít đường'),
  ).toBeInTheDocument();
  expect(updatePartnerNote).toHaveBeenCalledWith(
    'n1',
    'Thích trà sữa ít đường',
  );

  // Delete asks first; focus starts on the safe choice.
  const remove = within(item).getByRole('button', { name: 'Xóa' });
  await user.click(remove);
  const dialog = within(item).getByRole('alertdialog', {
    name: 'Xóa ghi chú này?',
  });
  // The description is the note itself, so it is clear which one goes.
  expect(dialog).toHaveAccessibleDescription('Thích trà sữa ít đường');
  const cancel = within(dialog).getByRole('button', { name: 'Thôi' });
  expect(cancel).toHaveFocus();
  await user.click(cancel);
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(deletePartnerNote).not.toHaveBeenCalled();
  expect(within(item).getByRole('button', { name: 'Xóa' })).toHaveFocus();

  // Escape is the same as "Thôi".
  await user.click(within(item).getByRole('button', { name: 'Xóa' }));
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(within(item).getByRole('button', { name: 'Xóa' })).toHaveFocus();
  expect(deletePartnerNote).not.toHaveBeenCalled();

  await user.click(within(item).getByRole('button', { name: 'Xóa' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', {
      name: 'Xóa',
    }),
  );

  expect(await screen.findByText(EMPTY_TEXT)).toBeInTheDocument();
  expect(deletePartnerNote).toHaveBeenCalledTimes(1);
  expect(deletePartnerNote).toHaveBeenCalledWith('n1');
  expect(screen.queryByText('Thích trà sữa ít đường')).not.toBeInTheDocument();
});

test('a long note shows in full with no tags or analysis', async () => {
  const long = 'Thích nến thơm tầm 300k '.repeat(20).trim();
  fakeServer({ notes: [note('n1', long)] });
  renderApp('/partner-notes');

  const list = await screen.findByRole('list', { name: 'Ghi chú' });
  const items = within(list).getAllByRole('listitem');
  expect(items).toHaveLength(1);
  // Only the text and the two buttons: nothing derived from the text.
  expect(within(items[0]).getAllByRole('button')).toHaveLength(2);
  expect(items[0]).toHaveTextContent(`${long}SửaXóa`);
});

test('saves a birthday without a year', async () => {
  fakeServer();
  renderApp('/partner-notes');
  const user = userEvent.setup();
  await screen.findByText(EMPTY_TEXT);
  const form = birthdayForm();

  await user.type(within(form).getByLabelText('Ngày'), '29');
  await user.selectOptions(within(form).getByLabelText('Tháng'), '2');
  expect(within(form).getByLabelText('Năm (không bắt buộc)')).toHaveValue('');
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));

  await waitFor(() => {
    expect(setPartnerBirthday).toHaveBeenCalledWith({
      day: 29,
      month: 2,
      year: null,
    });
  });
  expect(setPartnerBirthday).toHaveBeenCalledTimes(1);
  expect(within(form).getByLabelText('Ngày')).toHaveValue('29');
  expect(within(form).getByLabelText('Tháng')).toHaveValue('2');
  expect(within(form).getByRole('button', { name: 'Xóa' })).not.toHaveAttribute(
    'aria-disabled',
    'true',
  );
  expect(within(form).getByRole('status')).toHaveTextContent(SAVED_TEXT);

  // Editing again clears the confirmation.
  await user.type(within(form).getByLabelText('Năm (không bắt buộc)'), '2');
  expect(within(form).getByRole('status')).toBeEmptyDOMElement();
});

test('a saved birthday fills the form and Xóa clears it', async () => {
  fakeServer({ birthday: { day: 5, month: 11, year: 1999 } });
  renderApp('/partner-notes');
  const user = userEvent.setup();
  await screen.findByText(EMPTY_TEXT);
  const form = birthdayForm();

  expect(within(form).getByLabelText('Ngày')).toHaveValue('5');
  expect(within(form).getByLabelText('Tháng')).toHaveValue('11');
  expect(within(form).getByLabelText('Năm (không bắt buộc)')).toHaveValue(
    '1999',
  );

  await user.click(within(form).getByRole('button', { name: 'Xóa' }));

  await waitFor(() => {
    expect(within(form).getByLabelText('Ngày')).toHaveValue('');
  });
  expect(clearPartnerBirthday).toHaveBeenCalledTimes(1);
  expect(within(form).getByLabelText('Tháng')).toHaveValue('');
  expect(within(form).getByLabelText('Năm (không bắt buộc)')).toHaveValue('');
  expect(within(form).getByRole('button', { name: 'Xóa' })).toHaveAttribute(
    'aria-disabled',
    'true',
  );
  // The pressed button is now inactive: focus moves to the first input.
  expect(within(form).getByLabelText('Ngày')).toHaveFocus();
});

test('shows the invalid_date message from the server', async () => {
  fakeServer();
  vi.mocked(setPartnerBirthday).mockRejectedValueOnce(
    new ApiError(422, 'validation_error', undefined, {
      fields: { date: ['invalid_date'] },
    }),
  );
  renderApp('/partner-notes');
  const user = userEvent.setup();
  await screen.findByText(EMPTY_TEXT);
  const form = birthdayForm();
  const day = within(form).getByLabelText('Ngày');

  await user.type(day, '31');
  await user.selectOptions(within(form).getByLabelText('Tháng'), '4');
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));

  const message = await within(form).findByText(
    'Ngày này không có thật, bạn kiểm tra lại nhé.',
  );
  // Shown once, describing both day and month; focus goes to the day.
  expect(
    within(form).getAllByText('Ngày này không có thật, bạn kiểm tra lại nhé.'),
  ).toHaveLength(1);
  expect(message.id).not.toBe('');
  const month = within(form).getByLabelText('Tháng');
  for (const control of [day, month]) {
    expect(control).toHaveAttribute('aria-invalid', 'true');
    expect(control).toHaveAttribute('aria-describedby', message.id);
  }
  expect(day).toHaveFocus();

  // Typing again clears the stale server error.
  await user.clear(day);
  await user.type(day, '30');
  expect(
    within(form).queryByText('Ngày này không có thật, bạn kiểm tra lại nhé.'),
  ).not.toBeInTheDocument();
});

test('shows the year_out_of_range message from the server', async () => {
  fakeServer();
  vi.mocked(setPartnerBirthday).mockRejectedValueOnce(
    new ApiError(422, 'validation_error', undefined, {
      fields: { year: ['year_out_of_range'] },
    }),
  );
  renderApp('/partner-notes');
  const user = userEvent.setup();
  await screen.findByText(EMPTY_TEXT);
  const form = birthdayForm();
  const year = within(form).getByLabelText('Năm (không bắt buộc)');

  await user.type(within(form).getByLabelText('Ngày'), '1');
  await user.selectOptions(within(form).getByLabelText('Tháng'), '1');
  await user.type(year, '1850');
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));

  expect(
    await within(form).findByText('Năm sinh chưa hợp lệ.'),
  ).toBeInTheDocument();
  expect(year).toHaveAttribute('aria-invalid', 'true');
  expect(year).toHaveAccessibleDescription('Năm sinh chưa hợp lệ.');
  expect(year).toHaveFocus();
  expect(setPartnerBirthday).toHaveBeenCalledWith({
    day: 1,
    month: 1,
    year: 1850,
  });
});

test('a day or year that is not a number is refused before any request', async () => {
  fakeServer();
  renderApp('/partner-notes');
  const user = userEvent.setup();
  await screen.findByText(EMPTY_TEXT);
  const form = birthdayForm();
  const year = within(form).getByLabelText('Năm (không bắt buộc)');

  await user.type(within(form).getByLabelText('Ngày'), '40');
  await user.selectOptions(within(form).getByLabelText('Tháng'), '1');
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));
  expect(
    await within(form).findByText(
      'Ngày này không có thật, bạn kiểm tra lại nhé.',
    ),
  ).toBeInTheDocument();

  await user.clear(within(form).getByLabelText('Ngày'));
  await user.type(within(form).getByLabelText('Ngày'), '4');
  await user.type(year, '99');
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));
  expect(
    await within(form).findByText('Năm sinh chưa hợp lệ.'),
  ).toBeInTheDocument();
  expect(setPartnerBirthday).not.toHaveBeenCalled();
});

test('shows the limit_reached message', async () => {
  fakeServer();
  vi.mocked(createPartnerNote).mockRejectedValueOnce(
    new ApiError(409, 'limit_reached'),
  );
  renderApp('/partner-notes');
  const user = userEvent.setup();
  const input = await screen.findByRole('textbox', { name: ADD_LABEL });

  await user.type(input, 'Thích mèo{Enter}');

  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Bạn đã có 100 ghi chú rồi. Xóa bớt rồi thêm nhé.',
  );
  // The text stays so nothing typed is lost.
  expect(input).toHaveValue('Thích mèo');

  await user.type(input, '!');
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
});

test('with ?from=update shows a link to the wish list', async () => {
  fakeServer();
  renderApp('/partner-notes?from=update');

  expect(
    await screen.findByRole('link', {
      name: 'Xem lại cả danh sách mong muốn của bạn nhé',
    }),
  ).toHaveAttribute('href', '/wishes');
});

test('without ?from=update there is no wish list reminder', async () => {
  fakeServer();
  renderApp('/partner-notes');

  await screen.findByText(EMPTY_TEXT);
  expect(
    screen.queryByText('Xem lại cả danh sách mong muốn của bạn nhé'),
  ).not.toBeInTheDocument();
});

test('while a note is being added, typing and submitting again do nothing', async () => {
  fakeServer();
  vi.mocked(createPartnerNote).mockReturnValue(never());
  renderApp('/partner-notes');
  const user = userEvent.setup();
  const input = await screen.findByRole('textbox', { name: ADD_LABEL });

  await user.type(input, 'Thích mèo{Enter}');
  expect(input).toHaveAttribute('readonly');
  await user.type(input, ' đen{Enter}');
  await user.click(screen.getByRole('button', { name: 'Thêm' }));

  expect(createPartnerNote).toHaveBeenCalledTimes(1);
  expect(input).toHaveValue('Thích mèo');
});

test('while an edit is saving, typing and saving again do nothing', async () => {
  fakeServer({ notes: [note('n1', 'Thích trà sữa')] });
  vi.mocked(updatePartnerNote).mockReturnValue(never());
  renderApp('/partner-notes');
  const user = userEvent.setup();
  const item = (await screen.findByText('Thích trà sữa')).closest('li');
  if (item === null) throw new Error('note is not in a list item');

  await user.click(within(item).getByRole('button', { name: 'Sửa' }));
  const edit = within(item).getByRole('textbox', { name: 'Sửa ghi chú' });
  await user.type(edit, ' ít đường{Enter}');
  await user.type(edit, ' lắm{Enter}');
  await user.click(within(item).getByRole('button', { name: 'Lưu' }));
  await user.keyboard('{Escape}');

  expect(updatePartnerNote).toHaveBeenCalledTimes(1);
  expect(edit).toBeInTheDocument();
  expect(edit).toHaveValue('Thích trà sữa ít đường');
});

test('while a birthday is saving, editing and saving again do nothing', async () => {
  fakeServer();
  vi.mocked(setPartnerBirthday).mockReturnValue(never());
  renderApp('/partner-notes');
  const user = userEvent.setup();
  await screen.findByText(EMPTY_TEXT);
  const form = birthdayForm();
  const day = within(form).getByLabelText('Ngày');
  const month = within(form).getByLabelText('Tháng');

  await user.type(day, '12');
  await user.selectOptions(month, '3');
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));
  await user.type(day, '3');
  await user.selectOptions(month, '4');
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));
  await user.click(within(form).getByRole('button', { name: 'Xóa' }));

  expect(setPartnerBirthday).toHaveBeenCalledTimes(1);
  expect(clearPartnerBirthday).not.toHaveBeenCalled();
  expect(day).toHaveValue('12');
  expect(month).toHaveValue('3');
});

test('deleting a note that is already gone counts as deleted', async () => {
  const state = fakeServer({ notes: [note('n1', 'Thích trà sữa')] });
  // Deleted on another device just before this request.
  vi.mocked(deletePartnerNote).mockImplementationOnce(() => {
    state.notes = [];
    return Promise.reject(new ApiError(404, 'not_found'));
  });
  renderApp('/partner-notes');
  const user = userEvent.setup();
  const item = (await screen.findByText('Thích trà sữa')).closest('li');
  if (item === null) throw new Error('note is not in a list item');

  await user.click(within(item).getByRole('button', { name: 'Xóa' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', {
      name: 'Xóa',
    }),
  );

  expect(await screen.findByText(EMPTY_TEXT)).toBeInTheDocument();
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  expect(screen.getByRole('textbox', { name: ADD_LABEL })).toHaveFocus();
});

test('saving an edit of a note deleted elsewhere says so and drops it', async () => {
  const state = fakeServer({ notes: [note('n1', 'Thích trà sữa')] });
  vi.mocked(updatePartnerNote).mockImplementationOnce(() => {
    state.notes = [];
    return Promise.reject(new ApiError(404, 'not_found'));
  });
  renderApp('/partner-notes');
  const user = userEvent.setup();
  const item = (await screen.findByText('Thích trà sữa')).closest('li');
  if (item === null) throw new Error('note is not in a list item');

  await user.click(within(item).getByRole('button', { name: 'Sửa' }));
  await user.type(
    within(item).getByRole('textbox', { name: 'Sửa ghi chú' }),
    ' ít đường{Enter}',
  );

  expect(await screen.findByText(EMPTY_TEXT)).toBeInTheDocument();
  // Announced outside the removed row, so it is still on the page.
  expect(
    screen.getAllByRole('status').some((el) => el.textContent === GONE_TEXT),
  ).toBe(true);
  expect(screen.getByRole('textbox', { name: ADD_LABEL })).toHaveFocus();
});
