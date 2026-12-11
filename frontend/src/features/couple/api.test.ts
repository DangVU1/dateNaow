import { apiFetch } from '../../shared/api/client';
import { setPartnerNickname } from './api';

vi.mock('../../shared/api/client', () => ({
  apiFetch: vi.fn(() => Promise.resolve(undefined)),
}));

afterEach(() => {
  vi.clearAllMocks();
});

test('setPartnerNickname sends the nickname, or null to clear it', async () => {
  await setPartnerNickname('Gấu');
  await setPartnerNickname(null);

  expect(vi.mocked(apiFetch).mock.calls).toEqual([
    ['/couple/partner-nickname', { method: 'PUT', json: { nickname: 'Gấu' } }],
    ['/couple/partner-nickname', { method: 'PUT', json: { nickname: null } }],
  ]);
});
