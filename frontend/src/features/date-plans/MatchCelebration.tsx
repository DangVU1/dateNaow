import { useEffect, useState, type CSSProperties } from 'react';
import type { DatePlanDto } from '../../shared/api/types';
import styles from './MatchCelebration.module.css';

const TEXT = 'Chốt kèo! 🎉';
/** "Chốt kèo!" stays this long, then fades out (P37). */
const SHOW_MS = 1600;
const FADE_MS = 300;
const HEART_COUNT = 8;
/** Hearts start 0-300 ms apart (P37). */
const HEART_STAGGER_MS = 300;
/** How far apart the hearts rise, in px, from the left one to the right. */
const HEART_SPREAD_PX = 168;

/** The hearts' start delay and sideways offset, the same every time. */
const HEARTS = Array.from({ length: HEART_COUNT }, (_, index) => {
  const share = index / (HEART_COUNT - 1);
  // Alternating sides, so neighbours in time are apart on screen.
  const side = index % 2 === 0 ? share : 1 - share;
  return {
    delay: `${String(Math.round(share * HEART_STAGGER_MS))}ms`,
    x: `${String(Math.round((side - 0.5) * HEART_SPREAD_PX))}px`,
  };
});

function prefersReducedMotion(): boolean {
  return (
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

/** What decides whether a change of the plan is a new match. */
interface Snapshot {
  planId: string;
  confirmedId: string | null;
  pending: boolean;
}

function snapshot(plan: DatePlanDto): Snapshot {
  return {
    planId: plan.id,
    confirmedId: plan.confirmed_item_id,
    pending: plan.pending_pick !== null,
  };
}

function confirmedName(plan: DatePlanDto): string {
  const item = plan.items.find((line) => line.id === plan.confirmed_item_id);
  return item?.place?.name ?? item?.custom?.name ?? 'chỗ này';
}

interface Celebration {
  /** Restarts the animation for a newer match. */
  key: number;
  name: string;
  reduced: boolean;
}

/**
 * "Chốt kèo! 🎉" with 8 rising hearts (P37) when the plan gets a new
 * confirmed place right after a pending pick: on the side that pressed ♥
 * (from the answer) and on the proposer's (from the reload the socket
 * triggers). Not on the first render: an older match is not celebrated
 * again. With reduced motion only the text fades in and out.
 *
 * The animation is decorative and hidden from screen readers; the live
 * region, always rendered, says "Đã chốt {place}" instead.
 */
export function MatchCelebration({ plan }: { plan: DatePlanDto }) {
  const [seen, setSeen] = useState(() => snapshot(plan));
  const [shown, setShown] = useState<Celebration | null>(null);
  const [fading, setFading] = useState(false);

  // Compared with the previous plan while rendering (not in an effect), so
  // the celebration appears in the same render as the confirmed card.
  const current = snapshot(plan);
  if (
    current.planId !== seen.planId ||
    current.confirmedId !== seen.confirmedId ||
    current.pending !== seen.pending
  ) {
    setSeen(current);
    const newMatch =
      current.planId === seen.planId &&
      seen.pending &&
      current.confirmedId !== null &&
      current.confirmedId !== seen.confirmedId;
    if (newMatch) {
      setShown({
        key: (shown?.key ?? 0) + 1,
        name: confirmedName(plan),
        reduced: prefersReducedMotion(),
      });
      setFading(false);
    }
  }

  useEffect(() => {
    if (shown === null) return;
    const fade = setTimeout(() => {
      setFading(true);
    }, SHOW_MS);
    const end = setTimeout(() => {
      setShown(null);
      setFading(false);
    }, SHOW_MS + FADE_MS);
    return () => {
      clearTimeout(fade);
      clearTimeout(end);
    };
  }, [shown]);

  return (
    <>
      <p aria-live="polite" className={styles.srOnly}>
        {shown === null ? '' : `Đã chốt ${shown.name}`}
      </p>
      {shown !== null && (
        <div
          key={shown.key}
          aria-hidden="true"
          data-celebration=""
          data-phase={fading ? 'fade' : 'show'}
          data-motion={shown.reduced ? 'reduced' : 'full'}
          className={[
            styles.layer,
            shown.reduced ? styles.reduced : null,
            fading ? styles.fading : null,
          ]
            .filter(Boolean)
            .join(' ')}
        >
          <p className={styles.text}>{TEXT}</p>
          {!shown.reduced &&
            HEARTS.map((heart, index) => (
              <span
                key={index}
                data-heart=""
                aria-hidden="true"
                className={styles.heart}
                style={
                  {
                    '--delay': heart.delay,
                    '--x': heart.x,
                  } as CSSProperties
                }
              >
                ♥
              </span>
            ))}
        </div>
      )}
    </>
  );
}
