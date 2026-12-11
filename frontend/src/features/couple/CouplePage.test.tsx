import { QueryClient } from '@tanstack/react-query';
import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { InviteDto, LinkedCoupleDto } from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import {
  currentLocation,
  currentLocationState,
  renderApp,
} from '../../test/renderApp';
import {
  createInvite,
  getCouple,
  redeemInvite,
  setPartnerNickname,
  unlink,
  updateAnniversary,
} from './api';

// Only the requests are faked; query keys and helpers stay real.
vi.mock('./api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./api')>()),
  getCouple: vi.fn(),
  createInvite: vi.fn(),
  redeemInvite: vi.fn(),
  updateAnniversary: vi.fn(),
  setPartnerNickname: vi.fn(),
  unlink: vi.fn(),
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

const INVITE: InviteDto = {
  code: 'MEO-7K3QXD',
  link: 'http://localhost:5173/link?code=MEO-7K3QXD',
  // 14:05 on 29/11 in Vietnam (UTC+7).
  expires_at: '2026-11-29T07:05:00Z',
};

const LINKED: LinkedCoupleDto = {
  status: 'linked',
  partner_email: 'binh@example.com',
  // 01:30 on 28/11 in Vietnam, still 27/11 in UTC.
  linked_at: '2026-11-27T18:30:00Z',
  anniversary_on: null,
  partner_nickname: null,
};

const UNLINK_QUESTION =
  'Hủy liên kết với binh@example.com? Muốn liên kết lại, hai bạn phải dùng mã mới.';

function codeError(code: string): ApiError {
  return new ApiError(422, 'validation_error', undefined, {
    fields: { code: [code] },
  });
}

beforeEach(() => {
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('an@example.com', 'tok-1'),
  );
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.clearAllMocks();
});

test('single user creates a code and sees code, link and expiry', async () => {
  vi.mocked(getCouple).mockResolvedValue({ status: 'single', invite: null });
  vi.mocked(createInvite).mockResolvedValue(INVITE);
  renderApp('/couple');

  await userEvent
    .setup()
    .click(await screen.findByRole('button', { name: 'Tạo mã mời' }));

  expect(await screen.findByText('MEO-7K3QXD')).toBeInTheDocument();
  expect(screen.getByText(INVITE.link)).toBeInTheDocument();
  expect(
    screen.getByText('Mã dùng được tới 14:05 ngày 29/11'),
  ).toBeInTheDocument();
  expect(createInvite).toHaveBeenCalledTimes(1);
  expect(
    screen.getByRole('textbox', { name: 'Nhập mã của người ấy' }),
  ).toHaveAttribute('placeholder', 'MEO-XXXXXX');
});

test('copy link writes the link to the clipboard', async () => {
  vi.mocked(getCouple).mockResolvedValue({ status: 'single', invite: INVITE });
  renderApp('/couple');
  const user = userEvent.setup();

  await user.click(
    await screen.findByRole('button', { name: 'Sao chép link' }),
  );

  expect(await screen.findByText('Đã sao chép.')).toBeInTheDocument();
  expect(await navigator.clipboard.readText()).toBe(INVITE.link);
});

test('entering a code links and shows the partner email', async () => {
  const invalidate = vi.spyOn(QueryClient.prototype, 'invalidateQueries');
  vi.mocked(getCouple)
    .mockResolvedValueOnce({ status: 'single', invite: null })
    .mockResolvedValue(LINKED);
  vi.mocked(redeemInvite).mockResolvedValue(LINKED);
  renderApp('/couple');
  const user = userEvent.setup();

  await user.type(
    await screen.findByRole('textbox', { name: 'Nhập mã của người ấy' }),
    'meo 7k3qxd',
  );
  await user.click(screen.getByRole('button', { name: 'Liên kết' }));

  expect(
    await screen.findByText('Bạn đang liên kết với binh@example.com'),
  ).toBeInTheDocument();
  expect(screen.getByText('Từ ngày 28/11/2026')).toBeInTheDocument();
  // Sent as typed: the server normalises the code (P14).
  expect(redeemInvite).toHaveBeenCalledWith('meo 7k3qxd');
  expect(invalidate).toHaveBeenCalledWith({ queryKey: ['couple'] });
  expect(invalidate).toHaveBeenCalledWith({ queryKey: ['note-prompts'] });
  // The form that had focus is gone: focus goes to the page heading.
  expect(screen.getByRole('heading', { name: 'Người ấy' })).toHaveFocus();
});

test('shows the own_code, invalid_or_expired and invalid_format messages', async () => {
  vi.mocked(getCouple).mockResolvedValue({ status: 'single', invite: null });
  vi.mocked(redeemInvite)
    .mockRejectedValueOnce(codeError('own_code'))
    .mockRejectedValueOnce(codeError('invalid_or_expired'))
    .mockRejectedValueOnce(codeError('invalid_format'));
  renderApp('/couple');
  const user = userEvent.setup();
  const input = await screen.findByRole('textbox', {
    name: 'Nhập mã của người ấy',
  });
  const submit = screen.getByRole('button', { name: 'Liên kết' });

  await user.type(input, 'MEO-7K3QXD');
  await user.click(submit);
  expect(
    await screen.findByText(
      'Đây là mã của chính bạn. Gửi mã này cho người ấy nhé.',
    ),
  ).toBeInTheDocument();
  expect(input).toHaveAttribute('aria-invalid', 'true');

  await user.click(submit);
  expect(
    await screen.findByText('Mã này không đúng, đã hết hạn hoặc đã được dùng.'),
  ).toBeInTheDocument();

  await user.click(submit);
  expect(
    await screen.findByText('Mã có dạng MEO- và 6 ký tự, ví dụ MEO-7K3QXD.'),
  ).toBeInTheDocument();
  expect(redeemInvite).toHaveBeenCalledTimes(3);
});

test('linked user sets the anniversary and cannot pick a future date', async () => {
  // 01:30 on 29/11 in Vietnam, still 28/11 in UTC: "today" is 29/11.
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date('2026-11-28T18:30:00Z'));
  vi.mocked(getCouple).mockResolvedValue(LINKED);
  vi.mocked(updateAnniversary).mockResolvedValue({
    ...LINKED,
    anniversary_on: '2025-02-14',
  });
  renderApp('/couple');
  const user = userEvent.setup();

  const input = await screen.findByLabelText('Ngày bắt đầu yêu nhau');
  expect(input).toHaveAttribute('type', 'date');
  expect(input).toHaveAttribute('max', '2026-11-29');

  // A future date is refused before any request.
  fireEvent.change(input, { target: { value: '2026-11-30' } });
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  expect(await screen.findByText('Ngày này chưa hợp lệ.')).toBeInTheDocument();
  expect(updateAnniversary).not.toHaveBeenCalled();

  fireEvent.change(input, { target: { value: '2025-02-14' } });
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  await waitFor(() => {
    expect(updateAnniversary).toHaveBeenCalledWith('2025-02-14');
  });
  expect(screen.queryByText('Ngày này chưa hợp lệ.')).not.toBeInTheDocument();
  expect(input).toHaveValue('2025-02-14');

  // The server's out_of_range shows the same message.
  vi.mocked(updateAnniversary).mockRejectedValueOnce(
    new ApiError(422, 'validation_error', undefined, {
      fields: { anniversary_on: ['out_of_range'] },
    }),
  );
  fireEvent.change(input, { target: { value: '1949-12-31' } });
  await user.click(screen.getByRole('button', { name: 'Lưu' }));
  expect(await screen.findByText('Ngày này chưa hợp lệ.')).toBeInTheDocument();
});

test('unlink asks for confirmation and only then calls the api', async () => {
  const invalidate = vi.spyOn(QueryClient.prototype, 'invalidateQueries');
  vi.mocked(getCouple)
    .mockResolvedValueOnce(LINKED)
    .mockResolvedValue({ status: 'single', invite: null });
  vi.mocked(unlink).mockResolvedValue(undefined);
  renderApp('/couple');
  const user = userEvent.setup();

  await user.click(await screen.findByRole('button', { name: 'Hủy liên kết' }));
  const dialog = screen.getByRole('alertdialog', { name: UNLINK_QUESTION });
  expect(dialog).toHaveAccessibleDescription(UNLINK_QUESTION);
  expect(unlink).not.toHaveBeenCalled();
  // Focus starts on the safe choice.
  const cancel = within(dialog).getByRole('button', { name: 'Thôi' });
  expect(cancel).toHaveFocus();

  // "Thôi" closes it without unlinking and returns focus to the trigger.
  await user.click(cancel);
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(unlink).not.toHaveBeenCalled();
  expect(screen.getByRole('button', { name: 'Hủy liên kết' })).toHaveFocus();

  await user.click(screen.getByRole('button', { name: 'Hủy liên kết' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', {
      name: 'Hủy liên kết',
    }),
  );

  expect(
    await screen.findByRole('button', { name: 'Tạo mã mời' }),
  ).toBeInTheDocument();
  expect(unlink).toHaveBeenCalledTimes(1);
  expect(invalidate).toHaveBeenCalledWith({ queryKey: ['couple'] });
  expect(invalidate).toHaveBeenCalledWith({ queryKey: ['note-prompts'] });
  // The dialog that had focus is gone: focus goes to the page heading.
  expect(screen.getByRole('heading', { name: 'Người ấy' })).toHaveFocus();
});

test('after unlinking the single view shows at once, even if the refetch hangs', async () => {
  vi.mocked(getCouple)
    .mockResolvedValueOnce(LINKED)
    .mockReturnValue(new Promise(() => {}));
  vi.mocked(unlink).mockResolvedValue(undefined);
  renderApp('/couple');
  const user = userEvent.setup();

  await user.click(await screen.findByRole('button', { name: 'Hủy liên kết' }));
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', {
      name: 'Hủy liên kết',
    }),
  );

  expect(
    await screen.findByRole('button', { name: 'Tạo mã mời' }),
  ).toBeInTheDocument();
  expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  expect(unlink).toHaveBeenCalledTimes(1);
});

test('redeem answered already_linked reloads the couple', async () => {
  vi.mocked(getCouple)
    .mockResolvedValueOnce({ status: 'single', invite: null })
    .mockResolvedValue(LINKED);
  vi.mocked(redeemInvite).mockRejectedValue(
    new ApiError(409, 'already_linked'),
  );
  renderApp('/couple');
  const user = userEvent.setup();

  await user.type(
    await screen.findByRole('textbox', { name: 'Nhập mã của người ấy' }),
    'MEO-7K3QXD',
  );
  await user.click(screen.getByRole('button', { name: 'Liên kết' }));

  expect(
    await screen.findByText('Bạn đang liên kết với binh@example.com'),
  ).toBeInTheDocument();
  expect(getCouple).toHaveBeenCalledTimes(2);
});

test('redeem rate limited shows the wait time and clears it on typing', async () => {
  vi.mocked(getCouple).mockResolvedValue({ status: 'single', invite: null });
  vi.mocked(redeemInvite).mockRejectedValue(
    new ApiError(429, 'rate_limited', undefined, { retryAfterSecs: 3600 }),
  );
  renderApp('/couple');
  const user = userEvent.setup();
  const input = await screen.findByRole('textbox', {
    name: 'Nhập mã của người ấy',
  });

  await user.type(input, 'MEO-7K3QXD');
  await user.click(screen.getByRole('button', { name: 'Liên kết' }));

  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Bạn thử nhiều lần quá. Đợi khoảng 60 phút rồi thử lại nhé.',
  );
  expect(getCouple).toHaveBeenCalledTimes(1);

  await user.type(input, 'X');
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
});

test('create invite answered already_linked says so and reloads the couple', async () => {
  vi.mocked(getCouple).mockResolvedValue({ status: 'single', invite: null });
  vi.mocked(createInvite).mockRejectedValue(
    new ApiError(409, 'already_linked'),
  );
  renderApp('/couple');

  await userEvent
    .setup()
    .click(await screen.findByRole('button', { name: 'Tạo mã mời' }));

  expect(
    await screen.findByText('Bạn đang liên kết với một người rồi.'),
  ).toBeInTheDocument();
  await waitFor(() => {
    expect(getCouple).toHaveBeenCalledTimes(2);
  });
});

/** A request that never answers, to test what happens while it is pending. */
function never<T>(): Promise<T> {
  return new Promise<T>(() => {});
}

test('while an invite is being created, the button keeps focus and sends once', async () => {
  vi.mocked(getCouple).mockResolvedValue({ status: 'single', invite: null });
  vi.mocked(createInvite).mockReturnValue(never());
  renderApp('/couple');
  const user = userEvent.setup();
  const button = await screen.findByRole('button', { name: 'Tạo mã mời' });

  await user.click(button);
  expect(button).toHaveAttribute('aria-disabled', 'true');
  expect(button).toHaveFocus();
  await user.click(button);

  expect(createInvite).toHaveBeenCalledTimes(1);
});

test('while a code is being redeemed, typing and submitting again do nothing', async () => {
  vi.mocked(getCouple).mockResolvedValue({ status: 'single', invite: null });
  vi.mocked(redeemInvite).mockReturnValue(never());
  renderApp('/couple');
  const user = userEvent.setup();
  const input = await screen.findByRole('textbox', {
    name: 'Nhập mã của người ấy',
  });
  const submit = screen.getByRole('button', { name: 'Liên kết' });

  await user.type(input, 'MEO-7K3QXD');
  await user.click(submit);
  expect(submit).toHaveFocus();
  expect(submit).toHaveAttribute('aria-disabled', 'true');
  expect(input).toHaveAttribute('readonly');
  await user.type(input, 'X{Enter}');
  await user.click(submit);

  expect(redeemInvite).toHaveBeenCalledTimes(1);
  expect(input).toHaveValue('MEO-7K3QXD');
});

test('while the anniversary is saving, changing and saving again do nothing', async () => {
  vi.mocked(getCouple).mockResolvedValue({
    ...LINKED,
    anniversary_on: '2025-01-01',
  });
  vi.mocked(updateAnniversary).mockReturnValue(never());
  renderApp('/couple');
  const user = userEvent.setup();
  const input = await screen.findByLabelText('Ngày bắt đầu yêu nhau');
  const save = screen.getByRole('button', { name: 'Lưu' });

  fireEvent.change(input, { target: { value: '2025-02-14' } });
  await user.click(save);
  expect(save).toHaveFocus();
  expect(input).toHaveAttribute('readonly');
  fireEvent.change(input, { target: { value: '2025-03-08' } });
  await user.click(save);
  await user.click(screen.getByRole('button', { name: 'Xóa ngày' }));

  expect(updateAnniversary).toHaveBeenCalledTimes(1);
  expect(updateAnniversary).toHaveBeenCalledWith('2025-02-14');
  expect(input).toHaveValue('2025-02-14');
});

test('clearing the anniversary keeps focus on Xóa ngày', async () => {
  vi.mocked(getCouple)
    .mockResolvedValueOnce({ ...LINKED, anniversary_on: '2025-01-01' })
    .mockResolvedValue(LINKED);
  vi.mocked(updateAnniversary).mockResolvedValue(LINKED);
  renderApp('/couple');
  const user = userEvent.setup();
  const clear = await screen.findByRole('button', { name: 'Xóa ngày' });

  await user.click(clear);

  await waitFor(() => {
    expect(clear).toHaveAttribute('aria-disabled', 'true');
  });
  expect(clear).toHaveFocus();
  expect(updateAnniversary).toHaveBeenCalledWith(null);
  expect(screen.getByLabelText('Ngày bắt đầu yêu nhau')).toHaveValue('');
});

test('while unlinking, the confirm button keeps focus and sends once', async () => {
  vi.mocked(getCouple).mockResolvedValue(LINKED);
  vi.mocked(unlink).mockReturnValue(never());
  renderApp('/couple');
  const user = userEvent.setup();

  await user.click(await screen.findByRole('button', { name: 'Hủy liên kết' }));
  const confirm = within(screen.getByRole('alertdialog')).getByRole('button', {
    name: 'Hủy liên kết',
  });
  await user.click(confirm);
  expect(confirm).toHaveFocus();
  expect(confirm).toHaveAttribute('aria-disabled', 'true');
  await user.click(confirm);
  await user.click(
    within(screen.getByRole('alertdialog')).getByRole('button', {
      name: 'Thôi',
    }),
  );

  expect(unlink).toHaveBeenCalledTimes(1);
  expect(screen.getByRole('alertdialog')).toBeInTheDocument();
});

test('an empty code is never sent and the button says it is inactive', async () => {
  vi.mocked(getCouple).mockResolvedValue({ status: 'single', invite: null });
  renderApp('/couple');
  const user = userEvent.setup();
  const input = await screen.findByRole('textbox', {
    name: 'Nhập mã của người ấy',
  });
  const submit = screen.getByRole('button', { name: 'Liên kết' });

  expect(submit).toHaveAttribute('aria-disabled', 'true');
  await user.click(submit);
  await user.type(input, '   {Enter}');
  expect(submit).toHaveAttribute('aria-disabled', 'true');

  expect(redeemInvite).not.toHaveBeenCalled();
});

test('a cleared anniversary date is never sent with Lưu', async () => {
  vi.mocked(getCouple).mockResolvedValue({
    ...LINKED,
    anniversary_on: '2025-01-01',
  });
  renderApp('/couple');
  const user = userEvent.setup();
  const input = await screen.findByLabelText('Ngày bắt đầu yêu nhau');
  const save = screen.getByRole('button', { name: 'Lưu' });

  fireEvent.change(input, { target: { value: '' } });
  expect(save).toHaveAttribute('aria-disabled', 'true');
  await user.click(save);

  expect(updateAnniversary).not.toHaveBeenCalled();
});

test('focusing the heading from router state clears that state', async () => {
  vi.mocked(getCouple).mockResolvedValue(LINKED);
  renderApp({ pathname: '/couple', state: { focusHeading: true } });

  const heading = await screen.findByRole('heading', { name: 'Người ấy' });
  await waitFor(() => {
    expect(heading).toHaveFocus();
  });
  // Back or reload must not focus it again.
  await waitFor(() => {
    expect(currentLocationState()).toBeNull();
  });
  expect(currentLocation()).toBe('/couple');
});

const NICKNAME_LABEL = 'Bạn gọi người ấy là gì? (chỉ mình bạn thấy)';
const SAVE_NICKNAME = 'Lưu biệt danh';
const CLEAR_NICKNAME = 'Xóa biệt danh';

test('couple page saves and clears a private nickname', async () => {
  const invalidate = vi.spyOn(QueryClient.prototype, 'invalidateQueries');
  vi.mocked(getCouple).mockResolvedValue(LINKED);
  vi.mocked(setPartnerNickname)
    .mockResolvedValueOnce({ ...LINKED, partner_nickname: 'Gấu' })
    .mockResolvedValueOnce(LINKED);
  renderApp('/couple');
  const user = userEvent.setup();

  const input = await screen.findByLabelText(NICKNAME_LABEL);
  expect(input).toHaveValue('');
  expect(input).toHaveAttribute('maxlength', '30');
  // Nothing to clear yet.
  expect(
    screen.queryByRole('button', { name: CLEAR_NICKNAME }),
  ).not.toBeInTheDocument();

  await user.type(input, '  Gấu ');
  const save = screen.getByRole('button', { name: SAVE_NICKNAME });
  expect(save).toHaveTextContent('Lưu');
  await user.click(save);

  expect(await screen.findByText('Đã lưu.')).toHaveAttribute('role', 'status');
  expect(setPartnerNickname).toHaveBeenCalledWith('Gấu');
  expect(input).toHaveValue('Gấu');
  // Plans show the nickname on their chat bar: they are fetched again.
  expect(invalidate).toHaveBeenCalledWith({ queryKey: ['date-plan'] });

  const clear = screen.getByRole('button', { name: CLEAR_NICKNAME });
  expect(clear).toHaveTextContent('Xóa');
  await user.click(clear);

  await waitFor(() => {
    expect(
      screen.queryByRole('button', { name: CLEAR_NICKNAME }),
    ).not.toBeInTheDocument();
  });
  expect(setPartnerNickname).toHaveBeenLastCalledWith(null);
  expect(input).toHaveValue('');
  // The pressed button is gone: focus goes back to the box.
  expect(input).toHaveFocus();
});

test('a nickname too long is refused here and by the server', async () => {
  vi.mocked(getCouple).mockResolvedValue(LINKED);
  vi.mocked(setPartnerNickname).mockRejectedValue(
    new ApiError(422, 'validation_error', undefined, {
      fields: { nickname: ['too_long'] },
    }),
  );
  renderApp('/couple');
  const user = userEvent.setup();
  const input = await screen.findByLabelText(NICKNAME_LABEL);
  const save = screen.getByRole('button', { name: SAVE_NICKNAME });

  // `maxLength` stops typing, not a pasted or scripted value.
  fireEvent.change(input, { target: { value: 'a'.repeat(31) } });
  await user.click(save);
  expect(
    await screen.findByText('Biệt danh dài tối đa 30 ký tự.'),
  ).toBeInTheDocument();
  expect(setPartnerNickname).not.toHaveBeenCalled();
  expect(input).toHaveFocus();

  // Spaces collapse on the server too: not counted twice here.
  fireEvent.change(input, { target: { value: `${'a'.repeat(15)}    b` } });
  expect(screen.queryByText('Biệt danh dài tối đa 30 ký tự.')).toBeNull();
  await user.click(save);
  expect(
    await screen.findByText('Biệt danh dài tối đa 30 ký tự.'),
  ).toBeInTheDocument();
  expect(setPartnerNickname).toHaveBeenCalledTimes(1);
});

test('while a nickname is saving, typing and saving again do nothing', async () => {
  vi.mocked(getCouple).mockResolvedValue({
    ...LINKED,
    partner_nickname: 'Gấu',
  });
  vi.mocked(setPartnerNickname).mockReturnValue(never());
  renderApp('/couple');
  const user = userEvent.setup();
  const input = await screen.findByLabelText(NICKNAME_LABEL);
  expect(input).toHaveValue('Gấu');
  const save = screen.getByRole('button', { name: SAVE_NICKNAME });

  fireEvent.change(input, { target: { value: 'Bình' } });
  await user.click(save);
  expect(save).toHaveFocus();
  expect(save).toHaveAttribute('aria-disabled', 'true');
  expect(input).toHaveAttribute('readonly');
  fireEvent.change(input, { target: { value: 'Mèo' } });
  await user.click(save);
  await user.click(screen.getByRole('button', { name: CLEAR_NICKNAME }));

  expect(setPartnerNickname).toHaveBeenCalledTimes(1);
  expect(setPartnerNickname).toHaveBeenCalledWith('Bình');
  expect(input).toHaveValue('Bình');
});

test('saving a nickname after the couple was unlinked reloads the couple', async () => {
  vi.mocked(getCouple)
    .mockResolvedValueOnce(LINKED)
    .mockResolvedValue({ status: 'single', invite: null });
  vi.mocked(setPartnerNickname).mockRejectedValue(
    new ApiError(404, 'not_found'),
  );
  renderApp('/couple');
  const user = userEvent.setup();

  await user.type(await screen.findByLabelText(NICKNAME_LABEL), 'Gấu');
  await user.click(screen.getByRole('button', { name: SAVE_NICKNAME }));

  expect(
    await screen.findByRole('button', { name: 'Tạo mã mời' }),
  ).toBeInTheDocument();
  expect(getCouple).toHaveBeenCalledTimes(2);
});
