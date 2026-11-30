import { useEffect, useRef, useState, type ReactNode } from 'react';
import catUrl from './cat-placeholder.svg';
import styles from './CatBubble.module.css';

const LEAD = 'Bạn có biết?';
const DIALOG_LABEL = 'Mèo hỏi';
const OPEN_LABEL = 'Xem mèo hỏi gì';

export interface CatBubbleProps {
  /** What the cat says, under the "Bạn có biết?" line. */
  children: ReactNode;
  actions?: ReactNode;
  /**
   * Changes when the bubble moves to a new step; focus then moves to the
   * new text so it is read out and keyboard focus is not lost.
   */
  focusKey?: string;
  /** Called when the user collapses the bubble. */
  onCollapse?: () => void;
}

/**
 * The placeholder cat (P26) peeking in from the left edge with its speech
 * bubble (spec §6.7). Tapping the bubble text (not its buttons) or pressing
 * Escape collapses it to the cat alone; tapping the cat opens it again. The
 * bubble is non-modal: the page behind stays usable.
 */
export function CatBubble({
  children,
  actions,
  focusKey,
  onCollapse,
}: CatBubbleProps) {
  const [open, setOpen] = useState(true);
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

  const collapse = () => {
    pendingFocus.current = 'cat';
    setOpen(false);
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
        <img
          src={catUrl}
          alt=""
          width={96}
          height={96}
          className={styles.sprite}
        />
      </button>
    );
  }

  return (
    <>
      <img
        src={catUrl}
        alt=""
        width={96}
        height={96}
        className={`${styles.peek} ${styles.sprite}`}
      />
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
