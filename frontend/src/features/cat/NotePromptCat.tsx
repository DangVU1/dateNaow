import {
  useMutation,
  useQuery,
  useQueryClient,
  type QueryClient,
} from '@tanstack/react-query';
import { useEffect, useRef, useState } from 'react';
import { useNavigate } from 'react-router';
import { ApiError } from '../../shared/api/errors';
import type { NotePromptKind, NotePromptsDto } from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { partnerNotesQueryKey } from '../partner-notes/api';
import { wishesQueryKey } from '../wishes/api';
import {
  answerNotePrompt,
  getNotePrompts,
  NOTE_ANSWER_KEY,
  notePromptsQueryKey,
} from './api';
import { CatBubble } from './CatBubble';
import styles from './CatBubble.module.css';

const REFRESH_QUESTION =
  'Bạn vừa hủy liên kết. Bạn có muốn làm mới ghi chú không?';
const REFRESH_CONFIRM =
  "Làm mới sẽ xóa vĩnh viễn toàn bộ 'Về người ấy' và danh sách mong muốn của bạn. Không hoàn tác được đâu nhé.";
const REFRESH_DONE = 'Xong rồi! Ghi chú của bạn đã được làm mới.';
const UPDATE_QUESTION =
  'Bạn vừa liên kết với người mới. Bạn có muốn cập nhật ghi chú không?';
const ERROR_MESSAGE = 'Mèo chưa làm được, bạn thử lại nhé.';

interface Answer {
  kind: NotePromptKind;
  accept: boolean;
}

/** `answered`, or `gone` when the server had no such question pending. */
type Outcome = 'answered' | 'gone';

type Step = 'refresh' | 'confirm' | 'done' | 'update';

/** The question to ask first: `refresh` before `update` (P25). */
function firstPrompt(prompts: NotePromptKind[]): NotePromptKind | undefined {
  return prompts.includes('refresh') ? 'refresh' : prompts[0];
}

/**
 * Drops the answered question from the cache, then checks with the server.
 * A refetch already running is cancelled first, so its older answer cannot
 * bring the question back.
 */
async function removeCachedPrompt(
  queryClient: QueryClient,
  kind: NotePromptKind,
) {
  await queryClient.cancelQueries({ queryKey: notePromptsQueryKey });
  const current = queryClient.getQueryData<NotePromptsDto>(notePromptsQueryKey);
  if (current !== undefined) {
    queryClient.setQueryData<NotePromptsDto>(notePromptsQueryKey, {
      prompts: current.prompts.filter((k) => k !== kind),
    });
  }
  void queryClient.invalidateQueries({ queryKey: notePromptsQueryKey });
}

/**
 * Home page only: the cat asks about the user's notes after unlinking
 * (`refresh`) or linking with someone new (`update`), spec §6.2, P25.
 */
export function NotePromptCat({
  onGone,
  onHidden,
}: {
  /**
   * Called when the cat disappears while focus was inside it, so the page
   * can take focus instead of leaving it on `body`.
   */
  onGone?: () => void;
  /** Called every time the cat has nothing left to ask, wherever focus is. */
  onHidden?: () => void;
}) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const query = useQuery({
    queryKey: notePromptsQueryKey,
    queryFn: getNotePrompts,
    // `CatHost` has just asked for them.
    refetchOnMount: false,
  });
  const [confirming, setConfirming] = useState(false);
  // Kept after the prompts refetch to empty, until the user dismisses it.
  const [done, setDone] = useState(false);

  const answer = useMutation({
    mutationKey: NOTE_ANSWER_KEY,
    mutationFn: async ({ kind, accept }: Answer): Promise<Outcome> => {
      try {
        await answerNotePrompt(kind, accept);
        return 'answered';
      } catch (err) {
        // 404: already answered (another device); nothing left to do here.
        if (err instanceof ApiError && err.status === 404) return 'gone';
        throw err;
      }
    },
    onSuccess: async (outcome, { kind, accept }) => {
      setConfirming(false);
      if (kind === 'refresh' && accept) {
        // Reloaded even on 404: another device may have just refreshed.
        void queryClient.invalidateQueries({ queryKey: partnerNotesQueryKey });
        void queryClient.invalidateQueries({ queryKey: wishesQueryKey });
        // Only this request's own deletion is reported as done.
        if (outcome === 'answered') setDone(true);
      }
      await removeCachedPrompt(queryClient, kind);
      if (kind === 'update' && accept) {
        // The notes page then links to the wish list too (P25).
        void navigate('/partner-notes?from=update');
      }
    },
  });

  const kind =
    query.data === undefined ? undefined : firstPrompt(query.data.prompts);
  const visible = done || kind !== undefined;

  // A new question always starts at its first step.
  const [shownKind, setShownKind] = useState(kind);
  if (shownKind !== kind) {
    setShownKind(kind);
    setConfirming(false);
  }

  // When the cat goes away (last answer, or done message dismissed), the
  // focused element went with it: hand focus to the page. A background
  // refetch never steals focus from elsewhere, as focus is not on `body`.
  const wasVisible = useRef(visible);
  useEffect(() => {
    if (wasVisible.current && !visible) {
      if (document.activeElement === document.body) onGone?.();
      onHidden?.();
    }
    wasVisible.current = visible;
  }, [visible, onGone, onHidden]);

  if (!visible) return null;

  const step: Step = done
    ? 'done'
    : kind === 'refresh'
      ? confirming
        ? 'confirm'
        : 'refresh'
      : 'update';

  const send = (accept: boolean) => {
    if (answer.isPending || kind === undefined) return;
    answer.mutate({ kind, accept });
  };
  // Only a finished error is cleared: `reset()` on a running mutation would
  // drop `isPending` and allow a second request.
  const clearError = () => {
    if (answer.isError) answer.reset();
  };
  const choice = (label: string, onClick: () => void, secondary = false) => (
    <Button
      variant={secondary ? 'secondary' : 'primary'}
      aria-disabled={answer.isPending}
      onClick={() => {
        if (!answer.isPending) onClick();
      }}
    >
      {label}
    </Button>
  );

  const text = {
    refresh: REFRESH_QUESTION,
    confirm: REFRESH_CONFIRM,
    done: REFRESH_DONE,
    update: UPDATE_QUESTION,
  }[step];

  // Buttons are never `disabled` while sending: that would drop keyboard
  // focus to the page. Clicks are ignored while a request runs.
  const actions =
    step === 'refresh' ? (
      <>
        {choice('Có, làm mới', () => {
          clearError();
          setConfirming(true);
        })}
        {choice('Không, giữ nguyên', () => send(false), true)}
      </>
    ) : step === 'confirm' ? (
      <>
        {choice('Xóa hết', () => send(true))}
        {choice(
          'Thôi, giữ lại',
          () => {
            clearError();
            setConfirming(false);
          },
          true,
        )}
      </>
    ) : step === 'update' ? (
      <>
        {choice('Có', () => send(true))}
        {choice('Không', () => send(false), true)}
      </>
    ) : undefined;

  return (
    <CatBubble
      focusKey={step}
      actions={actions}
      onCollapse={
        step === 'done'
          ? () => {
              setDone(false);
            }
          : undefined
      }
    >
      <p>{text}</p>
      {/* Always in the tree so the error is announced when it appears. */}
      <p role="alert" className={styles.error}>
        {answer.isError ? ERROR_MESSAGE : null}
      </p>
    </CatBubble>
  );
}
