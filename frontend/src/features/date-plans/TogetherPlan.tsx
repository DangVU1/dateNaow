import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef, useState, type ReactNode, type Ref } from 'react';
import type {
  ChatItemDto,
  DatePlanDto,
  PendingPickDto,
  QuickReplyCode,
} from '../../shared/api/types';
import { isNotFound } from '../../shared/api/errors';
import { Button } from '../../shared/ui/Button';
import { CatHost, type CatHandle } from '../cat/CatHost';
import { AddPlaceSheet } from './AddPlaceSheet';
import {
  addChatItem,
  proposePick,
  suggestionsQueryKey,
  withdrawPick,
} from './api';
import { ChatBar } from './ChatBar';
import { LocationPrompt } from './LocationPrompt';
import { MatchCelebration } from './MatchCelebration';
import { datePlanErrorMessage, systemLineText } from './messages';
import { PickOverlay } from './PickOverlay';
import { PlaceCard } from './PlaceCard';
import { reloadPlanAfterConflict, storePlan, withChatItem } from './planCache';
import { QUICK_REPLIES, quickReplyText } from './quickReplies';
import { useDatePlanSocket } from './useDatePlanSocket';
import styles from './DatePlan.module.css';

const PICK = 'Chọn chỗ này';
const ADD_PLACE = '+ Thêm chỗ';
const EMPTY_CHAT = 'Chưa có chỗ nào trong khung chat.';
const WITHDRAW = 'Rút lại';
const REVIEW = 'Xem lại';
const SUGGEST_GIFT = 'Gợi ý quà';

/** The pick buttons' text while a pick waits for an answer. */
function waitingText(pending: PendingPickDto): string {
  return pending.proposed_by === 'me'
    ? 'Đang chờ người ấy…'
    : 'Đang chờ bạn trả lời…';
}

/**
 * The line on the proposed card: the proposer waits; the partner is asked,
 * or reminded once they closed the dialog without answering.
 */
function pendingNote(pending: PendingPickDto, dismissed: boolean): string {
  if (pending.proposed_by === 'me') return 'Đang chờ người ấy…';
  return dismissed ? 'Bạn chưa trả lời' : 'Người ấy muốn đi chỗ này 💕';
}

/** True for a chat line that can be shown as a place card. */
function isPlaceCard(item: ChatItemDto | undefined): item is ChatItemDto {
  return (
    item !== undefined &&
    item.kind === 'place' &&
    (item.place !== null || item.custom !== null)
  );
}

/**
 * A together plan (P35, P36): the chat bar, the user's location, the chat
 * of place cards, quick replies and system lines, and the bar to add more.
 * `closed` says why the plan is read-only, or is `null` while it is open.
 *
 * A pick of the partner pops up as `PickOverlay` (also on first load: the
 * partner may have proposed while this user was away); the proposer can
 * "Rút lại". A new match is celebrated on both phones (`MatchCelebration`),
 * and the page follows the partner's changes over the WebSocket while the
 * plan is open.
 */
export function TogetherPlan({
  plan,
  closed,
}: {
  plan: DatePlanDto;
  closed: string | null;
}) {
  const queryClient = useQueryClient();
  const readOnly = closed !== null;
  const [sheetOpen, setSheetOpen] = useState(false);
  const addArea = useRef<HTMLDivElement>(null);
  const chatRef = useRef<HTMLOListElement>(null);
  const returnFocus = useRef(false);
  const catRef = useRef<CatHandle>(null);
  // The partner's pick whose dialog was closed with Escape (still pending).
  // An id, so a newer pick opens the dialog again.
  const [dismissedPickId, setDismissedPickId] = useState<string | null>(null);

  useDatePlanSocket(plan.id, !readOnly);

  /**
   * After the pick dialog closed with nothing to give focus back to: the
   * button on that card ("Xem lại", "Chọn chỗ này"…), else "+ Thêm chỗ".
   */
  const focusAfterPick = (itemId: string) => {
    const line = Array.from(
      chatRef.current?.querySelectorAll<HTMLElement>('[data-item-id]') ?? [],
    ).find((element) => element.dataset.itemId === itemId);
    const target =
      line?.querySelector('button') ?? addArea.current?.querySelector('button');
    target?.focus();
  };

  const pending = plan.pending_pick;
  const pendingItem =
    pending === null
      ? undefined
      : plan.items.find((item) => item.id === pending.item_id);
  // Waits while the add sheet is open (one modal at a time); it pops up
  // once the sheet closes.
  const overlayPick =
    !readOnly &&
    !sheetOpen &&
    pending !== null &&
    pending.proposed_by === 'partner' &&
    pending.id !== dismissedPickId &&
    isPlaceCard(pendingItem)
      ? { pick: pending, item: pendingItem }
      : null;
  const overlayOpen = overlayPick !== null;

  useEffect(() => {
    if (sheetOpen || !returnFocus.current) return;
    returnFocus.current = false;
    // The pick dialog has focus if it opened as the sheet closed.
    if (overlayOpen) return;
    addArea.current?.querySelector('button')?.focus();
  }, [sheetOpen, overlayOpen]);

  // The suggestions depend on the time and the outing budget (#46). Either
  // may change by a reload (the partner edited it), not only by this
  // user's own edit; other reloads leave the suggestions alone, since each
  // call counts against a limit (P44).
  const terms = useRef({
    id: plan.id,
    startsAt: plan.starts_at,
    outing: plan.outing_budget_vnd,
  });
  useEffect(() => {
    const last = terms.current;
    terms.current = {
      id: plan.id,
      startsAt: plan.starts_at,
      outing: plan.outing_budget_vnd,
    };
    if (
      last.id === plan.id &&
      (last.startsAt !== plan.starts_at ||
        last.outing !== plan.outing_budget_vnd)
    ) {
      // Not cancelling a fetch already started by the user's own edit.
      void queryClient.invalidateQueries(
        { queryKey: suggestionsQueryKey(plan.id) },
        { cancelRefetch: false },
      );
    }
  }, [plan.id, plan.starts_at, plan.outing_budget_vnd, queryClient]);

  const pick = useMutation({
    mutationFn: (itemId: string) => proposePick(plan.id, itemId),
    onSuccess: async (pending) => {
      await storePlan(queryClient, plan.id, (current) => ({
        ...current,
        pending_pick: pending,
      }));
    },
    onError: (err) => {
      reloadPlanAfterConflict(queryClient, plan.id, err);
    },
  });

  const reply = useMutation({
    // Only the code is sent; the text lives in the app (P35).
    mutationFn: (code: QuickReplyCode) =>
      addChatItem(plan.id, { quick_code: code }),
    onSuccess: async (item) => {
      await storePlan(queryClient, plan.id, (current) =>
        withChatItem(current, item),
      );
    },
    onError: (err) => {
      reloadPlanAfterConflict(queryClient, plan.id, err);
    },
  });

  /** The plan without `pickId` pending (it was withdrawn or answered). */
  const clearPick = (pickId: string) =>
    storePlan(queryClient, plan.id, (current) =>
      current.pending_pick?.id === pickId
        ? { ...current, pending_pick: null }
        : current,
    );

  const withdraw = useMutation({
    mutationFn: (pickId: string) => withdrawPick(plan.id, pickId),
    onSuccess: async (_, pickId) => {
      await clearPick(pickId);
    },
    onError: async (err, pickId) => {
      // Already answered or withdrawn: the same outcome.
      if (isNotFound(err)) {
        await clearPick(pickId);
        return;
      }
      reloadPlanAfterConflict(queryClient, plan.id, err);
    },
  });

  const pickLocked = plan.pending_pick !== null || pick.isPending;

  /** Clears the errors of the other actions before a new one. */
  const resetErrors = () => {
    if (pick.isError) pick.reset();
    if (reply.isError) reply.reset();
    if (withdraw.isError) withdraw.reset();
  };

  const proposeItem = (itemId: string) => {
    if (pickLocked) return;
    resetErrors();
    pick.mutate(itemId);
  };

  const sendReply = (code: QuickReplyCode) => {
    if (reply.isPending) return;
    resetErrors();
    reply.mutate(code);
  };

  const withdrawOwnPick = (pickId: string) => {
    if (withdraw.isPending) return;
    resetErrors();
    withdraw.mutate(pickId);
  };

  const withdrawError =
    withdraw.error !== null && !isNotFound(withdraw.error)
      ? withdraw.error
      : null;
  const failed = pick.error ?? reply.error ?? withdrawError;
  const message = failed === null ? null : datePlanErrorMessage(failed);

  const pickAction = (item: ChatItemDto) => {
    if (readOnly) return null;
    // The proposed card: "Rút lại" for the proposer, "Xem lại" (the
    // dialog again) for the partner. Also on a place hidden meanwhile, so
    // the pick can still be ended.
    if (pending !== null && pending.item_id === item.id) {
      if (pending.proposed_by === 'me') {
        return (
          <Button
            variant="secondary"
            aria-disabled={withdraw.isPending}
            onClick={() => {
              withdrawOwnPick(pending.id);
            }}
          >
            {WITHDRAW}
          </Button>
        );
      }
      return (
        <Button
          variant="secondary"
          onClick={() => {
            setDismissedPickId(null);
          }}
        >
          {REVIEW}
        </Button>
      );
    }
    if (item.id === plan.confirmed_item_id) return null;
    // A place hidden by an admin cannot be picked (P35).
    if (item.place !== null && !item.place.available) return null;
    return (
      <Button
        aria-disabled={pickLocked}
        onClick={() => {
          proposeItem(item.id);
        }}
      >
        {pending === null ? PICK : waitingText(pending)}
      </Button>
    );
  };

  return (
    <>
      <ChatBar plan={plan} closed={closed} />
      {!readOnly && (
        <div className={styles.giftAsk}>
          <Button
            variant="secondary"
            className={styles.smallButton}
            onClick={() => {
              catRef.current?.ask();
            }}
          >
            {SUGGEST_GIFT}
          </Button>
        </div>
      )}
      {!readOnly && (
        <LocationPrompt
          planId={plan.id}
          myLocationSet={plan.my_location_set}
          partnerLocationSet={plan.partner_location_set}
        />
      )}
      <ChatLines
        listRef={chatRef}
        plan={plan}
        pickAction={pickAction}
        dismissedPickId={dismissedPickId}
      />
      {!readOnly && (
        <div className={styles.bottomBar}>
          <p role="alert" className={styles.error}>
            {message}
          </p>
          <div
            role="group"
            aria-label="Câu nhắn nhanh"
            className={styles.quickReplies}
          >
            {QUICK_REPLIES.map((quick) => (
              <Button
                key={quick.code}
                variant="secondary"
                className={styles.chip}
                aria-disabled={reply.isPending}
                onClick={() => {
                  sendReply(quick.code);
                }}
              >
                {quick.text}
              </Button>
            ))}
          </div>
          <div ref={addArea}>
            <Button
              onClick={() => {
                setSheetOpen(true);
              }}
            >
              {ADD_PLACE}
            </Button>
          </div>
        </div>
      )}
      {sheetOpen && !readOnly && (
        <AddPlaceSheet
          plan={plan}
          onClose={() => {
            returnFocus.current = true;
            setSheetOpen(false);
          }}
        />
      )}
      {overlayPick !== null && (
        <PickOverlay
          fallbackFocus={() => {
            focusAfterPick(overlayPick.item.id);
          }}
          // A new pick starts a fresh dialog (focus, error).
          key={overlayPick.pick.id}
          planId={plan.id}
          pick={overlayPick.pick}
          item={overlayPick.item}
          onDismiss={() => {
            setDismissedPickId(overlayPick.pick.id);
          }}
        />
      )}
      <MatchCelebration plan={plan} />
      {/* One thing over the page at a time (P57). */}
      <CatHost
        context="date_plan"
        plan={plan}
        hidden={overlayOpen || (sheetOpen && !readOnly)}
        ref={catRef}
      />
    </>
  );
}

/** The last element of `items` that passes `test`, if any. */
function lastWhere<T>(items: readonly T[], test: (item: T) => boolean) {
  for (let i = items.length - 1; i >= 0; i -= 1) {
    if (test(items[i])) return items[i];
  }
  return undefined;
}

/**
 * The chat in `seq` order: the user's lines on the right, the partner's on
 * the left, system lines centred. Lines this app cannot show (an unknown
 * code, a place card with no place) are left out.
 */
function ChatLines({
  listRef,
  plan,
  pickAction,
  dismissedPickId,
}: {
  listRef: Ref<HTMLOListElement>;
  plan: DatePlanDto;
  pickAction: (item: ChatItemDto) => ReactNode;
  dismissedPickId: string | null;
}) {
  const items = [...plan.items].sort((a, b) => a.seq - b.seq);
  // A "Chốt kèo!" line carries no place: the last one is the current
  // confirmation and is followed by the chosen place's name.
  const lastConfirmed = lastWhere(
    items,
    (item) => item.kind === 'system' && item.system_code === 'confirmed',
  );
  const chosen = items.find((item) => item.id === plan.confirmed_item_id);
  const chosenName = chosen?.place?.name ?? chosen?.custom?.name ?? null;

  function renderLine(item: ChatItemDto): ReactNode {
    if (item.kind === 'system') {
      const text =
        item.system_code === null
          ? null
          : systemLineText(
              item.system_code,
              item.author,
              item === lastConfirmed ? chosenName : null,
            );
      return text;
    }
    if (item.kind === 'quick_reply') {
      return item.quick_code === null ? null : quickReplyText(item.quick_code);
    }
    if (isPlaceCard(item)) {
      const pending = plan.pending_pick;
      return (
        <PlaceCard
          place={item.place}
          custom={item.custom}
          confirmed={item.id === plan.confirmed_item_id}
          note={
            pending !== null && pending.item_id === item.id
              ? pendingNote(pending, pending.id === dismissedPickId)
              : null
          }
          action={pickAction(item)}
        />
      );
    }
    return null;
  }

  const lines = items
    .map((item) => {
      const line = renderLine(item);
      return line === null ? null : { item, line };
    })
    .filter((entry) => entry !== null);

  return (
    <>
      {lines.length === 0 && (
        <p className={`${styles.muted} ${styles.besideCat}`}>{EMPTY_CHAT}</p>
      )}
      <ol ref={listRef} aria-label="Khung chat" className={styles.chat}>
        {lines.map(({ item, line }) => {
          if (item.kind === 'system') {
            return (
              <li key={item.id} data-author="system" className={styles.system}>
                {line}
              </li>
            );
          }
          const mine = item.author === 'me';
          return (
            <li
              key={item.id}
              data-item-id={item.id}
              data-author={mine ? 'me' : 'partner'}
              className={mine ? styles.mine : styles.theirs}
            >
              {item.author !== null && (
                <span className={styles.srOnly}>
                  {mine ? 'Bạn: ' : 'Người ấy: '}
                </span>
              )}
              {item.kind === 'quick_reply' ? (
                <span className={styles.bubble}>{line}</span>
              ) : (
                line
              )}
            </li>
          );
        })}
      </ol>
    </>
  );
}
