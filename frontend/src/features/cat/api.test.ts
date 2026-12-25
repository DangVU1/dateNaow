import { apiFetch } from '../../shared/api/client';
import {
  answerGift,
  getGiftOccasions,
  getNextCatBubble,
  giftOccasionsQueryKey,
  setOccasionBudget,
  suggestGift,
} from './api';

vi.mock('../../shared/api/client', () => ({
  apiFetch: vi.fn(() => Promise.resolve(undefined)),
}));

afterEach(() => {
  vi.clearAllMocks();
});

const BIRTHDAY = 'birthday-2027-05-03';
const PLAN_ID = '01936f3a-1b2c-7d4e-8f00-112233445566';

test('the next bubble is asked with the page in the body', async () => {
  await getNextCatBubble({ context: 'home' });
  await getNextCatBubble({ context: 'date_plan', plan_id: PLAN_ID });
  expect(vi.mocked(apiFetch).mock.calls).toEqual([
    ['/cat/next', { method: 'POST', json: { context: 'home' } }],
    [
      '/cat/next',
      { method: 'POST', json: { context: 'date_plan', plan_id: PLAN_ID } },
    ],
  ]);
});

test('gift occasions have one key and one path', async () => {
  expect(giftOccasionsQueryKey).toEqual(['gift-occasions']);
  await getGiftOccasions();
  expect(apiFetch).toHaveBeenCalledWith('/gifts/occasions');
});

test('budget, suggestion and answer use their methods and bodies', async () => {
  await setOccasionBudget(BIRTHDAY, 500000);
  await setOccasionBudget(BIRTHDAY, null);
  await suggestGift(BIRTHDAY, true);
  await answerGift(BIRTHDAY, 'chosen');
  expect(vi.mocked(apiFetch).mock.calls).toEqual([
    [
      '/gifts/budget',
      { method: 'PUT', json: { occasion: BIRTHDAY, amount_vnd: 500000 } },
    ],
    // `null` is sent, not left out: the server answers 422 without it.
    [
      '/gifts/budget',
      { method: 'PUT', json: { occasion: BIRTHDAY, amount_vnd: null } },
    ],
    [
      '/gifts/suggestion',
      { method: 'POST', json: { occasion: BIRTHDAY, restart: true } },
    ],
    [
      '/gifts/answer',
      { method: 'POST', json: { occasion: BIRTHDAY, answer: 'chosen' } },
    ],
  ]);
});

test('an occasion key never reaches a URL', async () => {
  for (const key of [BIRTHDAY, `plan-${PLAN_ID}`]) {
    await setOccasionBudget(key, 1);
    await suggestGift(key, false);
    await answerGift(key, 'dismiss');
  }
  await getNextCatBubble({ context: 'date_plan', plan_id: PLAN_ID });
  const paths = vi.mocked(apiFetch).mock.calls.map(([path]) => path);
  expect(paths).toHaveLength(7);
  for (const path of paths) {
    expect(path).not.toContain(BIRTHDAY);
    expect(path).not.toContain(PLAN_ID);
    expect(path).not.toContain('?');
  }
});
