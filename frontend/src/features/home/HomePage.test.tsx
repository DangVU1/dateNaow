import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { refreshAccessToken } from '../../shared/api/client';
import { setAccessToken } from '../../shared/api/tokenStore';
import { authResponse } from '../../test/fixtures';
import { renderApp } from '../../test/renderApp';

// The home page also asks for the cat's pending questions: none here.
vi.mock('../cat/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../cat/api')>()),
  getNotePrompts: vi.fn(() => Promise.resolve({ prompts: [] })),
  answerNotePrompt: vi.fn(),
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

beforeEach(() => {
  setAccessToken(null);
});

afterEach(() => {
  vi.clearAllMocks();
});

test('home shows links to couple, partner notes and wishes', async () => {
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('an@example.com', 'tok-1', { role: 'user' }),
  );
  renderApp('/');

  expect(await screen.findByRole('link', { name: 'Người ấy' })).toHaveAttribute(
    'href',
    '/couple',
  );
  expect(screen.getByRole('link', { name: 'Về người ấy' })).toHaveAttribute(
    'href',
    '/partner-notes',
  );
  expect(
    screen.getByRole('link', { name: 'Mong muốn của mình' }),
  ).toHaveAttribute('href', '/wishes');
});

test('home shows the admin link only to admins', async () => {
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('an@example.com', 'tok-1', { role: 'user' }),
  );
  const { unmount } = renderApp('/');
  expect(await screen.findByRole('link', { name: 'Người ấy' })).toBeVisible();
  expect(
    screen.queryByRole('link', { name: 'Trang quản trị' }),
  ).not.toBeInTheDocument();
  unmount();

  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('admin@example.com', 'tok-2', { role: 'admin' }),
  );
  renderApp('/');
  expect(
    await screen.findByRole('link', { name: 'Trang quản trị' }),
  ).toHaveAttribute('href', '/admin');
});

test('home links to date plans', async () => {
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('an@example.com', 'tok-1', { role: 'user' }),
  );
  renderApp('/');

  expect(await screen.findByRole('link', { name: 'Buổi hẹn' })).toHaveAttribute(
    'href',
    '/date-plans',
  );
});

test('home has a gift button that asks the cat', async () => {
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('an@example.com', 'tok-1', { role: 'user' }),
  );
  const user = userEvent.setup();
  renderApp('/');

  await user.click(await screen.findByRole('button', { name: 'Gợi ý quà' }));
  expect(await screen.findByRole('dialog', { name: 'Mèo hỏi' })).toBeVisible();
});
