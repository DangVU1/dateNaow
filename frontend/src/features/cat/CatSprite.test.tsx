import { render } from '@testing-library/react';
import { CatSprite, type CatPose } from './CatSprite';
import styles from './CatSprite.module.css';
import { applyStyles, keyframes, removeStyles } from '../../test/moduleStyles';

const FILE = 'features/cat/CatSprite.module.css';

function renderSprite(pose: CatPose, animate = true) {
  const { container } = render(<CatSprite pose={pose} animate={animate} />);
  const sprite = container.firstElementChild;
  if (sprite === null) throw new Error('no sprite');
  return { sprite, css: getComputedStyle(sprite) };
}

afterEach(removeStyles);

test('sprite shows the frame for each pose at 96px with pixelated rendering', async () => {
  await applyStyles(FILE, styles);
  // One row of 32px frames shown three times as large: 96px apart.
  const frames: [CatPose, string][] = [
    ['idle', '0px 0px'],
    ['point', '-192px 0px'],
    ['peek', '-288px 0px'],
  ];
  for (const [pose, position] of frames) {
    const { sprite, css } = renderSprite(pose);
    expect(sprite).toHaveAttribute('data-pose', pose);
    expect(css.backgroundPosition).toBe(position);
    expect(css.backgroundImage).toMatch(/cat-sprite\.(svg|png)/);
    expect(css.backgroundSize).toBe('384px 96px');
    expect(css.imageRendering).toBe('pixelated');
    expect(css.display).toBe('block');
    expect(css.width).toBe('96px');
    expect(css.height).toBe('96px');
  }
});

test('sprite is decoration only', () => {
  const { sprite } = renderSprite('idle');
  expect(sprite).toHaveAttribute('aria-hidden', 'true');
  expect(sprite).toBeEmptyDOMElement();
});

test('peek slides in from the left edge in 400 ms, ease-out', async () => {
  const sheet = await applyStyles(FILE, styles);
  const { css } = renderSprite('peek');
  expect(css.animationDuration).toBe('0.4s');
  expect(css.animationTimingFunction).toBe('ease-out');
  expect(css.animationIterationCount).toBe('1');
  // `translate`, not `transform`: the tilt of the cat stays as it is.
  const steps = keyframes(sheet, css.animationName);
  expect(Object.keys(steps)).toEqual(['0%']);
  expect(steps['0%'].getPropertyValue('translate')).toBe('-100%');
  expect(steps['0%'].transform).toBe('');
});

test('idle blinks for 150 ms every 4 s', async () => {
  const sheet = await applyStyles(FILE, styles);
  const { css } = renderSprite('idle');
  expect(css.animationDuration).toBe('4s');
  expect(css.animationTimingFunction).toBe('steps(1)');
  expect(css.animationIterationCount).toBe('infinite');
  const steps = keyframes(sheet, css.animationName);
  // Each step holds until the next one: 96.25% to 100% of 4 s is 150 ms.
  expect(Object.keys(steps)).toEqual(['0%', '96.25%']);
  expect(steps['0%'].backgroundPosition).toBe('0px 0px');
  expect(steps['96.25%'].backgroundPosition).toBe('-96px 0px');
});

test('point holds still', async () => {
  await applyStyles(FILE, styles);
  expect(renderSprite('point').css.animationName).toBe('none');
});

test('reduced motion turns off slide and blink', async () => {
  await applyStyles(FILE, styles, { reducedMotion: true });
  for (const pose of ['peek', 'idle'] as const) {
    const { sprite, css } = renderSprite(pose);
    // The stylesheet alone does it, whatever the component was told.
    expect(sprite).toHaveAttribute('data-motion', 'full');
    expect(css.animationName).toBe('none');
  }
  // The still frames stay.
  expect(renderSprite('peek').css.backgroundPosition).toBe('-288px 0px');
});

test('without animate the sprite is a still frame', async () => {
  await applyStyles(FILE, styles);
  for (const pose of ['peek', 'idle'] as const) {
    const { sprite, css } = renderSprite(pose, false);
    expect(sprite).toHaveAttribute('data-motion', 'none');
    expect(css.animationName).toBe('none');
  }
});
