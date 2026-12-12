import { act, render } from '@testing-library/react';
import type { DatePlanDto } from '../../shared/api/types';
import { datePlan, placeItem } from '../../test/datePlans';
import { MatchCelebration } from './MatchCelebration';

const items = [
  placeItem(1, { name: 'Cà phê Mây' }),
  placeItem(2, { name: 'Bún chả' }),
];
const pending = datePlan({
  items,
  pending_pick: { id: 'pick-1', item_id: 'item-2', proposed_by: 'me' },
});
const confirmed = datePlan({ items, confirmed_item_id: 'item-2' });

function celebration() {
  return document.querySelector('[data-celebration]');
}

function hearts() {
  return document.querySelectorAll('[data-heart]');
}

function liveRegion() {
  const region = document.querySelector('[aria-live="polite"]');
  if (region === null) throw new Error('no live region');
  return region;
}

function setReducedMotion(reduce: boolean) {
  vi.stubGlobal(
    'matchMedia',
    vi.fn((query: string) => ({
      matches: reduce && query === '(prefers-reduced-motion: reduce)',
      media: query,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    })),
  );
}

function renderPlan(plan: DatePlanDto) {
  const view = render(<MatchCelebration plan={plan} />);
  return (next: DatePlanDto) => {
    view.rerender(<MatchCelebration plan={next} />);
  };
}

beforeEach(() => {
  vi.useFakeTimers();
  setReducedMotion(false);
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test('a new confirmation after a pending pick shows the celebration, then it goes', () => {
  const update = renderPlan(pending);
  expect(celebration()).toBeNull();
  expect(liveRegion().textContent).toBe('');

  update(confirmed);
  expect(celebration()).toHaveTextContent('Chốt kèo! 🎉');
  expect(hearts()).toHaveLength(8);
  for (const heart of hearts()) {
    expect(heart).toHaveAttribute('aria-hidden', 'true');
  }
  expect(liveRegion()).toHaveTextContent('Đã chốt Bún chả');
  expect(celebration()).toHaveAttribute('data-phase', 'show');

  act(() => {
    vi.advanceTimersByTime(1599);
  });
  expect(celebration()).toHaveAttribute('data-phase', 'show');
  act(() => {
    vi.advanceTimersByTime(1);
  });
  // 1.6 s, then a 300 ms fade.
  expect(celebration()).toHaveAttribute('data-phase', 'fade');
  act(() => {
    vi.advanceTimersByTime(300);
  });
  expect(celebration()).toBeNull();
  expect(liveRegion().textContent).toBe('');
});

test('no celebration on first load or without a pending pick before', () => {
  const update = renderPlan(confirmed);
  expect(celebration()).toBeNull();
  // A confirmation that did not follow a pending pick (e.g. the page was
  // left on an older plan) is not celebrated either.
  update(datePlan({ items, confirmed_item_id: 'item-1' }));
  expect(celebration()).toBeNull();
  // Nor a new round that ended without a confirmation (declined,
  // withdrawn): the earlier chosen place stays.
  update(
    datePlan({
      items,
      confirmed_item_id: 'item-1',
      pending_pick: { id: 'pick-2', item_id: 'item-2', proposed_by: 'me' },
    }),
  );
  update(datePlan({ items, confirmed_item_id: 'item-1' }));
  expect(celebration()).toBeNull();
});

test('a custom place is named in the live region', () => {
  const custom = placeItem(
    3,
    {},
    {
      place: null,
      custom: { name: 'Nhà sách', address: '2 Nguyễn Huệ' },
    },
  );
  const update = renderPlan(
    datePlan({
      items: [custom],
      pending_pick: { id: 'pick-1', item_id: 'item-3', proposed_by: 'partner' },
    }),
  );
  update(datePlan({ items: [custom], confirmed_item_id: 'item-3' }));
  expect(liveRegion()).toHaveTextContent('Đã chốt Nhà sách');
});

test('reduced motion shows only a fade', () => {
  setReducedMotion(true);
  const update = renderPlan(pending);
  update(confirmed);
  expect(celebration()).toHaveTextContent('Chốt kèo! 🎉');
  expect(celebration()).toHaveAttribute('data-motion', 'reduced');
  expect(hearts()).toHaveLength(0);
  expect(liveRegion()).toHaveTextContent('Đã chốt Bún chả');
  act(() => {
    vi.advanceTimersByTime(1900);
  });
  expect(celebration()).toBeNull();
});

test('works where matchMedia is missing', () => {
  vi.stubGlobal('matchMedia', undefined);
  const update = renderPlan(pending);
  update(confirmed);
  expect(hearts()).toHaveLength(8);
});
