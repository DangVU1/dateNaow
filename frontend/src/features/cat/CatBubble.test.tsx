import { act, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { StrictMode, useRef, useState } from 'react';
import { CatBubble, type CatBubbleProps } from './CatBubble';
import styles from './CatBubble.module.css';
import { applyStyles, keyframes, removeStyles } from '../../test/moduleStyles';

const FILE = 'features/cat/CatBubble.module.css';
const TEXT = 'Hôm nay trời đẹp.';

function bubble(props: Partial<CatBubbleProps> = {}) {
  return (
    <CatBubble actions={<button type="button">Có</button>} {...props}>
      <p>{TEXT}</p>
    </CatBubble>
  );
}

function sprite() {
  const element = document.querySelector('[data-pose]');
  if (element === null) throw new Error('no cat');
  return element;
}

function pose() {
  return sprite().getAttribute('data-pose');
}

/** The positioned box around the sprite: the one that is tilted. */
function cat() {
  const element = sprite().parentElement;
  if (element === null) throw new Error('no cat');
  return element;
}

function dialog() {
  return screen.getByRole('dialog', { name: 'Mèo hỏi' });
}

function catButton() {
  return screen.getByRole('button', { name: 'Xem mèo hỏi gì' });
}

function wait(ms: number) {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

function setReducedMotion(reduce: boolean) {
  vi.stubGlobal(
    'matchMedia',
    vi.fn((query: string) => ({
      matches: reduce && query === '(prefers-reduced-motion: reduce)',
      media: query,
    })),
  );
}

afterEach(() => {
  removeStyles();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test('bubble still collapses on text tap and Escape and reopens from the cat', async () => {
  const onCollapse = vi.fn();
  const user = userEvent.setup();
  render(bubble({ onCollapse }));
  expect(screen.getByText('Bạn có biết?')).toBeVisible();

  // The buttons do not collapse the bubble.
  await user.click(screen.getByRole('button', { name: 'Có' }));
  expect(dialog()).toBeVisible();
  expect(onCollapse).not.toHaveBeenCalled();

  await user.click(screen.getByText(TEXT));
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  expect(onCollapse).toHaveBeenCalledTimes(1);
  expect(pose()).toBe('idle');
  expect(catButton()).toHaveFocus();

  await user.click(catButton());
  expect(dialog()).toBeVisible();
  expect(pose()).toBe('point');
  expect(dialog()).toContainElement(document.activeElement as HTMLElement);

  await user.keyboard('{Escape}');
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  expect(onCollapse).toHaveBeenCalledTimes(2);
  expect(catButton()).toHaveFocus();

  await user.keyboard('{Enter}');
  expect(dialog()).toBeVisible();
});

test('bubble can start collapsed with initiallyOpen false', () => {
  vi.useFakeTimers();
  const { rerender } = render(bubble({ initiallyOpen: false }));
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  expect(pose()).toBe('idle');

  // Read on the first mount only.
  rerender(bubble({ initiallyOpen: true }));
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

  // Opened at once: still no slide, since the cat is already there.
  fireEvent.click(catButton());
  expect(dialog()).toBeVisible();
  expect(pose()).toBe('point');
});

test('the cat peeks in for 400 ms, then points', () => {
  vi.useFakeTimers();
  setReducedMotion(false);
  render(bubble());
  // The bubble does not wait for the cat.
  expect(dialog()).toBeVisible();
  expect(pose()).toBe('peek');
  expect(sprite()).toHaveAttribute('data-motion', 'full');
  wait(399);
  expect(pose()).toBe('peek');
  wait(1);
  expect(pose()).toBe('point');
});

test('the cat peeks in the same way under StrictMode', () => {
  vi.useFakeTimers();
  const { unmount } = render(<StrictMode>{bubble()}</StrictMode>);
  expect(vi.getTimerCount()).toBe(1);
  wait(399);
  expect(pose()).toBe('peek');
  wait(1);
  expect(pose()).toBe('point');
  unmount();
});

test('collapsing during the peek ends it for good', () => {
  vi.useFakeTimers();
  render(bubble());
  wait(200);
  fireEvent.click(screen.getByText(TEXT));
  expect(pose()).toBe('idle');

  // Reopened before the 400 ms are over: no second slide.
  wait(100);
  fireEvent.click(catButton());
  expect(pose()).toBe('point');
  wait(400);
  expect(pose()).toBe('point');
});

test('leaving during the peek stops its timer', () => {
  vi.useFakeTimers();
  const { unmount } = render(bubble());
  expect(vi.getTimerCount()).toBe(1);
  unmount();
  expect(vi.getTimerCount()).toBe(0);
});

test('reduced motion skips the peek and points at once', () => {
  vi.useFakeTimers();
  setReducedMotion(true);
  render(bubble());
  expect(dialog()).toBeVisible();
  expect(pose()).toBe('point');
  expect(vi.getTimerCount()).toBe(0);
});

test('works where matchMedia is missing', () => {
  vi.stubGlobal('matchMedia', undefined);
  render(bubble());
  expect(pose()).toBe('peek');
});

test.each([true, false])(
  'the cat never takes focus on load (initiallyOpen %s)',
  (initiallyOpen) => {
    vi.useFakeTimers();
    render(bubble({ initiallyOpen, focusKey: 'first' }));
    expect(document.body).toHaveFocus();
    wait(400);
    expect(document.body).toHaveFocus();
  },
);

test('a new step moves focus to the text without another slide', () => {
  vi.useFakeTimers();
  const { rerender } = render(bubble({ focusKey: 'first' }));
  wait(400);
  rerender(bubble({ focusKey: 'second' }));
  expect(dialog()).toContainElement(document.activeElement as HTMLElement);
  expect(screen.getByText(TEXT).parentElement).toHaveFocus();
  expect(pose()).toBe('point');
});

test('the cat keeps its place and tilt, and takes taps only when collapsed', async () => {
  await applyStyles(FILE, styles);
  render(bubble());
  const expectPlace = () => {
    const css = getComputedStyle(cat());
    expect(css.position).toBe('fixed');
    expect(css.left).toBe('-28px');
    // 25vh: jsdom turns it into pixels.
    expect(css.top).toBe(`${String(window.innerHeight / 4)}px`);
    expect(css.width).toBe('96px');
    expect(css.height).toBe('96px');
    // The slide is on the sprite inside, so it cannot undo the tilt.
    expect(css.transform).toBe('rotate(25deg)');
    expect(css.animationName).toBe('none');
  };
  expect(pose()).toBe('peek');
  expectPlace();
  expect(getComputedStyle(cat()).pointerEvents).toBe('none');

  fireEvent.click(screen.getByText(TEXT));
  expect(cat()).toBe(catButton());
  expectPlace();
  expect(getComputedStyle(cat()).pointerEvents).not.toBe('none');
  // Only the round button takes taps, not the corners of the sprite.
  expect(getComputedStyle(sprite()).pointerEvents).toBe('none');
});

test('the bubble grows from the side of the cat in 150 ms', async () => {
  const sheet = await applyStyles(FILE, styles);
  render(bubble());
  const css = getComputedStyle(dialog());
  expect(css.animationDuration).toBe('0.15s');
  expect(css.transformOrigin).toBe('left top');
  const steps = keyframes(sheet, css.animationName);
  expect(Object.keys(steps)).toEqual(['0%']);
  expect(steps['0%'].transform).toBe('scale(0.9)');
});

test('reduced motion turns off the growing bubble', async () => {
  await applyStyles(FILE, styles, { reducedMotion: true });
  render(bubble());
  expect(getComputedStyle(dialog()).animationName).toBe('none');
});

/** A caller that opens and closes the bubble itself. */
function Controlled({ onOpen }: { onOpen?: () => void }) {
  const [open, setOpen] = useState(false);
  const focusRequest = useRef(false);
  return (
    <>
      <button
        type="button"
        onClick={() => {
          focusRequest.current = true;
          setOpen(true);
        }}
      >
        Hỏi mèo
      </button>
      <button
        type="button"
        onClick={() => {
          setOpen(true);
        }}
      >
        Mèo tự đến
      </button>
      <CatBubble
        open={open}
        openLabel="Nhờ mèo"
        focusRequestRef={focusRequest}
        onOpen={() => {
          onOpen?.();
          setOpen(true);
        }}
        onCollapse={() => {
          setOpen(false);
        }}
        actions={
          <button
            type="button"
            onClick={() => {
              focusRequest.current = true;
              setOpen(false);
            }}
          >
            Xong
          </button>
        }
      >
        <p>{TEXT}</p>
      </CatBubble>
    </>
  );
}

test('a caller opens and closes the bubble, and asks for focus', async () => {
  const user = userEvent.setup();
  render(<Controlled />);
  const cat = screen.getByRole('button', { name: 'Nhờ mèo' });
  expect(document.body).toHaveFocus();

  await user.click(screen.getByRole('button', { name: 'Hỏi mèo' }));
  expect(cat).not.toBeInTheDocument();
  expect(screen.getByText(TEXT).parentElement).toHaveFocus();

  await user.click(screen.getByRole('button', { name: 'Xong' }));
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Nhờ mèo' })).toHaveFocus();
});

test('a bubble opened by its caller alone leaves focus where it is', async () => {
  const user = userEvent.setup();
  render(<Controlled />);
  const other = screen.getByRole('button', { name: 'Mèo tự đến' });
  await user.click(other);
  expect(dialog()).toBeVisible();
  expect(other).toHaveFocus();
});

test('a controlled bubble still opens on a tap and collapses on Escape', async () => {
  const onOpen = vi.fn();
  const user = userEvent.setup();
  render(<Controlled onOpen={onOpen} />);
  await user.click(screen.getByRole('button', { name: 'Nhờ mèo' }));
  expect(onOpen).toHaveBeenCalledTimes(1);
  expect(dialog()).toContainElement(document.activeElement as HTMLElement);
  await user.keyboard('{Escape}');
  expect(screen.getByRole('button', { name: 'Nhờ mèo' })).toHaveFocus();
});

test('a bubble that first shows on request takes focus, once', () => {
  const focusRequest = { current: true };
  const { rerender } = render(
    <StrictMode>
      {bubble({ open: true, focusRequestRef: focusRequest })}
    </StrictMode>,
  );
  expect(screen.getByText(TEXT).parentElement).toHaveFocus();
  expect(focusRequest.current).toBe(false);

  screen.getByRole('button', { name: 'Có' }).focus();
  rerender(
    <StrictMode>
      {bubble({ open: true, focusRequestRef: focusRequest })}
    </StrictMode>,
  );
  expect(screen.getByRole('button', { name: 'Có' })).toHaveFocus();
});
