import { useMutation, useQueryClient } from '@tanstack/react-query';
import {
  useEffect,
  useId,
  useRef,
  useState,
  type FormEvent,
  type RefObject,
} from 'react';
import { isNotFound } from '../../shared/api/errors';
import type { DatePlanDto, UpdateDatePlanInput } from '../../shared/api/types';
import { formatVnd } from '../../shared/money';
import { Button } from '../../shared/ui/Button';
import { TextField } from '../../shared/ui/TextField';
import {
  cancelDatePlan,
  DATE_PLAN_LISTS_KEY,
  setGiftBudget,
  suggestionsQueryKey,
  updateDatePlan,
} from './api';
import {
  planDateTime,
  planStartBounds,
  planTitle,
  vnDateTimeLocal,
} from './format';
import { datePlanErrorMessage, datePlanFieldErrors } from './messages';
import { reloadPlanAfterConflict, storePlan } from './planCache';
import { checkGiftBudget, checkOutingBudget, checkStartsAt } from './planForm';
import styles from './DatePlan.module.css';

const PARTNER = 'Người ấy';
const DATE_LABEL = 'Ngày giờ';
const OUTING_LABEL = 'Ngân sách đi chơi (cho cả hai)';
const GIFT_LABEL = 'Ngân sách quà của bạn';
const EDIT_PLAN_LABEL = 'Sửa giờ và ngân sách đi chơi';
const EDIT_GIFT_LABEL = 'Sửa ngân sách quà';
const CANCEL_LABEL = 'Hủy buổi hẹn';
const CANCEL_QUESTION =
  'Hủy buổi hẹn này? Người ấy cũng sẽ thấy buổi hẹn bị hủy.';

/** "Người ấy · Buổi hẹn tối thứ 7 · ngân sách 500k" (P38). */
function chatBarTitle(plan: DatePlanDto): string {
  return `${plan.partner_label ?? PARTNER} · ${planTitle(plan.starts_at)} · ngân sách ${formatVnd(plan.outing_budget_vnd)}`;
}

/**
 * Why the plan is read-only ("Buổi hẹn này đã qua.", "Đã hủy"…), always
 * rendered so its appearance is announced. Focusable, so focus can land
 * here when the button that was pressed is gone.
 */
export function PlanStatusLine({
  text,
  ref,
}: {
  text: string | null;
  ref?: RefObject<HTMLParagraphElement | null>;
}) {
  return (
    <p
      ref={ref}
      role="status"
      tabIndex={-1}
      className={text === null ? undefined : styles.status}
    >
      {text}
    </p>
  );
}

/**
 * Top of a together plan: who, when, the outing budget and the user's own
 * gift budget, with edit and cancel while the plan is open. `closed` is
 * why it is read-only, or `null` while open.
 */
export function ChatBar({
  plan,
  closed,
}: {
  plan: DatePlanDto;
  closed: string | null;
}) {
  return (
    <header className={styles.chatBar}>
      <h1 className={styles.barTitle}>{chatBarTitle(plan)}</h1>
      <p className={styles.muted}>{planDateTime(plan.starts_at)}</p>
      <PlanControls
        plan={plan}
        closed={closed}
        cancelQuestion={CANCEL_QUESTION}
      />
    </header>
  );
}

/**
 * What a user who may change the plan can do with it, shared by together
 * and surprise plans: why it is read-only (`closed`), else "Sửa" (time and
 * outing budget), the user's own gift budget (always shown) and "Hủy buổi
 * hẹn" asking `cancelQuestion` first.
 */
export function PlanControls({
  plan,
  closed,
  cancelQuestion,
}: {
  plan: DatePlanDto;
  closed: string | null;
  cancelQuestion: string;
}) {
  const statusRef = useRef<HTMLParagraphElement>(null);
  // Set when this page cancelled the plan: the cancel button is then gone,
  // so focus moves to the status line that replaced it.
  const focusStatus = useRef(false);
  useEffect(() => {
    if (closed !== null && focusStatus.current) {
      focusStatus.current = false;
      statusRef.current?.focus();
    }
  }, [closed]);

  return (
    <div className={styles.controls}>
      <PlanStatusLine ref={statusRef} text={closed} />
      {closed === null && <PlanEditor plan={plan} />}
      <GiftBudget plan={plan} readOnly={closed !== null} />
      {closed === null && (
        <CancelPlan
          plan={plan}
          question={cancelQuestion}
          onCancelled={() => {
            focusStatus.current = true;
          }}
        />
      )}
    </div>
  );
}

/**
 * Gives focus back to the button in `area` when `open` turns false after
 * `returnFocusRef.current` was set (a form or dialog closed by the user).
 */
function useFocusReturn(
  open: boolean,
  area: RefObject<HTMLElement | null>,
): RefObject<boolean> {
  const returnFocusRef = useRef(false);
  useEffect(() => {
    if (open || !returnFocusRef.current) return;
    returnFocusRef.current = false;
    area.current?.querySelector<HTMLButtonElement>('button')?.focus();
  }, [open, area]);
  return returnFocusRef;
}

type PlanErrors = Partial<Record<'starts_at' | 'outing_budget_vnd', string>>;

/** "Sửa": the time and the outing budget (PATCH, only what changed). */
function PlanEditor({ plan }: { plan: DatePlanDto }) {
  const queryClient = useQueryClient();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState({ startsAt: '', outing: '' });
  // The values when the form opened. Only fields the user changed from
  // these are sent, so a change the partner made meanwhile (already in
  // the cached plan) is not overwritten with what this form first showed.
  const [initial, setInitial] = useState({ startsAt: '', outing: 0 });
  const [clientErrors, setClientErrors] = useState<PlanErrors>({});
  // Bumped on every submit stopped by a client error, to move focus.
  const [blockedSubmits, setBlockedSubmits] = useState(0);
  const formRef = useRef<HTMLFormElement>(null);
  const triggerArea = useRef<HTMLDivElement>(null);
  const returnFocusRef = useFocusReturn(editing, triggerArea);

  const save = useMutation({
    mutationFn: (input: UpdateDatePlanInput) => updateDatePlan(plan.id, input),
    // Only changed fields are sent, so the time or the outing budget did
    // change: the suggestions depend on both (#46).
    onSuccess: async (updated) => {
      await storePlan(queryClient, plan.id, () => updated);
      void queryClient.invalidateQueries({ queryKey: DATE_PLAN_LISTS_KEY });
      void queryClient.invalidateQueries({
        queryKey: suggestionsQueryKey(plan.id),
      });
    },
    onError: (err) => {
      reloadPlanAfterConflict(queryClient, plan.id, err);
    },
  });
  const pending = save.isPending;

  const serverErrors = datePlanFieldErrors(save.error);
  const errors: Record<string, string | undefined> = {
    ...serverErrors,
    ...clientErrors,
  };
  const formMessage =
    save.error !== null && Object.keys(serverErrors).length === 0
      ? datePlanErrorMessage(save.error)
      : null;

  useEffect(() => {
    if (save.error !== null || blockedSubmits > 0) {
      formRef.current
        ?.querySelector<HTMLElement>('[aria-invalid="true"]')
        ?.focus();
    }
  }, [save.error, blockedSubmits]);

  const close = () => {
    returnFocusRef.current = true;
    setEditing(false);
    setClientErrors({});
    if (save.isError) save.reset();
  };

  if (!editing) {
    return (
      <div ref={triggerArea} className={styles.barRow}>
        <Button
          variant="secondary"
          className={styles.smallButton}
          aria-label={EDIT_PLAN_LABEL}
          onClick={() => {
            const startsAt = vnDateTimeLocal(new Date(plan.starts_at));
            setInitial({ startsAt, outing: plan.outing_budget_vnd });
            setDraft({ startsAt, outing: String(plan.outing_budget_vnd) });
            setEditing(true);
          }}
        >
          Sửa
        </Button>
      </div>
    );
  }

  const change = (patch: Partial<typeof draft>) => {
    if (pending) return;
    setDraft((current) => ({ ...current, ...patch }));
    setClientErrors({});
    if (save.isError) save.reset();
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (pending) return;
    if (save.isError) save.reset();
    const input: UpdateDatePlanInput = {};
    const found: PlanErrors = {};
    // A field that was not changed is neither checked nor sent.
    if (draft.startsAt.slice(0, 16) !== initial.startsAt) {
      const startsAt = checkStartsAt(draft.startsAt, planStartBounds());
      if (startsAt.ok) input.starts_at = startsAt.value;
      else found.starts_at = startsAt.error;
    }
    const outing = checkOutingBudget(draft.outing);
    if (!outing.ok) found.outing_budget_vnd = outing.error;
    else if (outing.value !== initial.outing) {
      input.outing_budget_vnd = outing.value;
    }
    if (Object.keys(found).length > 0) {
      setClientErrors(found);
      setBlockedSubmits((n) => n + 1);
      return;
    }
    setClientErrors({});
    if (Object.keys(input).length === 0) {
      close();
      return;
    }
    save.mutate(input, { onSuccess: close });
  };

  const bounds = planStartBounds();
  return (
    <form
      ref={formRef}
      aria-label={EDIT_PLAN_LABEL}
      className={styles.inlineForm}
      onSubmit={submit}
      noValidate
    >
      <TextField
        label={DATE_LABEL}
        type="datetime-local"
        min={bounds.min}
        max={bounds.max}
        readOnly={pending}
        value={draft.startsAt}
        error={errors.starts_at}
        onChange={(event) => {
          change({ startsAt: event.target.value });
        }}
      />
      <TextField
        label={OUTING_LABEL}
        inputMode="numeric"
        autoComplete="off"
        readOnly={pending}
        value={draft.outing}
        error={errors.outing_budget_vnd}
        onChange={(event) => {
          change({ outing: event.target.value });
        }}
      />
      <p role="alert" className={styles.error}>
        {formMessage}
      </p>
      <FormButtons pending={pending} onCancel={close} />
    </form>
  );
}

/** "Lưu" / "Thôi" of an inline form; both wait while it is saving. */
function FormButtons({
  pending,
  onCancel,
}: {
  pending: boolean;
  onCancel: () => void;
}) {
  return (
    <div className={styles.row}>
      {/* Never `disabled`: focus must stay put while sending. */}
      <Button type="submit" aria-disabled={pending}>
        Lưu
      </Button>
      <Button
        variant="secondary"
        aria-disabled={pending}
        onClick={() => {
          if (!pending) onCancel();
        }}
      >
        Thôi
      </Button>
    </div>
  );
}

/**
 * The user's own gift budget for this plan (P32): never sent to the
 * partner, so changing it reloads neither the lists nor the suggestions.
 */
function GiftBudget({
  plan,
  readOnly,
}: {
  plan: DatePlanDto;
  readOnly: boolean;
}) {
  const queryClient = useQueryClient();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState('');
  const [clientError, setClientError] = useState<string | null>(null);
  // Bumped on every error (client or server), so even the same message
  // twice in a row moves focus back to the box.
  const [failures, setFailures] = useState(0);
  const inputArea = useRef<HTMLFormElement>(null);
  const triggerArea = useRef<HTMLParagraphElement>(null);
  const returnFocusRef = useFocusReturn(editing, triggerArea);
  const amount = plan.my_gift_budget_vnd;

  const save = useMutation({
    mutationFn: (value: number | null) => setGiftBudget(plan.id, value),
    onSuccess: async (saved) => {
      await storePlan(queryClient, plan.id, (current) => ({
        ...current,
        my_gift_budget_vnd: saved.amount_vnd,
      }));
    },
    onError: (err) => {
      setFailures((n) => n + 1);
      reloadPlanAfterConflict(queryClient, plan.id, err);
    },
  });
  const pending = save.isPending;
  const serverError = datePlanFieldErrors(save.error).amount_vnd;
  const fieldError = clientError ?? serverError;
  const formMessage =
    save.error !== null && serverError === undefined
      ? datePlanErrorMessage(save.error)
      : null;

  useEffect(() => {
    if (failures > 0) {
      inputArea.current
        ?.querySelector<HTMLElement>('[aria-invalid="true"]')
        ?.focus();
    }
  }, [failures]);

  const line = `Ngân sách quà của bạn: ${amount === null ? 'chưa đặt' : formatVnd(amount)} (chỉ mình bạn thấy)`;

  // A plan that turned read-only (its start time passed, or a reload found
  // it cancelled) closes the form too.
  if (!editing || readOnly) {
    return (
      <p ref={triggerArea} className={styles.giftLine}>
        <span>{line}</span>
        {!readOnly && (
          <Button
            variant="secondary"
            className={styles.smallButton}
            aria-label={EDIT_GIFT_LABEL}
            onClick={() => {
              setDraft(amount === null ? '' : String(amount));
              setEditing(true);
            }}
          >
            Sửa
          </Button>
        )}
      </p>
    );
  }

  const close = () => {
    returnFocusRef.current = true;
    setEditing(false);
    setClientError(null);
    if (save.isError) save.reset();
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (pending) return;
    if (save.isError) save.reset();
    const checked = checkGiftBudget(draft);
    if (!checked.ok) {
      setClientError(checked.error);
      setFailures((n) => n + 1);
      return;
    }
    setClientError(null);
    if (checked.value === amount) {
      close();
      return;
    }
    // An empty box clears the budget (`null`).
    save.mutate(checked.value, { onSuccess: close });
  };

  return (
    <form
      ref={inputArea}
      aria-label={EDIT_GIFT_LABEL}
      className={styles.inlineForm}
      onSubmit={submit}
      noValidate
    >
      <TextField
        label={GIFT_LABEL}
        inputMode="numeric"
        autoComplete="off"
        readOnly={pending}
        value={draft}
        error={fieldError ?? undefined}
        onChange={(event) => {
          if (pending) return;
          setDraft(event.target.value);
          setClientError(null);
          if (save.isError) save.reset();
        }}
      />
      <p className={styles.hint}>
        Chỉ mình bạn thấy. Để trống nếu chưa muốn đặt.
      </p>
      <p role="alert" className={styles.error}>
        {formMessage}
      </p>
      <FormButtons pending={pending} onCancel={close} />
    </form>
  );
}

/**
 * "Hủy buổi hẹn" with an in-place confirmation. Both partners may cancel a
 * together plan, only its creator a surprise one (P31); it then stays as
 * history, read-only.
 */
function CancelPlan({
  plan,
  question,
  onCancelled,
}: {
  plan: DatePlanDto;
  /** The confirmation's text. */
  question: string;
  /** Called before the page turns read-only. */
  onCancelled: () => void;
}) {
  const queryClient = useQueryClient();
  const [confirming, setConfirming] = useState(false);
  const questionId = useId();
  const triggerArea = useRef<HTMLDivElement>(null);
  const cancelArea = useRef<HTMLDivElement>(null);
  const returnFocusRef = useFocusReturn(confirming, triggerArea);

  const markCancelled = async () => {
    onCancelled();
    await storePlan(queryClient, plan.id, (current) => ({
      ...current,
      status: 'cancelled',
      cancel_reason: current.cancel_reason ?? 'by_user',
      pending_pick: null,
    }));
    void queryClient.invalidateQueries({ queryKey: DATE_PLAN_LISTS_KEY });
  };

  const remove = useMutation({
    mutationFn: () => cancelDatePlan(plan.id),
    onSuccess: markCancelled,
    // 404: already gone for this user, which is what was asked.
    onError: async (err) => {
      if (isNotFound(err)) {
        await markCancelled();
        return;
      }
      reloadPlanAfterConflict(queryClient, plan.id, err);
    },
  });
  const pending = remove.isPending;

  // Opening focuses the safe choice.
  useEffect(() => {
    if (confirming) {
      cancelArea.current?.querySelector<HTMLButtonElement>('button')?.focus();
    }
  }, [confirming]);

  const dismiss = () => {
    if (pending) return;
    returnFocusRef.current = true;
    setConfirming(false);
    if (remove.isError) remove.reset();
  };

  if (!confirming) {
    return (
      <div ref={triggerArea} className={styles.barRow}>
        <Button
          variant="secondary"
          className={styles.dangerButton}
          onClick={() => {
            setConfirming(true);
          }}
        >
          {CANCEL_LABEL}
        </Button>
      </div>
    );
  }

  const message =
    remove.error === null || isNotFound(remove.error)
      ? null
      : datePlanErrorMessage(remove.error);

  return (
    <div
      role="alertdialog"
      aria-labelledby={questionId}
      className={styles.confirm}
      onKeyDown={(event) => {
        if (event.key !== 'Escape') return;
        event.preventDefault();
        dismiss();
      }}
    >
      <p id={questionId}>{question}</p>
      <p role="alert" className={styles.error}>
        {message}
      </p>
      <div className={styles.row}>
        <Button
          aria-disabled={pending}
          onClick={() => {
            if (pending) return;
            if (remove.isError) remove.reset();
            remove.mutate();
          }}
        >
          {CANCEL_LABEL}
        </Button>
        <div ref={cancelArea} className={styles.rowItem}>
          <Button variant="secondary" aria-disabled={pending} onClick={dismiss}>
            Thôi
          </Button>
        </div>
      </div>
    </div>
  );
}
