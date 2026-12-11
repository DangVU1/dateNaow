import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useRef, type KeyboardEvent } from 'react';
import type { ChatItemDto, PendingPickDto } from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { DATE_PLAN_LISTS_KEY, respondToPick } from './api';
import { datePlanErrorMessage, isPickAlreadySettled } from './messages';
import { PlaceCard } from './PlaceCard';
import { reloadPlanAfterConflict, storePlan } from './planCache';
import styles from './PickOverlay.module.css';

const PICK_QUESTION = 'Người ấy muốn đi chỗ này 💕';
const NO = '✕ Không';
const YES = '♥ Chọn';

const FOCUSABLE =
  'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])';

/**
 * The partner's proposed place, popping up over a dimmed page (P36, P37):
 * ♥ confirms it, ✕ declines it. Escape only closes the dialog: the pick
 * stays pending and the card in the chat offers "Xem lại". Focus starts on
 * ✕ (the safe answer) and stays inside until the dialog closes; it then
 * goes back where it was, or to `fallbackFocus` when that is gone (or was
 * the page itself, as on first load).
 *
 * A place an admin hid meanwhile cannot be confirmed: ♥ is not offered and
 * a ♥ that races the hiding gets 409 `place_unavailable`, while ✕ keeps
 * working (the pick stays pending until it is declined or withdrawn).
 */
export function PickOverlay({
  planId,
  pick,
  item,
  onDismiss,
  fallbackFocus,
}: {
  planId: string;
  pick: PendingPickDto;
  /** The proposed place card. */
  item: ChatItemDto;
  /** Escape: close without answering. */
  onDismiss: () => void;
  /** Focuses something sensible on the page once the dialog is gone. */
  fallbackFocus: () => void;
}) {
  const queryClient = useQueryClient();
  const titleId = useId();
  const nameId = useId();
  const dialogRef = useRef<HTMLDivElement>(null);
  const available = item.place === null || item.place.available;

  const answer = useMutation({
    mutationFn: (accept: boolean) => respondToPick(planId, pick.id, accept),
    // The answer is the new plan: no pending pick, perhaps a chosen place.
    // The page then closes this dialog.
    onSuccess: async (plan, accept) => {
      await storePlan(queryClient, planId, () => plan);
      if (accept) {
        void queryClient.invalidateQueries({ queryKey: DATE_PLAN_LISTS_KEY });
      }
    },
    onError: async (err) => {
      // Withdrawn or answered meanwhile: nothing left to answer.
      if (isPickAlreadySettled(err)) {
        await storePlan(queryClient, planId, (plan) =>
          plan.pending_pick?.id === pick.id
            ? { ...plan, pending_pick: null }
            : plan,
        );
        return;
      }
      // 409 `place_unavailable` (the pick stays: ♥ disappears on reload)
      // or `plan_closed` (the page turns read-only and drops the dialog).
      reloadPlanAfterConflict(queryClient, planId, err);
    },
  });
  const answering = answer.isPending;

  // The newest callback, for the cleanup below (which runs once).
  const fallbackRef = useRef(fallbackFocus);
  useEffect(() => {
    fallbackRef.current = fallbackFocus;
  });

  // Remember what had focus, to give it back when the dialog goes.
  useEffect(() => {
    const previous = document.activeElement;
    return () => {
      if (
        previous instanceof HTMLElement &&
        previous !== document.body &&
        previous.isConnected
      ) {
        previous.focus();
      } else {
        fallbackRef.current();
      }
    };
  }, []);

  // Focus moved outside by any other means (a script, a screen reader)
  // comes back to ✕.
  useEffect(() => {
    const onFocusIn = (event: FocusEvent) => {
      const dialog = dialogRef.current;
      // Gone already: the dialog is closing.
      if (dialog === null || !dialog.isConnected) return;
      if (event.target instanceof Node && dialog.contains(event.target)) {
        return;
      }
      dialog.querySelector<HTMLElement>('[data-safe]')?.focus();
    };
    document.addEventListener('focusin', onFocusIn);
    return () => {
      document.removeEventListener('focusin', onFocusIn);
    };
  }, []);

  // On open, and whenever focus left the dialog (e.g. ♥ went away after a
  // reload), put it on ✕: the dialog is modal.
  useEffect(() => {
    const dialog = dialogRef.current;
    if (dialog !== null && !dialog.contains(document.activeElement)) {
      dialog.querySelector<HTMLElement>('[data-safe]')?.focus();
    }
  });

  const send = (accept: boolean) => {
    if (answering || (accept && !available)) return;
    if (answer.isError) answer.reset();
    answer.mutate(accept);
  };

  /**
   * Escape closes without answering (not while an answer is being sent: a
   * dialog opened again would allow a second, conflicting one); Tab stays
   * inside the dialog.
   */
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      if (!answering) onDismiss();
      return;
    }
    if (event.key !== 'Tab') return;
    const focusable = Array.from(
      dialogRef.current?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? [],
    );
    const first = focusable.at(0);
    const last = focusable.at(-1);
    if (first === undefined || last === undefined) return;
    if (document.activeElement === dialogRef.current) {
      // The dialog itself has focus (its text was tapped).
      event.preventDefault();
      (event.shiftKey ? last : first).focus();
    } else if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  };

  const message =
    answer.error === null || isPickAlreadySettled(answer.error)
      ? null
      : datePlanErrorMessage(answer.error);

  return (
    <div className={styles.backdrop}>
      <div
        ref={dialogRef}
        role="alertdialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={nameId}
        // A tap on its text keeps focus in the dialog.
        tabIndex={-1}
        className={styles.dialog}
        onKeyDown={onKeyDown}
      >
        <p id={titleId} className={styles.title}>
          {PICK_QUESTION}
        </p>
        <PlaceCard place={item.place} custom={item.custom} nameId={nameId} />
        <p role="alert" className={styles.error}>
          {message}
        </p>
        <div className={styles.actions}>
          <Button
            variant="secondary"
            data-safe=""
            aria-disabled={answering}
            onClick={() => {
              send(false);
            }}
          >
            {NO}
          </Button>
          {available && (
            <Button
              aria-disabled={answering}
              onClick={() => {
                send(true);
              }}
            >
              {YES}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
