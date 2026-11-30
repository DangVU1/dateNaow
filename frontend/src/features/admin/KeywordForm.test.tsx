import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ApiError } from '../../shared/api/errors';
import type { KeywordDto } from '../../shared/api/types';
import { createKeyword, updateKeyword } from './api';
import { KeywordForm, type KeywordFormProps } from './KeywordForm';

vi.mock('./api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./api')>()),
  createKeyword: vi.fn(),
  updateKeyword: vi.fn(),
}));

const FORM_LABEL = 'Thêm từ khóa';

function keyword(overrides: Partial<KeywordDto> = {}): KeywordDto {
  return {
    id: 'k1',
    kind: 'gift',
    phrase: 'nến thơm',
    gift_name: 'Nến thơm',
    tags: ['thư giãn'],
    replacement: null,
    ...overrides,
  };
}

function renderForm(props: Partial<KeywordFormProps> = {}) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: 0 } },
  });
  const onSaved = vi.fn();
  const onCancel = vi.fn();
  const onGone = vi.fn();
  render(
    <QueryClientProvider client={queryClient}>
      <KeywordForm
        label={FORM_LABEL}
        onSaved={onSaved}
        onCancel={onCancel}
        onGone={onGone}
        {...props}
      />
    </QueryClientProvider>,
  );
  const form = screen.getByRole('form', { name: props.label ?? FORM_LABEL });
  return { form, onSaved, onCancel, onGone, queryClient };
}

afterEach(() => {
  vi.clearAllMocks();
});

test('form shows gift name only for gift and replacement only for alias', async () => {
  const { form } = renderForm();
  const user = userEvent.setup();
  const kind = within(form).getByRole('combobox', { name: 'Nhóm' });
  expect(
    within(kind)
      .getAllByRole('option')
      .map((o) => o.textContent),
  ).toEqual([
    'Món quà',
    'Ngữ cảnh',
    'Mức độ muốn',
    'Phủ định',
    'Từ bỏ qua',
    'Teencode',
  ]);

  const visible = () => ({
    phrase: within(form).queryByRole('textbox', { name: 'Cụm từ' }) !== null,
    giftName: within(form).queryByRole('textbox', { name: 'Tên món' }) !== null,
    tags: within(form).queryByRole('textbox', { name: /^Thẻ/ }) !== null,
    replacement:
      within(form).queryByRole('textbox', { name: 'Thay bằng' }) !== null,
  });

  expect(kind).toHaveValue('gift');
  // The server counts NFC characters and answers too_long itself.
  for (const name of ['Cụm từ', 'Tên món']) {
    expect(within(form).getByRole('textbox', { name })).not.toHaveAttribute(
      'maxLength',
    );
  }
  expect(visible()).toEqual({
    phrase: true,
    giftName: true,
    tags: true,
    replacement: false,
  });
  await user.selectOptions(kind, 'Ngữ cảnh');
  expect(visible()).toEqual({
    phrase: true,
    giftName: false,
    tags: true,
    replacement: false,
  });
  await user.selectOptions(kind, 'Teencode');
  expect(visible()).toEqual({
    phrase: true,
    giftName: false,
    tags: false,
    replacement: true,
  });
  for (const label of ['Mức độ muốn', 'Phủ định', 'Từ bỏ qua']) {
    await user.selectOptions(kind, label);
    expect(visible()).toEqual({
      phrase: true,
      giftName: false,
      tags: false,
      replacement: false,
    });
  }
});

test('sends fields that do not apply to the kind as null', async () => {
  const saved = keyword({
    kind: 'context',
    phrase: 'đi biển',
    gift_name: null,
    tags: ['thư giãn', 'mùi hương'],
  });
  vi.mocked(createKeyword).mockResolvedValue(saved);
  const { form, onSaved } = renderForm();
  const user = userEvent.setup();

  await user.type(
    within(form).getByRole('textbox', { name: 'Tên món' }),
    'Vé tàu',
  );
  await user.selectOptions(
    within(form).getByRole('combobox', { name: 'Nhóm' }),
    'context',
  );
  await user.type(
    within(form).getByRole('textbox', { name: 'Cụm từ' }),
    'đi biển',
  );
  await user.type(
    within(form).getByRole('textbox', { name: /^Thẻ/ }),
    ' thư giãn, , mùi hương ,',
  );
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));

  expect(createKeyword).toHaveBeenCalledWith({
    kind: 'context',
    phrase: 'đi biển',
    gift_name: null,
    tags: ['thư giãn', 'mùi hương'],
    replacement: null,
  });
  await vi.waitFor(() => {
    expect(onSaved).toHaveBeenCalledWith(saved);
  });
});

test('alias sends only the replacement', async () => {
  vi.mocked(createKeyword).mockResolvedValue(
    keyword({ kind: 'alias', phrase: 'ko', gift_name: null, tags: [] }),
  );
  const { form } = renderForm();
  const user = userEvent.setup();
  await user.selectOptions(
    within(form).getByRole('combobox', { name: 'Nhóm' }),
    'alias',
  );
  await user.type(within(form).getByRole('textbox', { name: 'Cụm từ' }), 'ko');
  await user.type(
    within(form).getByRole('textbox', { name: 'Thay bằng' }),
    'không',
  );
  await user.keyboard('{Enter}');
  expect(createKeyword).toHaveBeenCalledWith({
    kind: 'alias',
    phrase: 'ko',
    gift_name: null,
    tags: null,
    replacement: 'không',
  });
});

test('shows keyword_exists message', async () => {
  vi.mocked(createKeyword).mockRejectedValue(
    new ApiError(409, 'keyword_exists', 'exists'),
  );
  const { form, onSaved } = renderForm();
  const user = userEvent.setup();
  const phrase = within(form).getByRole('textbox', { name: 'Cụm từ' });
  await user.type(phrase, 'nến thơm');
  await user.type(
    within(form).getByRole('textbox', { name: 'Tên món' }),
    'Nến thơm',
  );
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));

  expect(await within(form).findByRole('alert')).toHaveTextContent(
    'Từ khóa này đã có trong nhóm.',
  );
  expect(onSaved).not.toHaveBeenCalled();
  // Editing clears the server answer.
  await user.type(phrase, ' sáp');
  expect(within(form).queryByRole('alert')).not.toBeInTheDocument();
});

test('shows field errors by code next to the right field', async () => {
  vi.mocked(createKeyword).mockRejectedValue(
    new ApiError(422, 'validation_error', 'invalid', {
      fields: {
        phrase: ['has_digits'],
        gift_name: ['too_long'],
        tags: ['too_many'],
      },
    }),
  );
  const { form } = renderForm();
  const user = userEvent.setup();
  const phrase = within(form).getByRole('textbox', { name: 'Cụm từ' });
  await user.type(phrase, 'top 10');
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));

  expect(
    await within(form).findByText('Cụm từ không được có chữ số.'),
  ).toBeInTheDocument();
  expect(phrase).toHaveAccessibleDescription('Cụm từ không được có chữ số.');
  expect(
    within(form).getByRole('textbox', { name: 'Tên món' }),
  ).toHaveAccessibleDescription('Tên món dài tối đa 60 ký tự.');
  expect(
    within(form).getByRole('textbox', { name: /^Thẻ/ }),
  ).toHaveAccessibleDescription('Tối đa 10 thẻ.');
  // Every code sits on a visible field, so there is no form-level message.
  expect(within(form).queryByRole('alert')).not.toBeInTheDocument();
  // The first invalid field gets focus.
  expect(phrase).toHaveFocus();

  await user.type(phrase, 'x');
  expect(
    within(form).queryByText('Cụm từ không được có chữ số.'),
  ).not.toBeInTheDocument();
});

test('an alias phrase with two words gets the one-word message', async () => {
  vi.mocked(createKeyword).mockRejectedValue(
    new ApiError(422, 'validation_error', 'invalid', {
      fields: { phrase: ['too_many_words'], replacement: ['required'] },
    }),
  );
  const { form } = renderForm();
  const user = userEvent.setup();
  await user.selectOptions(
    within(form).getByRole('combobox', { name: 'Nhóm' }),
    'alias',
  );
  await user.type(
    within(form).getByRole('textbox', { name: 'Cụm từ' }),
    'ko biết',
  );
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));
  expect(
    await within(form).findByText('Teencode chỉ có một từ.'),
  ).toBeInTheDocument();
  expect(
    within(form).getByText('Bạn nhập từ thay thế nhé.'),
  ).toBeInTheDocument();
});

test('a field error on a hidden field shows a form message', async () => {
  vi.mocked(createKeyword).mockRejectedValue(
    new ApiError(422, 'validation_error', 'invalid', {
      fields: { gift_name: ['not_allowed'] },
    }),
  );
  const { form } = renderForm();
  const user = userEvent.setup();
  await user.selectOptions(
    within(form).getByRole('combobox', { name: 'Nhóm' }),
    'stopword',
  );
  await user.type(within(form).getByRole('textbox', { name: 'Cụm từ' }), 'thì');
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));
  expect(await within(form).findByRole('alert')).toHaveTextContent(
    'Đã có lỗi, bạn thử lại sau nhé.',
  );
});

test('keeps inputs read-only and ignores a second submit while saving', async () => {
  vi.mocked(createKeyword).mockReturnValue(new Promise(() => {}));
  const { form, onCancel } = renderForm({ initialPhrase: 'nến sáp ong' });
  const user = userEvent.setup();
  const phrase = within(form).getByRole('textbox', { name: 'Cụm từ' });
  expect(phrase).toHaveValue('nến sáp ong');
  await user.type(
    within(form).getByRole('textbox', { name: 'Tên món' }),
    'Nến sáp ong',
  );
  const save = within(form).getByRole('button', { name: 'Lưu' });
  await user.click(save);
  await user.click(save);
  await user.keyboard('{Enter}');

  expect(createKeyword).toHaveBeenCalledTimes(1);
  expect(phrase).toHaveAttribute('readonly');
  expect(save).toHaveAttribute('aria-disabled', 'true');
  expect(save).not.toBeDisabled();
  const kind = within(form).getByRole('combobox', { name: 'Nhóm' });
  expect(kind).toHaveAttribute('aria-disabled', 'true');
  await user.selectOptions(kind, 'context');
  expect(kind).toHaveValue('gift');
  await user.click(within(form).getByRole('button', { name: 'Thôi' }));
  await user.keyboard('{Escape}');
  expect(onCancel).not.toHaveBeenCalled();
});

test('focuses the first field on open; Thôi and Escape cancel', async () => {
  const { form, onCancel } = renderForm();
  const user = userEvent.setup();
  expect(within(form).getByRole('combobox', { name: 'Nhóm' })).toHaveFocus();
  await user.keyboard('{Escape}');
  expect(onCancel).toHaveBeenCalledTimes(1);
  await user.click(within(form).getByRole('button', { name: 'Thôi' }));
  expect(onCancel).toHaveBeenCalledTimes(2);
});

test('editing fills every field and sends PATCH', async () => {
  const existing = keyword({ tags: ['thư giãn', 'mùi hương'] });
  vi.mocked(updateKeyword).mockResolvedValue({
    ...existing,
    gift_name: 'Nến thơm sáp',
  });
  const { form, onSaved } = renderForm({
    keyword: existing,
    label: 'Sửa từ khóa',
  });
  const user = userEvent.setup();
  expect(within(form).getByRole('combobox', { name: 'Nhóm' })).toHaveValue(
    'gift',
  );
  expect(within(form).getByRole('textbox', { name: 'Cụm từ' })).toHaveValue(
    'nến thơm',
  );
  expect(within(form).getByRole('textbox', { name: /^Thẻ/ })).toHaveValue(
    'thư giãn, mùi hương',
  );
  await user.type(
    within(form).getByRole('textbox', { name: 'Tên món' }),
    ' sáp',
  );
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));
  expect(updateKeyword).toHaveBeenCalledWith('k1', {
    kind: 'gift',
    phrase: 'nến thơm',
    gift_name: 'Nến thơm sáp',
    tags: ['thư giãn', 'mùi hương'],
    replacement: null,
  });
  await vi.waitFor(() => {
    expect(onSaved).toHaveBeenCalledTimes(1);
  });
});

test('editing a keyword deleted elsewhere calls onGone', async () => {
  vi.mocked(updateKeyword).mockRejectedValue(
    new ApiError(404, 'not_found', 'gone'),
  );
  const { form, onGone } = renderForm({
    keyword: keyword(),
    label: 'Sửa từ khóa',
  });
  const user = userEvent.setup();
  await user.click(within(form).getByRole('button', { name: 'Lưu' }));
  await vi.waitFor(() => {
    expect(onGone).toHaveBeenCalledTimes(1);
  });
});
