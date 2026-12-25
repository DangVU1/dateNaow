import { useEffect, useRef, useState, type ReactNode } from 'react';
import styles from './CatBubble.module.css';
import { CatSprite, type CatPose } from './CatSprite';

const LEAD = 'Bạn có biết?';
const DIALOG_LABEL = 'Mèo hỏi';
const OPEN_LABEL = 'Xem mèo hỏi gì';
/** How long the cat slides in; the same as `slide-in` in CatSprite's CSS. */
const PEEK_MS = 400;

function prefersReducedMotion(): boolean {
  return (
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

export interface CatBubbleProps {
  /** What the cat says, under the "Bạn có biết?" line. */
  children: ReactNode;
  actions?: ReactNode;
  /**
   * `false` shows the cat alone until it is tapped. Read on the first mount
   * only: afterwards the user decides. Default `true`.
   */
  initiallyOpen?: boolean;
  /**
   * Changes when the bubble moves to a new step; focus then moves to the
   * new text so it is read out and keyboard focus is not lost.
   */
  focusKey?: string;
  /** Called when the user collapses the bubble. */
  onCollapse?: () => void;
}

/**
 * The cat peeking in from the left edge with its speech bubble (spec §6.7,
 * P57). It slides in once, when it first appears with the bubble open, then
 * points while the bubble is open and blinks while collapsed. To slide in
 * with a new bubble, remount it with a new `key`.
 *
 * Tapping the bubble text (not its buttons) or pressing Escape collapses it
 * to the cat alone; tapping the cat opens it again. The bubble is non-modal:
 * the page behind stays usable.
 */
export function CatBubble({
  children,
  actions,
  initiallyOpen = true,
  focusKey,
  onCollapse,
}: CatBubbleProps) {
  const [open, setOpen] = useState(initiallyOpen);
  const [peeking, setPeeking] = useState(
    () => initiallyOpen && !prefersReducedMotion(),
  );
  const textRef = useRef<HTMLDivElement>(null);
  const catButtonRef = useRef<HTMLButtonElement>(null);
  // Where focus goes after the next render, set by the user's own actions so
  // the cat never takes focus when the page first loads.
  const pendingFocus = useRef<'text' | 'cat' | null>(null);
  const lastFocusKey = useRef(focusKey);

  useEffect(() => {
    if (lastFocusKey.current !== focusKey) {
      lastFocusKey.current = focusKey;
      if (open) pendingFocus.current = 'text';
    }
    const target = pendingFocus.current;
    pendingFocus.current = null;
    if (target === 'text') textRef.current?.focus();
    else if (target === 'cat') catButtonRef.current?.focus();
  }, [open, focusKey]);

  // A timer, not `animationend`: that never fires when the stylesheet turns
  // the slide off.
  useEffect(() => {
    if (!peeking) return;
    const timer = setTimeout(() => {
      setPeeking(false);
    }, PEEK_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [peeking]);

  const pose: CatPose = !open ? 'idle' : peeking ? 'peek' : 'point';

  const collapse = () => {
    pendingFocus.current = 'cat';
    setOpen(false);
    setPeeking(false);
    onCollapse?.();
  };

  if (!open) {
    return (
      <button
        ref={catButtonRef}
        type="button"
        aria-label={OPEN_LABEL}
        className={`${styles.peek} ${styles.catButton}`}
        onClick={() => {
          pendingFocus.current = 'text';
          setOpen(true);
        }}
      >
        <CatSprite pose={pose} animate />
      </button>
    );
  }

  return (
    <>
      <div className={`${styles.peek} ${styles.decoration}`}>
        <CatSprite pose={pose} animate />
      </div>
      {/* Non-modal, so no `aria-modal` and no focus trap. */}
      <div
        role="dialog"
        aria-label={DIALOG_LABEL}
        className={styles.bubble}
        onKeyDown={(event) => {
          if (event.key !== 'Escape') return;
          event.preventDefault();
          collapse();
        }}
      >
        {/* Tapping the text collapses the bubble; Escape does it from the
            keyboard. */}
        <div
          ref={textRef}
          tabIndex={-1}
          className={styles.text}
          onClick={collapse}
        >
          <p className={styles.lead}>{LEAD}</p>
          {children}
        </div>
        {actions !== undefined && (
          <div className={styles.actions}>{actions}</div>
        )}
      </div>
    </>
  );
}
