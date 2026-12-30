import { useQuery, useQueryClient } from '@tanstack/react-query';
import {
  useCallback,
  useImperativeHandle,
  useRef,
  useState,
  type Ref,
} from 'react';
import { getNotePrompts, NOTE_ANSWER_KEY, notePromptsQueryKey } from './api';
import { GiftCat, type GiftCatHandle } from './GiftCat';
import type { GiftPlan } from './giftFlow';
import { NotePromptCat } from './NotePromptCat';

export type CatHandle = GiftCatHandle;

interface HomeProps {
  context: 'home';
  /** The last note question is gone while focus was in it (see its cat). */
  onNotesGone?: () => void;
  ref?: Ref<CatHandle>;
}

interface DatePlanProps {
  context: 'date_plan';
  plan: GiftPlan;
  /** `true` while a dialog covers the page; the cat keeps its place. */
  hidden?: boolean;
  ref?: Ref<CatHandle>;
}

/** An answer about note questions older than this is checked again. */
const NOTES_FRESH_MS = 5_000;

/** The cat of a page (P52, P57): always there, one bubble at a time. */
export function CatHost(props: HomeProps | DatePlanProps) {
  if (props.context === 'home') return <HomeCat {...props} />;
  const { plan, hidden, ref } = props;
  // Another plan is another visit.
  return <GiftCat key={plan.id} plan={plan} mayAsk hidden={hidden} ref={ref} />;
}

/**
 * The note questions of plan 2 come first. Each of the two cats waits for
 * the next visit once the other one has spoken in this one:
 * - after a note question the server is not asked what to say, since it would
 *   count a reminder as shown while "Có" leaves the page;
 * - a gift bubble is not replaced by a note question that loads late, and one
 *   that arrives during a note question waits behind it.
 */
function HomeCat({ onNotesGone, ref }: Omit<HomeProps, 'context'>) {
  const queryClient = useQueryClient();
  const notes = useQuery({
    queryKey: notePromptsQueryKey,
    queryFn: getNotePrompts,
  });
  const pending = (notes.data?.prompts.length ?? 0) > 0;
  const [giftUsed, setGiftUsed] = useState(false);
  // From the first question until its cat is gone, "done" message included.
  const [notesTurn, setNotesTurn] = useState(false);
  const [notesSeen, setNotesSeen] = useState(false);
  if (pending && !giftUsed && !notesTurn) {
    setNotesTurn(true);
    setNotesSeen(true);
  }
  const endNotesTurn = useCallback(() => {
    setNotesTurn(false);
  }, []);

  const giftRef = useRef<CatHandle>(null);
  useImperativeHandle(ref, () => ({
    ask: () => {
      // The note cat still has to say how its answer went.
      if (queryClient.isMutating({ mutationKey: NOTE_ANSWER_KEY }) > 0) return;
      giftRef.current?.ask();
    },
  }));

  /**
   * A tab opened in the background may be looked at long after the questions
   * were loaded; TanStack Query then loads them at the same moment.
   */
  const noNotesPending = async () => {
    const { prompts } = await queryClient.fetchQuery({
      queryKey: notePromptsQueryKey,
      queryFn: getNotePrompts,
      staleTime: NOTES_FRESH_MS,
    });
    return prompts.length === 0;
  };

  const showNotes = notesTurn && !giftUsed;
  return (
    <>
      {showNotes && (
        <NotePromptCat onGone={onNotesGone} onHidden={endNotesTurn} />
      )}
      <GiftCat
        // An answer of this visit, not an older one still in the cache.
        mayAsk={notes.isFetchedAfterMount && !pending && !notesSeen}
        checkBeforeAsk={noNotesPending}
        hidden={showNotes}
        onUsed={() => {
          setGiftUsed(true);
        }}
        ref={giftRef}
      />
    </>
  );
}
