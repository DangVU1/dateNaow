import spriteUrl from './cat-sprite.svg';
import styles from './CatSprite.module.css';

/** Which frame of the sprite sheet shows, and how it moves. */
export type CatPose = 'idle' | 'peek' | 'point';

export interface CatSpriteProps {
  pose: CatPose;
  /** `false` shows a still frame: no slide for `peek`, no blink for `idle`. */
  animate: boolean;
}

/**
 * The pixel cat, 96x96 (spec §6.7, P57). The sheet is one row of four 32x32
 * frames: idle, blink, index finger up, peeking. The artist's file replaces
 * it by changing the `spriteUrl` import only.
 *
 * Decoration: what the cat says is in the bubble. The stylesheet turns the
 * movement off under `prefers-reduced-motion`, whatever `animate` says.
 */
export function CatSprite({ pose, animate }: CatSpriteProps) {
  return (
    <span
      aria-hidden="true"
      data-pose={pose}
      data-motion={animate ? 'full' : 'none'}
      className={styles.sprite}
      style={{ backgroundImage: `url("${spriteUrl}")` }}
    />
  );
}
