import {
  act,
  fireEvent,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { AdminGiftIdeaDto } from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import {
  currentLocation,
  currentLocationState,
  renderApp,
} from '../../test/renderApp';
import {
  createGiftIdea,
  getAdminGiftIdea,
  listAdminGiftIdeas,
  listGiftTypes,
  updateGiftIdea,
} from './giftIdeasApi';

// Only the requests are faked; the query keys stay real.
vi.mock('./giftIdeasApi', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./giftIdeasApi')>()),
  listAdminGiftIdeas: vi.fn(),
  getAdminGiftIdea: vi.fn(),
  createGiftIdea: vi.fn(),
  updateGiftIdea: vi.fn(),
  listGiftTypes: vi.fn(),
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

const FORM = 'Thông tin ý tưởng quà';
const PRICE_MIN = 'Giá thấp nhất (đ)';
const PRICE_MAX = 'Giá cao nhất (đ)';
const TAGS = 'Thẻ (cách nhau bằng dấu phẩy)';
const STALE = 'Loại quà không còn trong từ điển';

function idea(overrides: Partial<AdminGiftIdeaDto> = {}): AdminGiftIdeaDto {
  return {
    id: 'g1',
    name: 'Hộp nến thơm',
    gift_type: 'Nến thơm',
    price_min_vnd: 200000,
    price_max_vnd: 400000,
    tags: ['thư giãn'],
    occasions: ['valentine'],
    hidden: false,
    ...overrides,
  };
}

function form() {
  return screen.getByRole('form', { name: FORM });
}

function options(select: HTMLElement) {
  return within(select)
    .getAllByRole('option')
    .map((o) => o.textContent);
}

/** Click then paste: one input event, much faster than typing each key. */
async function fill(user: UserEvent, input: HTMLElement, text: string) {
  await user.click(input);
  await user.paste(text);
}

async function fillNewIdea(user: UserEvent) {
  const f = await screen.findByRole('form', { name: FORM });
  await fill(user, within(f).getByLabelText('Tên'), 'Hộp nến thơm');
  await screen.findByRole('option', { name: 'Nến thơm' });
  await user.selectOptions(within(f).getByLabelText('Loại quà'), 'Nến thơm');
  await fill(user, within(f).getByLabelText(PRICE_MIN), '200.000');
  await fill(user, within(f).getByLabelText(PRICE_MAX), '400000');
  await fill(user, within(f).getByLabelText(TAGS), 'thư giãn, , handmade');
}

async function save(user: UserEvent) {
  await user.click(within(form()).getByRole('button', { name: 'Lưu' }));
}

beforeEach(() => {
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('admin@example.com', 'tok-1', { role: 'admin' }),
  );
  vi.mocked(listGiftTypes).mockResolvedValue({
    items: ['Bánh kem', 'Nến thơm', 'Son'],
  });
});

afterEach(() => {
  vi.clearAllMocks();
});

test('gift idea form shows field errors and saves occasions', async () => {
  // On the edit page, so the form is already filled in.
  vi.mocked(getAdminGiftIdea).mockResolvedValue(idea({ occasions: [] }));
  vi.mocked(updateGiftIdea)
    .mockRejectedValueOnce(
      new ApiError(422, 'validation_error', 'invalid', {
        fields: {
          price_max_vnd: ['min_above_max'],
          tags: ['invalid_tag'],
        },
      }),
    )
    .mockReturnValue(new Promise(() => {}));
  renderApp('/admin/gift-ideas/g1');
  const user = userEvent.setup();
  const f = await screen.findByRole('form', { name: FORM });
  // Ticked out of order, one unticked again.
  for (const name of [
    'Sinh nhật người ấy',
    'Giáng sinh',
    'Valentine',
    'Giáng sinh',
  ]) {
    await user.click(within(f).getByLabelText(name));
  }
  const save = within(f).getByRole('button', { name: 'Lưu' });
  await user.click(save);

  const priceMax = within(f).getByLabelText(PRICE_MAX);
  await waitFor(() => {
    expect(priceMax).toHaveAccessibleDescription(
      'Giá cao nhất không được nhỏ hơn giá thấp nhất.',
    );
  });
  expect(within(f).getByLabelText(TAGS)).toHaveAccessibleDescription(
    'Mỗi thẻ tối đa 4 từ và 60 ký tự, không có chữ số.',
  );
  // The first field with a message gets focus; no extra form alert.
  expect(priceMax).toHaveFocus();
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();

  await user.click(save);
  expect(updateGiftIdea).toHaveBeenCalledTimes(2);
  expect(updateGiftIdea).toHaveBeenLastCalledWith(
    'g1',
    expect.objectContaining({ occasions: ['valentine', 'birthday'] }),
  );
});

test('the occasions group has the nine occasions in order', async () => {
  renderApp('/admin/gift-ideas/new');
  const occasions = await screen.findByRole('group', { name: 'Dịp phù hợp' });
  expect(
    [...occasions.querySelectorAll('label')].map((label) => label.textContent),
  ).toEqual([
    'Valentine',
    'Valentine Trắng',
    'Ngày 8/3',
    'Ngày 20/10',
    'Ngày Quốc tế Nam giới',
    'Giáng sinh',
    'Thất tịch',
    'Sinh nhật người ấy',
    'Ngày kỷ niệm',
  ]);
});

test('client errors show together and send nothing', async () => {
  renderApp('/admin/gift-ideas/new');
  const user = userEvent.setup();
  const f = await screen.findByRole('form', { name: FORM });
  await fill(user, within(f).getByLabelText(PRICE_MIN), '200k');
  await fill(user, within(f).getByLabelText(PRICE_MAX), '1.5');
  await save(user);

  expect(createGiftIdea).not.toHaveBeenCalled();
  const priceMin = within(f).getByLabelText(PRICE_MIN);
  for (const box of [priceMin, within(f).getByLabelText(PRICE_MAX)]) {
    expect(box).toHaveAccessibleDescription('Giá là số nguyên, ví dụ 150000.');
  }
  expect(priceMin).toHaveFocus();
  // Editing clears the messages.
  await user.clear(priceMin);
  expect(priceMin).not.toHaveAttribute('aria-invalid', 'true');
});

test('an occasions error is shown on the group, which takes focus', async () => {
  vi.mocked(createGiftIdea).mockRejectedValue(
    new ApiError(422, 'validation_error', 'invalid', {
      fields: { occasions: ['invalid_occasion'] },
    }),
  );
  renderApp('/admin/gift-ideas/new');
  const user = userEvent.setup();
  await fillNewIdea(user);
  await save(user);
  const occasions = within(form()).getByRole('group', { name: 'Dịp phù hợp' });
  await waitFor(() => {
    expect(occasions).toHaveAccessibleDescription('Có dịp không hợp lệ.');
  });
  expect(occasions).toHaveFocus();
});

test('quick buttons fill the price they belong to', async () => {
  renderApp('/admin/gift-ideas/new');
  const user = userEvent.setup();
  const f = await screen.findByRole('form', { name: FORM });
  const quickMin = within(f).getByRole('group', {
    name: 'Chọn nhanh giá thấp nhất',
  });
  const quickMax = within(f).getByRole('group', {
    name: 'Chọn nhanh giá cao nhất',
  });
  for (const group of [quickMin, quickMax]) {
    expect(
      within(group)
        .getAllByRole('button')
        .map((b) => b.textContent),
    ).toEqual(['200k', '500k', '1tr']);
  }

  await user.click(within(quickMin).getByRole('button', { name: '200k' }));
  await user.click(within(quickMax).getByRole('button', { name: '1tr' }));
  expect(within(f).getByLabelText(PRICE_MIN)).toHaveValue('200000');
  expect(within(f).getByLabelText(PRICE_MAX)).toHaveValue('1000000');
  expect(
    within(quickMin).getByRole('button', { name: '200k', pressed: true }),
  ).toBeInTheDocument();
  expect(
    within(quickMax).getByRole('button', { name: '200k', pressed: false }),
  ).toBeInTheDocument();

  // The pressed state follows what is typed, however it is written.
  const priceMin = within(f).getByLabelText(PRICE_MIN);
  await user.clear(priceMin);
  await fill(user, priceMin, '500.000');
  expect(
    within(quickMin).getByRole('button', { name: '500k', pressed: true }),
  ).toBeInTheDocument();
});

test('stale gift type is shown with a warning', async () => {
  vi.mocked(getAdminGiftIdea).mockResolvedValue(
    idea({ gift_type: 'Gấu bông' }),
  );
  vi.mocked(updateGiftIdea).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/gift-ideas/g1');
  const user = userEvent.setup();
  await screen.findByRole('form', { name: FORM });
  const select = within(form()).getByLabelText('Loại quà');
  await waitFor(() => {
    expect(select).toHaveAccessibleDescription(STALE);
  });
  expect(select).toHaveValue('Gấu bông');
  expect(select).not.toHaveAttribute('aria-invalid', 'true');
  expect(options(select)).toEqual([
    'Không gắn loại',
    'Gấu bông',
    'Bánh kem',
    'Nến thơm',
    'Son',
  ]);

  // Another type removes the warning; the old one can be chosen back.
  await user.selectOptions(select, 'Son');
  expect(screen.queryByText(STALE)).not.toBeInTheDocument();
  await user.selectOptions(select, 'Gấu bông');
  expect(select).toHaveAccessibleDescription(STALE);

  await save(user);
  expect(updateGiftIdea).toHaveBeenCalledWith(
    'g1',
    expect.objectContaining({ gift_type: 'Gấu bông' }),
  );
});

test('a stored type that differs only by case is kept without a warning', async () => {
  vi.mocked(getAdminGiftIdea).mockResolvedValue(idea({ gift_type: 'son' }));
  renderApp('/admin/gift-ideas/g1');
  await screen.findByRole('option', { name: 'Son' });
  const select = within(form()).getByLabelText('Loại quà');
  expect(select).toHaveValue('son');
  expect(select).not.toHaveAccessibleDescription();
});

test('while the type list loads, the stored type stays selected without a warning', async () => {
  vi.mocked(listGiftTypes).mockReturnValue(new Promise(() => {}));
  vi.mocked(getAdminGiftIdea).mockResolvedValue(idea());
  renderApp('/admin/gift-ideas/g1');
  await screen.findByRole('form', { name: FORM });
  const select = within(form()).getByLabelText('Loại quà');
  expect(select).toHaveValue('Nến thơm');
  expect(options(select)).toEqual(['Không gắn loại', 'Nến thơm']);
  expect(select).not.toHaveAccessibleDescription();
});

test('when the type list cannot load, the stored type is kept and can be saved', async () => {
  vi.mocked(listGiftTypes).mockRejectedValue(
    new ApiError(403, 'forbidden', 'no'),
  );
  vi.mocked(getAdminGiftIdea).mockResolvedValue(idea());
  vi.mocked(updateGiftIdea).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/gift-ideas/g1');
  const user = userEvent.setup();
  await screen.findByRole('form', { name: FORM });
  const select = within(form()).getByLabelText('Loại quà');
  await waitFor(() => {
    expect(select).toHaveAccessibleDescription(
      'Chưa tải được danh sách loại quà.',
    );
  });
  expect(select).toHaveValue('Nến thơm');
  await save(user);
  expect(updateGiftIdea).toHaveBeenCalledWith(
    'g1',
    expect.objectContaining({ gift_type: 'Nến thơm' }),
  );
});

test('"Không gắn loại" is first and sends null', async () => {
  vi.mocked(getAdminGiftIdea).mockResolvedValue(idea());
  vi.mocked(updateGiftIdea).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/gift-ideas/g1');
  const user = userEvent.setup();
  await screen.findByRole('option', { name: 'Son' });
  const select = within(form()).getByLabelText('Loại quà');
  // A listed type is not repeated.
  expect(options(select)).toEqual([
    'Không gắn loại',
    'Bánh kem',
    'Nến thơm',
    'Son',
  ]);
  await user.selectOptions(select, 'Không gắn loại');
  await save(user);
  expect(updateGiftIdea).toHaveBeenCalledWith(
    'g1',
    expect.objectContaining({ gift_type: null }),
  );
});

test('an error that is not about a field shows an alert', async () => {
  vi.mocked(createGiftIdea).mockRejectedValue(
    new ApiError(500, 'internal_error', 'boom'),
  );
  renderApp('/admin/gift-ideas/new');
  const user = userEvent.setup();
  await fillNewIdea(user);
  await save(user);
  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Đã có lỗi, bạn thử lại sau nhé.',
  );
});

test('create then redirects to the edit page with a notice', async () => {
  const created = idea({ id: 'g9' });
  vi.mocked(createGiftIdea).mockResolvedValue(created);
  vi.mocked(getAdminGiftIdea).mockResolvedValue(created);
  renderApp('/admin/gift-ideas/new');
  const user = userEvent.setup();
  await fillNewIdea(user);
  await save(user);

  expect(
    await screen.findByRole('heading', { level: 1, name: 'Sửa ý tưởng quà' }),
  ).toBeInTheDocument();
  expect(currentLocation()).toBe('/admin/gift-ideas/g9');
  const notice = screen.getByText('Đã thêm ý tưởng quà.');
  expect(notice).toHaveAttribute('role', 'status');
  // Focus is not left on <body> after the form is replaced. An effect moves
  // it, which may run just after the heading is found.
  await waitFor(() => {
    expect(notice).toHaveFocus();
  });
  await waitFor(() => {
    expect(currentLocationState()).toBeNull();
  });
  // The message stays for this visit.
  expect(notice).toBeInTheDocument();
  // The form shows the saved idea, not what was left of the new form.
  expect(within(form()).getByLabelText(TAGS)).toHaveValue('thư giãn');
});

test('edit loads the idea into the form and saves it', async () => {
  const before = idea();
  const after = idea({ name: 'Hộp nến 2', tags: ['ấm áp'] });
  vi.mocked(getAdminGiftIdea).mockResolvedValue(before);
  vi.mocked(updateGiftIdea).mockResolvedValue(after);
  renderApp('/admin/gift-ideas/g1');
  const user = userEvent.setup();

  const f = await screen.findByRole('form', { name: FORM });
  expect(getAdminGiftIdea).toHaveBeenCalledWith('g1');
  expect(within(f).getByLabelText(PRICE_MIN)).toHaveValue('200000');
  expect(within(f).getByLabelText(PRICE_MAX)).toHaveValue('400000');
  expect(within(f).getByLabelText(TAGS)).toHaveValue('thư giãn');
  expect(
    within(f).getByRole('checkbox', { name: 'Valentine', checked: true }),
  ).toBeInTheDocument();
  expect(within(f).getAllByRole('checkbox', { checked: true })).toHaveLength(1);

  await fill(user, within(f).getByLabelText('Tên'), ' 2');
  await save(user);
  expect(updateGiftIdea).toHaveBeenCalledWith('g1', {
    name: 'Hộp nến thơm 2',
    gift_type: 'Nến thơm',
    price_min_vnd: 200000,
    price_max_vnd: 400000,
    tags: ['thư giãn'],
    occasions: ['valentine'],
  });
  expect(await screen.findByText('Đã lưu.')).toHaveAttribute('role', 'status');
  // What the server stored is shown.
  expect(within(f).getByLabelText('Tên')).toHaveValue('Hộp nến 2');
  expect(within(f).getByLabelText(TAGS)).toHaveValue('ấm áp');
});

test('while saving, inputs are read-only and Lưu does nothing', async () => {
  vi.mocked(createGiftIdea).mockReturnValue(new Promise(() => {}));
  renderApp('/admin/gift-ideas/new');
  const user = userEvent.setup();
  await fillNewIdea(user);
  const button = within(form()).getByRole('button', { name: 'Lưu' });
  await user.click(button);
  await user.click(button);

  expect(createGiftIdea).toHaveBeenCalledTimes(1);
  expect(createGiftIdea).toHaveBeenCalledWith({
    name: 'Hộp nến thơm',
    gift_type: 'Nến thơm',
    price_min_vnd: 200000,
    price_max_vnd: 400000,
    tags: ['thư giãn', 'handmade'],
    occasions: [],
  });
  expect(button).toHaveAttribute('aria-disabled', 'true');
  expect(button).not.toBeDisabled();
  for (const label of ['Tên', PRICE_MIN, PRICE_MAX, TAGS]) {
    expect(within(form()).getByLabelText(label)).toHaveAttribute('readonly');
  }
  const select = within(form()).getByLabelText('Loại quà');
  expect(select).toHaveAttribute('aria-disabled', 'true');
  fireEvent.change(select, { target: { value: 'Son' } });
  expect(select).toHaveValue('Nến thơm');
  const box = within(form()).getByRole('checkbox', { name: 'Valentine' });
  await user.click(box);
  expect(box).not.toBeChecked();
  const [quick] = within(form()).getAllByRole('button', { name: '1tr' });
  await user.click(quick);
  expect(within(form()).getByLabelText(PRICE_MIN)).toHaveValue('200.000');
});

test('an idea that does not exist shows a not-found message', async () => {
  vi.mocked(getAdminGiftIdea).mockRejectedValue(
    new ApiError(404, 'not_found', 'gone'),
  );
  renderApp('/admin/gift-ideas/khong-co');
  expect(
    await screen.findByText('Không tìm thấy ý tưởng quà này.'),
  ).toBeInTheDocument();
  expect(getAdminGiftIdea).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole('form')).not.toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'Về kho quà' })).toHaveAttribute(
    'href',
    '/admin/gift-ideas',
  );
});

test('a save answered 404 says the idea is not there', async () => {
  vi.mocked(getAdminGiftIdea).mockResolvedValue(idea());
  vi.mocked(updateGiftIdea).mockRejectedValue(
    new ApiError(404, 'not_found', 'gone'),
  );
  renderApp('/admin/gift-ideas/g1');
  const user = userEvent.setup();
  await screen.findByRole('form', { name: FORM });
  await save(user);
  expect(await within(form()).findByRole('alert')).toHaveTextContent(
    'Không tìm thấy ý tưởng quà này.',
  );
});

test('leaving before the create answers stays on the list', async () => {
  let answer: (saved: AdminGiftIdeaDto) => void = () => {};
  vi.mocked(createGiftIdea).mockReturnValue(
    new Promise((resolve) => {
      answer = resolve;
    }),
  );
  vi.mocked(listAdminGiftIdeas).mockResolvedValue({
    items: [],
    page: 1,
    per_page: 50,
    total: 0,
  });
  renderApp('/admin/gift-ideas/new');
  const user = userEvent.setup();
  await fillNewIdea(user);
  await save(user);
  await user.click(screen.getByRole('link', { name: 'Về kho quà' }));
  expect(
    await screen.findByRole('heading', { level: 1, name: 'Kho quà' }),
  ).toBeInTheDocument();

  expect(listAdminGiftIdeas).toHaveBeenCalledTimes(1);

  answer(idea({ id: 'g9' }));
  // The list still learns about the new idea.
  await waitFor(() => {
    expect(listAdminGiftIdeas).toHaveBeenCalledTimes(2);
  });
  // Let every other callback run.
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(currentLocation()).toBe('/admin/gift-ideas');
});

test('opening an idea again waits for its current values', async () => {
  // Somebody else changes the price between the two visits: a form filled
  // from the cached copy would write the old price back (PATCH replaces
  // every field).
  let answer: (current: AdminGiftIdeaDto) => void = () => {};
  vi.mocked(getAdminGiftIdea)
    .mockResolvedValueOnce(idea())
    .mockReturnValueOnce(
      new Promise((resolve) => {
        answer = resolve;
      }),
    );
  vi.mocked(listAdminGiftIdeas).mockResolvedValue({
    items: [idea()],
    page: 1,
    per_page: 50,
    total: 1,
  });
  renderApp('/admin/gift-ideas/g1');
  const user = userEvent.setup();
  await screen.findByRole('form', { name: FORM });
  await user.click(screen.getByRole('link', { name: 'Về kho quà' }));
  await user.click(await screen.findByRole('link', { name: 'Sửa' }));
  expect(
    screen.getByRole('heading', { level: 1, name: 'Sửa ý tưởng quà' }),
  ).toBeInTheDocument();
  expect(screen.queryByRole('form')).not.toBeInTheDocument();

  answer(idea({ price_max_vnd: 350000 }));
  const f = await screen.findByRole('form', { name: FORM });
  expect(within(f).getByLabelText(PRICE_MAX)).toHaveValue('350000');
});

test('opening an idea again shows an error, not its cached copy, when the fetch fails', async () => {
  vi.mocked(getAdminGiftIdea)
    .mockResolvedValueOnce(idea())
    .mockRejectedValueOnce(new ApiError(403, 'forbidden', 'no'))
    .mockResolvedValueOnce(idea({ price_max_vnd: 350000 }))
    .mockRejectedValue(new ApiError(403, 'forbidden', 'no'));
  vi.mocked(listAdminGiftIdeas).mockResolvedValue({
    items: [idea()],
    page: 1,
    per_page: 50,
    total: 1,
  });
  renderApp('/admin/gift-ideas/g1');
  const user = userEvent.setup();
  await screen.findByRole('form', { name: FORM });
  await user.click(screen.getByRole('link', { name: 'Về kho quà' }));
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
  const f = await screen.findByRole('form', { name: FORM });
  expect(within(f).getByLabelText(PRICE_MAX)).toHaveValue('350000');

  // A later fetch that fails does not take away what is being typed.
  await fill(user, within(f).getByLabelText('Tên'), ' mới');
  refocus();
  await waitFor(() => {
    expect(getAdminGiftIdea).toHaveBeenCalledTimes(4);
  });
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(within(form()).getByLabelText('Tên')).toHaveValue('Hộp nến thơm mới');
});

test('an error of an earlier visit is not shown while the idea loads again', async () => {
  vi.mocked(getAdminGiftIdea)
    .mockResolvedValueOnce(idea())
    .mockRejectedValueOnce(new ApiError(403, 'forbidden', 'no'))
    .mockReturnValue(new Promise(() => {}));
  vi.mocked(listAdminGiftIdeas).mockResolvedValue({
    items: [idea()],
    page: 1,
    per_page: 50,
    total: 1,
  });
  renderApp('/admin/gift-ideas/g1');
  const user = userEvent.setup();
  const reopen = async () => {
    await user.click(screen.getByRole('link', { name: 'Về kho quà' }));
    await user.click(await screen.findByRole('link', { name: 'Sửa' }));
  };
  await screen.findByRole('form', { name: FORM });
  await reopen();
  expect(await screen.findByRole('alert')).toBeInTheDocument();
  await reopen();
  expect(getAdminGiftIdea).toHaveBeenCalledTimes(3);
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  expect(screen.queryByRole('form')).not.toBeInTheDocument();
});
