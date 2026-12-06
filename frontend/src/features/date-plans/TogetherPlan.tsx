import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import type {
  ChatItemDto,
  DatePlanDto,
  PendingPickDto,
  QuickReplyCode,
} from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { AddPlaceSheet } from './AddPlaceSheet';
import { addChatItem, proposePick } from './api';
import { ChatBar } from './ChatBar';
import { LocationPrompt } from './LocationPrompt';
import { datePlanErrorMessage, systemLineText } from './messages';
import { PlaceCard } from './PlaceCard';
import { reloadPlanAfterConflict, storePlan, withChatItem } from './planCache';
import { QUICK_REPLIES, quickReplyText } from './quickReplies';
import styles from './DatePlan.module.css';

const PICK = 'Chọn chỗ này';
const ADD_PLACE = '+ Thêm chỗ';
const EMPTY_CHAT = 'Chưa có chỗ nào trong khung chat.';

/** The pick buttons' text while a pick waits for an answer. */
function waitingText(pending: PendingPickDto): string {
  return pending.proposed_by === 'me'
    ? 'Đang chờ người ấy…'
    : 'Đang chờ bạn trả lời…';
}

/** The line on the proposed card. */
function pendingNote(pending: PendingPickDto): string {
  return pending.proposed_by === 'me'
    ? 'Bạn đã chọn chỗ này'
    : 'Người ấy muốn đi chỗ này 💕';
}

/**
 * A together plan (P35, P36): the chat bar, the user's location, the chat
 * of place cards, quick replies and system lines, and the bar to add more.
 * `closed` says why the plan is read-only, or is `null` while it is open.
 *
 * Task 16 adds the partner's ♥/✕ overlay, "Rút lại" and live updates here.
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
  const returnFocus = useRef(false);

  useEffect(() => {
    if (sheetOpen || !returnFocus.current) return;
    returnFocus.current = false;
    addArea.current?.querySelector('button')?.focus();
  }, [sheetOpen]);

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

  const pickLocked = plan.pending_pick !== null || pick.isPending;

  const proposeItem = (itemId: string) => {
    if (pickLocked) return;
    if (reply.isError) reply.reset();
    if (pick.isError) pick.reset();
    pick.mutate(itemId);
  };

  const sendReply = (code: QuickReplyCode) => {
    if (reply.isPending) return;
    if (pick.isError) pick.reset();
    if (reply.isError) reply.reset();
    reply.mutate(code);
  };

  const failed = pick.error ?? reply.error;
  const message = failed === null ? null : datePlanErrorMessage(failed);

  const pickAction = (item: ChatItemDto) => {
    if (readOnly || item.id === plan.confirmed_item_id) return null;
    // A place hidden by an admin cannot be picked (P35).
    if (item.place !== null && !item.place.available) return null;
    const pending = plan.pending_pick;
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
        <LocationPrompt
          planId={plan.id}
          myLocationSet={plan.my_location_set}
          partnerLocationSet={plan.partner_location_set}
        />
      )}
      <ChatLines plan={plan} pickAction={pickAction} />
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
  plan,
  pickAction,
}: {
  plan: DatePlanDto;
  pickAction: (item: ChatItemDto) => ReactNode;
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
    if (
      item.kind === 'place' &&
      (item.place !== null || item.custom !== null)
    ) {
      const pending = plan.pending_pick;
      return (
        <PlaceCard
          place={item.place}
          custom={item.custom}
          confirmed={item.id === plan.confirmed_item_id}
          note={
            pending !== null && pending.item_id === item.id
              ? pendingNote(pending)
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
      {lines.length === 0 && <p className={styles.muted}>{EMPTY_CHAT}</p>}
      <ol aria-label="Khung chat" className={styles.chat}>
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
