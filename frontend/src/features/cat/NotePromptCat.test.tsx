import { QueryClient } from '@tanstack/react-query';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { ApiError } from '../../shared/api/errors';
import { setAccessToken } from '../../shared/api/tokenStore';
import type { NotePromptKind } from '../../shared/api/types';
import { authResponse } from '../../test/fixtures';
import { currentLocation, renderApp } from '../../test/renderApp';
import { getPartnerNotes } from '../partner-notes/api';
import { getWishes } from '../wishes/api';
import { answerNotePrompt, getNotePrompts } from './api';

// Only the requests are faked; the query keys stay real.
vi.mock('./api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./api')>()),
  getNotePrompts: vi.fn(),
  answerNotePrompt: vi.fn(),
}));

vi.mock('../partner-notes/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../partner-notes/api')>()),
  getPartnerNotes: vi.fn(),
}));

vi.mock('../wishes/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../wishes/api')>()),
  getWishes: vi.fn(),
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

const LEAD = 'Bạn có biết?';
const REFRESH_QUESTION =
  'Bạn vừa hủy liên kết. Bạn có muốn làm mới ghi chú không?';
const REFRESH_CONFIRM =
  "Làm mới sẽ xóa vĩnh viễn toàn bộ 'Về người ấy' và danh sách mong muốn của bạn. Không hoàn tác được đâu nhé.";
const REFRESH_DONE = 'Xong rồi! Ghi chú của bạn đã được làm mới.';
const UPDATE_QUESTION =
  'Bạn vừa liên kết với người mới. Bạn có muốn cập nhật ghi chú không?';
const ERROR_TEXT = 'Mèo chưa làm được, bạn thử lại nhé.';
const OPEN_CAT = 'Xem mèo hỏi gì';
const HOME_HEADING = 'Xin chào, an@example.com';

/**
 * A fake server for the pending questions: answering one removes it, so a
 * refetch after the answer sees what the real server would.
 */
function fakePrompts(
  initial: NotePromptKind[],
  { alreadyAnswered = false }: { alreadyAnswered?: boolean } = {},
) {
  let pending = [...initial];
  vi.mocked(getNotePrompts).mockImplementation(() =>
    Promise.resolve({ prompts: [...pending] }),
  );
  vi.mocked(answerNotePrompt).mockImplementation((kind) => {
    pending = pending.filter((k) => k !== kind);
    // Answered on another device first: the server has nothing pending.
    return alreadyAnswered
      ? Promise.reject(new ApiError(404, 'not_found'))
      : Promise.resolve();
  });
}

/** A request that never answers, to test what happens while it is pending. */
function never<T>(): Promise<T> {
  return new Promise<T>(() => {});
}

/** The bubble's first line, which must be exactly "Bạn có biết?". */
function firstLine(cat: HTMLElement): string | null {
  return cat.querySelector('p')?.textContent ?? null;
}

async function findCat() {
  return screen.findByRole('dialog', { name: 'Mèo hỏi' });
}

beforeEach(() => {
  setAccessToken(null);
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('an@example.com', 'tok-1'),
  );
  vi.mocked(getPartnerNotes).mockResolvedValue({ notes: [], birthday: null });
  vi.mocked(getWishes).mockResolvedValue({ wishes: [] });
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.clearAllMocks();
});

test('no cat when there is no pending prompt', async () => {
  fakePrompts([]);
  renderApp('/');

  expect(await screen.findByRole('link', { name: 'Người ấy' })).toBeVisible();
  await waitFor(() => {
    expect(getNotePrompts).toHaveBeenCalled();
  });
  // Let the prompts answer arrive and render before checking nothing shows.
  await act(() => new Promise((r) => setTimeout(r, 0)));
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  expect(
    screen.queryByRole('button', { name: OPEN_CAT }),
  ).not.toBeInTheDocument();
  expect(screen.queryByText(LEAD)).not.toBeInTheDocument();
});

test('bubble always starts with Bạn có biết?', async () => {
  fakePrompts(['refresh']);
  const user = userEvent.setup();
  renderApp('/');

  const cat = await findCat();
  expect(firstLine(cat)).toBe(LEAD);
  expect(within(cat).getByText(REFRESH_QUESTION)).toBeVisible();

  await user.click(within(cat).getByRole('button', { name: 'Có, làm mới' }));
  expect(within(cat).getByText(REFRESH_CONFIRM)).toBeVisible();
  expect(firstLine(cat)).toBe(LEAD);
});

test('refresh yes needs a second confirmation before calling the api', async () => {
  fakePrompts(['refresh']);
  const user = userEvent.setup();
  renderApp('/');

  const cat = await findCat();
  await user.click(within(cat).getByRole('button', { name: 'Có, làm mới' }));

  expect(within(cat).getByText(REFRESH_CONFIRM)).toBeVisible();
  expect(within(cat).getByRole('button', { name: 'Xóa hết' })).toBeVisible();
  expect(
    within(cat).getByRole('button', { name: 'Thôi, giữ lại' }),
  ).toBeVisible();
  expect(answerNotePrompt).not.toHaveBeenCalled();
  // Focus follows the new step instead of dropping to the page.
  expect(document.activeElement).not.toBe(document.body);
  expect(cat).toContainElement(document.activeElement as HTMLElement);
});

test('refresh second step Thôi goes back without calling the api', async () => {
  fakePrompts(['refresh']);
  const user = userEvent.setup();
  renderApp('/');

  const cat = await findCat();
  await user.click(within(cat).getByRole('button', { name: 'Có, làm mới' }));
  await user.click(within(cat).getByRole('button', { name: 'Thôi, giữ lại' }));

  expect(within(cat).getByText(REFRESH_QUESTION)).toBeVisible();
  expect(
    within(cat).getByRole('button', { name: 'Không, giữ nguyên' }),
  ).toBeVisible();
  expect(answerNotePrompt).not.toHaveBeenCalled();
});

test('refresh confirmed calls answer with accept true and shows the done message', async () => {
  fakePrompts(['refresh']);
  const user = userEvent.setup();
  renderApp('/');

  const cat = await findCat();
  await user.click(within(cat).getByRole('button', { name: 'Có, làm mới' }));
  await user.click(within(cat).getByRole('button', { name: 'Xóa hết' }));

  expect(await within(cat).findByText(REFRESH_DONE)).toBeVisible();
  expect(answerNotePrompt).toHaveBeenCalledTimes(1);
  expect(answerNotePrompt).toHaveBeenCalledWith('refresh', true);
  // The questions are reloaded; the done message stays until dismissed.
  await waitFor(() => {
    expect(getNotePrompts).toHaveBeenCalledTimes(2);
  });
  expect(screen.getByText(REFRESH_DONE)).toBeVisible();

  // Tapping the bubble dismisses the done message; nothing else is pending.
  await user.click(screen.getByText(REFRESH_DONE));
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  expect(
    screen.queryByRole('button', { name: OPEN_CAT }),
  ).not.toBeInTheDocument();
});

test('a failed answer keeps the question and says so', async () => {
  fakePrompts(['refresh']);
  vi.mocked(answerNotePrompt).mockRejectedValue(
    new ApiError(500, 'internal', 'boom'),
  );
  const user = userEvent.setup();
  renderApp('/');

  const cat = await findCat();
  await user.click(
    within(cat).getByRole('button', { name: 'Không, giữ nguyên' }),
  );

  expect(await within(cat).findByText(ERROR_TEXT)).toBeVisible();
  expect(within(cat).getByRole('alert')).toHaveTextContent(ERROR_TEXT);
  expect(within(cat).getByText(REFRESH_QUESTION)).toBeVisible();
  expect(answerNotePrompt).toHaveBeenCalledWith('refresh', false);
});

test('update yes answers and navigates to partner notes with a link to wishes', async () => {
  fakePrompts(['update']);
  const user = userEvent.setup();
  renderApp('/');

  const cat = await findCat();
  expect(within(cat).getByText(UPDATE_QUESTION)).toBeVisible();
  await user.click(within(cat).getByRole('button', { name: 'Có' }));

  expect(
    await screen.findByRole('link', {
      name: 'Xem lại cả danh sách mong muốn của bạn nhé',
    }),
  ).toHaveAttribute('href', '/wishes');
  expect(answerNotePrompt).toHaveBeenCalledWith('update', true);
  expect(currentLocation()).toBe('/partner-notes?from=update');
});

test('update no answers with accept false and hides the cat', async () => {
  fakePrompts(['update']);
  const user = userEvent.setup();
  renderApp('/');

  const cat = await findCat();
  await user.click(within(cat).getByRole('button', { name: 'Không' }));

  await waitFor(() => {
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });
  expect(answerNotePrompt).toHaveBeenCalledTimes(1);
  expect(answerNotePrompt).toHaveBeenCalledWith('update', false);
  expect(
    screen.queryByRole('button', { name: OPEN_CAT }),
  ).not.toBeInTheDocument();
  expect(currentLocation()).toBe('/');
});

test('tapping the bubble collapses it and tapping the cat reopens it', async () => {
  fakePrompts(['update']);
  const user = userEvent.setup();
  renderApp('/');

  await findCat();
  await user.click(screen.getByText(UPDATE_QUESTION));

  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  const catButton = screen.getByRole('button', { name: OPEN_CAT });
  expect(catButton).toHaveFocus();
  expect(answerNotePrompt).not.toHaveBeenCalled();

  await user.click(catButton);
  const cat = await findCat();
  expect(within(cat).getByText(UPDATE_QUESTION)).toBeVisible();
  expect(cat).toContainElement(document.activeElement as HTMLElement);
  expect(
    screen.queryByRole('button', { name: OPEN_CAT }),
  ).not.toBeInTheDocument();
});

test('refresh is shown before update when both are pending', async () => {
  fakePrompts(['update', 'refresh']);
  const user = userEvent.setup();
  renderApp('/');

  const cat = await findCat();
  expect(within(cat).getByText(REFRESH_QUESTION)).toBeVisible();
  expect(within(cat).queryByText(UPDATE_QUESTION)).not.toBeInTheDocument();

  await user.click(
    within(cat).getByRole('button', { name: 'Không, giữ nguyên' }),
  );
  expect(await within(cat).findByText(UPDATE_QUESTION)).toBeVisible();
  expect(answerNotePrompt).toHaveBeenCalledWith('refresh', false);
});

test('Escape collapses the bubble and focuses the cat', async () => {
  fakePrompts(['update']);
  const user = userEvent.setup();
  renderApp('/');

  const cat = await findCat();
  within(cat).getByRole('button', { name: 'Có' }).focus();
  await user.keyboard('{Escape}');

  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  expect(screen.getByRole('button', { name: OPEN_CAT })).toHaveFocus();
  expect(answerNotePrompt).not.toHaveBeenCalled();
});

test('an answer that comes back 404 is treated as already answered', async () => {
  fakePrompts(['update'], { alreadyAnswered: true });
  const user = userEvent.setup();
  renderApp('/');

  const cat = await findCat();
  await user.click(within(cat).getByRole('button', { name: 'Không' }));

  await waitFor(() => {
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });
  expect(screen.queryByText(ERROR_TEXT)).not.toBeInTheDocument();
});

test('refresh confirmed invalidates partner notes and wishes, also on 404', async () => {
  const invalidate = vi.spyOn(QueryClient.prototype, 'invalidateQueries');
  const invalidatedKeys = () =>
    invalidate.mock.calls.map(([filters]) => filters?.queryKey);

  // Answered: done message, notes and wishes reloaded.
  fakePrompts(['refresh']);
  const user = userEvent.setup();
  const { unmount } = renderApp('/');
  let cat = await findCat();
  await user.click(within(cat).getByRole('button', { name: 'Có, làm mới' }));
  await user.click(within(cat).getByRole('button', { name: 'Xóa hết' }));
  expect(await screen.findByText(REFRESH_DONE)).toBeVisible();
  expect(invalidatedKeys()).toContainEqual(['partner-notes']);
  expect(invalidatedKeys()).toContainEqual(['wishes']);
  unmount();

  // 404 (refreshed on another device): no done message, still reloaded.
  invalidate.mockClear();
  fakePrompts(['refresh'], { alreadyAnswered: true });
  renderApp('/');
  cat = await findCat();
  await user.click(within(cat).getByRole('button', { name: 'Có, làm mới' }));
  await user.click(within(cat).getByRole('button', { name: 'Xóa hết' }));
  await waitFor(() => {
    expect(invalidatedKeys()).toContainEqual(['partner-notes']);
  });
  expect(invalidatedKeys()).toContainEqual(['wishes']);
  expect(screen.queryByText(REFRESH_DONE)).not.toBeInTheDocument();
  expect(screen.queryByText(ERROR_TEXT)).not.toBeInTheDocument();
});

test('a fast double click sends one answer', async () => {
  fakePrompts(['update']);
  vi.mocked(answerNotePrompt).mockReturnValue(never());
  const user = userEvent.setup();
  renderApp('/');

  const cat = await findCat();
  const no = within(cat).getByRole('button', { name: 'Không' });
  await user.dblClick(no);
  await user.click(within(cat).getByRole('button', { name: 'Có' }));

  expect(answerNotePrompt).toHaveBeenCalledTimes(1);
  expect(no).toHaveAttribute('aria-disabled', 'true');
});

test('after the last answer focus goes to the home heading', async () => {
  fakePrompts(['update']);
  const user = userEvent.setup();
  renderApp('/');

  const cat = await findCat();
  await user.click(within(cat).getByRole('button', { name: 'Không' }));

  await waitFor(() => {
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });
  expect(
    screen.getByRole('heading', { level: 1, name: HOME_HEADING }),
  ).toHaveFocus();
});
