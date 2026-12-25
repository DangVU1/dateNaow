import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { login, register } from '../features/auth/api';
import { refreshAccessToken } from '../shared/api/client';
import { setAccessToken } from '../shared/api/tokenStore';
import { authResponse } from '../test/fixtures';
import { currentLocation, renderApp } from '../test/renderApp';

vi.mock('../features/auth/api', () => ({
  login: vi.fn(),
  register: vi.fn(),
  logout: vi.fn(),
}));

vi.mock('../shared/api/client', () => ({
  refreshAccessToken: vi.fn(),
  onSessionExpired: vi.fn(() => () => {}),
  waitForPendingRefresh: vi.fn(() => Promise.resolve()),
}));

beforeEach(() => {
  vi.mocked(refreshAccessToken).mockResolvedValue(null);
  setAccessToken(null);
});

afterEach(() => {
  vi.clearAllMocks();
});

async function fillCredentials(submitLabel: string) {
  const user = userEvent.setup();
  await user.type(await screen.findByLabelText('Email'), 'binh@example.com');
  await user.type(screen.getByLabelText('Mật khẩu'), 'mat-khau-dai');
  await user.click(screen.getByRole('button', { name: submitLabel }));
}

test('renders not-found page for unknown route', () => {
  renderApp('/khong-co');
  expect(
    screen.getByRole('heading', { name: 'Không tìm thấy trang' }),
  ).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'Về trang chủ' })).toHaveAttribute(
    'href',
    '/',
  );
});

test('/admin/keywords is blocked for a non-admin user', async () => {
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('an@example.com', 'tok-1', { role: 'user' }),
  );
  renderApp('/admin/keywords');

  expect(
    await screen.findByRole('heading', {
      name: 'Bạn không có quyền vào trang này.',
    }),
  ).toBeInTheDocument();
  expect(
    screen.queryByRole('heading', { name: 'Từ điển từ khóa' }),
  ).not.toBeInTheDocument();
  expect(currentLocation()).toBe('/admin/keywords');
});

test.each([
  ['/admin/keywords', 'Từ điển từ khóa'],
  ['/admin/unrecognized-keywords', 'Từ khóa chưa nhận ra'],
])('an admin can open %s', async (path, heading) => {
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('admin@example.com', 'tok-1', { role: 'admin' }),
  );
  renderApp(path);

  expect(
    await screen.findByRole('heading', { name: heading }),
  ).toBeInTheDocument();
  expect(currentLocation()).toBe(path);
});

test.each(['/partner-notes', '/wishes'])(
  'an anonymous user opening %s is sent to /sign-in',
  async (path) => {
    renderApp(path);

    expect(
      await screen.findByRole('heading', { name: 'Đăng nhập' }),
    ).toBeInTheDocument();
    expect(currentLocation()).toBe('/sign-in');
  },
);

test('/link keeps ?code through the sign-in redirect', async () => {
  vi.mocked(login).mockResolvedValue(authResponse('binh@example.com'));
  renderApp('/link?code=MEO-7K3QXD');

  expect(
    await screen.findByRole('heading', { name: 'Đăng nhập' }),
  ).toBeInTheDocument();
  expect(currentLocation()).toBe('/sign-in');
  await fillCredentials('Đăng nhập');

  await waitFor(() => {
    expect(currentLocation()).toBe('/link?code=MEO-7K3QXD');
  });
  expect(
    screen.getByRole('heading', { name: 'Liên kết với người ấy' }),
  ).toBeInTheDocument();
});

test('/link keeps ?code through sign-up', async () => {
  vi.mocked(register).mockResolvedValue(authResponse('binh@example.com'));
  renderApp('/link?code=MEO-7K3QXD');

  const user = userEvent.setup();
  await user.click(await screen.findByRole('link', { name: 'Đăng ký' }));
  expect(
    await screen.findByRole('heading', { name: 'Đăng ký' }),
  ).toBeInTheDocument();
  expect(currentLocation()).toBe('/sign-up');
  await fillCredentials('Tạo tài khoản');

  await waitFor(() => {
    expect(currentLocation()).toBe('/link?code=MEO-7K3QXD');
  });
  expect(register).toHaveBeenCalledWith('binh@example.com', 'mat-khau-dai');
  expect(
    screen.getByRole('heading', { name: 'Liên kết với người ấy' }),
  ).toBeInTheDocument();
});

const DATE_PLAN_ROUTES: [string, string][] = [
  ['/date-plans', 'Buổi hẹn'],
  ['/date-plans/new', 'Tạo buổi hẹn'],
  // The plan page's heading while the plan loads.
  ['/date-plans/01936f3a-1b2c-7d4e-8f00-112233445566', 'Buổi hẹn'],
];

const ADMIN_PLACE_ROUTES: [string, string][] = [
  ['/admin/places', 'Địa điểm'],
  ['/admin/places/new', 'Thêm địa điểm'],
  ['/admin/places/01936f3a-1b2c-7d4e-8f00-112233445566', 'Sửa địa điểm'],
];

test('date plan routes require sign-in and admin place routes require admin', async () => {
  for (const [path] of [...DATE_PLAN_ROUTES, ...ADMIN_PLACE_ROUTES]) {
    const { unmount } = renderApp(path);
    expect(
      await screen.findByRole('heading', { name: 'Đăng nhập' }),
    ).toBeInTheDocument();
    expect(currentLocation()).toBe('/sign-in');
    unmount();
  }

  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('an@example.com', 'tok-1', { role: 'user' }),
  );
  for (const [path, heading] of DATE_PLAN_ROUTES) {
    const { unmount } = renderApp(path);
    expect(
      await screen.findByRole('heading', { level: 1, name: heading }),
    ).toBeInTheDocument();
    expect(currentLocation()).toBe(path);
    unmount();
  }
  for (const [path, heading] of ADMIN_PLACE_ROUTES) {
    const { unmount } = renderApp(path);
    expect(
      await screen.findByRole('heading', {
        name: 'Bạn không có quyền vào trang này.',
      }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole('heading', { name: heading }),
    ).not.toBeInTheDocument();
    expect(currentLocation()).toBe(path);
    unmount();
  }
});

test.each(ADMIN_PLACE_ROUTES)('an admin can open %s', async (path, heading) => {
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('admin@example.com', 'tok-1', { role: 'admin' }),
  );
  renderApp(path);

  expect(
    await screen.findByRole('heading', { level: 1, name: heading }),
  ).toBeInTheDocument();
  expect(currentLocation()).toBe(path);
});

const ADMIN_GIFT_IDEA_ROUTES: [string, string][] = [
  ['/admin/gift-ideas', 'Kho quà'],
  ['/admin/gift-ideas/new', 'Thêm ý tưởng quà'],
  ['/admin/gift-ideas/01936f3a-1b2c-7d4e-8f00-112233445566', 'Sửa ý tưởng quà'],
];

test('gift idea routes require admin', async () => {
  for (const [path] of ADMIN_GIFT_IDEA_ROUTES) {
    const { unmount } = renderApp(path);
    expect(
      await screen.findByRole('heading', { name: 'Đăng nhập' }),
    ).toBeInTheDocument();
    expect(currentLocation()).toBe('/sign-in');
    unmount();
  }

  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('an@example.com', 'tok-1', { role: 'user' }),
  );
  for (const [path, heading] of ADMIN_GIFT_IDEA_ROUTES) {
    const { unmount } = renderApp(path);
    expect(
      await screen.findByRole('heading', {
        name: 'Bạn không có quyền vào trang này.',
      }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole('heading', { name: heading }),
    ).not.toBeInTheDocument();
    expect(currentLocation()).toBe(path);
    unmount();
  }
});

test.each(ADMIN_GIFT_IDEA_ROUTES)(
  'an admin can open %s',
  async (path, heading) => {
    vi.mocked(refreshAccessToken).mockResolvedValue(
      authResponse('admin@example.com', 'tok-1', { role: 'admin' }),
    );
    renderApp(path);

    expect(
      await screen.findByRole('heading', { level: 1, name: heading }),
    ).toBeInTheDocument();
    expect(currentLocation()).toBe(path);
  },
);

test('admin home links to places and gift ideas', async () => {
  vi.mocked(refreshAccessToken).mockResolvedValue(
    authResponse('admin@example.com', 'tok-1', { role: 'admin' }),
  );
  renderApp('/admin');

  expect(await screen.findByRole('link', { name: 'Địa điểm' })).toHaveAttribute(
    'href',
    '/admin/places',
  );
  expect(screen.getByRole('link', { name: 'Kho quà' })).toHaveAttribute(
    'href',
    '/admin/gift-ideas',
  );
});
