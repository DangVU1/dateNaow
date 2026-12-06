import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState, type FormEvent } from 'react';
import { Link, useNavigate } from 'react-router';
import { ApiError } from '../../shared/api/errors';
import type {
  CreateDatePlanInput,
  DatePlanDto,
  DatePlanMode,
} from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { TextField } from '../../shared/ui/TextField';
import { SelectField } from '../admin/KeywordForm';
import { parseVnd } from '../admin/placeForm';
import { coupleQueryKey, getCouple } from '../couple/api';
import {
  areasQueryOptions,
  createDatePlan,
  DATE_PLAN_LISTS_KEY,
  datePlanQueryKey,
} from './api';
import { planStartBounds, vnLocalToRfc3339 } from './format';
import {
  datePlanErrorMessage,
  datePlanFieldErrors,
  datePlanFieldMessage,
} from './messages';
import styles from './DatePlans.module.css';

const TITLE = 'Tạo buổi hẹn';
const DATE_LABEL = 'Ngày giờ';
const OUTING_LABEL = 'Ngân sách đi chơi (cho cả hai)';
const GIFT_LABEL = 'Ngân sách quà của bạn (không bắt buộc)';
const GIFT_NOTE = 'Chỉ mình bạn thấy, người ấy không bao giờ thấy số này.';
const AREA_LABEL = 'Người ấy ở khu nào? (không bắt buộc)';
const LINK_LINE = 'Liên kết với người ấy để dùng chế độ này';
const SENDING_MESSAGE = 'Đang tạo buổi hẹn…';
const DATE_REQUIRED_MESSAGE = 'Bạn chọn ngày giờ nhé.';
const OUTING_REQUIRED_MESSAGE = 'Bạn nhập ngân sách đi chơi nhé.';
const MONEY_FORMAT_MESSAGE = 'Ngân sách là số nguyên, ví dụ 500000.';
const MODE_REQUIRED_MESSAGE = 'Bạn chọn chế độ cho buổi hẹn nhé.';

/** P32: outing 50 000 - 100 000 000, gift 0 - 100 000 000 VND. */
const MIN_OUTING_VND = 50_000;
const MAX_BUDGET_VND = 100_000_000;

type Budget =
  { ok: true; value: number | null } | { ok: false; tooLarge: boolean };

/**
 * `parseVnd`, except that an amount whose digits are all there but too many
 * for `parseVnd` (over 9, e.g. "1000000000" or "1.000.000.000") is reported
 * as too large rather than malformed: it is out of range either way.
 */
function parseBudget(raw: string): Budget {
  const parsed = parseVnd(raw);
  if (parsed.ok) return parsed;
  const digits = raw.trim().replace(/[.,\s]/g, '');
  return { ok: false, tooLarge: /^\d{10,}$/.test(digits) };
}

const QUICK_OUTING: readonly { label: string; vnd: number }[] = [
  { label: '300k', vnd: 300_000 },
  { label: '500k', vnd: 500_000 },
  { label: '1tr', vnd: 1_000_000 },
];

const MODES: readonly {
  mode: DatePlanMode;
  label: string;
  description: string;
}[] = [
  {
    mode: 'together',
    label: 'Cùng chọn',
    description: 'Hai bạn cùng chọn chỗ trong khung chat',
  },
  {
    mode: 'surprise',
    label: 'Bất ngờ',
    description: 'Chỉ mình bạn thấy buổi hẹn này, kể cả ngày giờ',
  },
];

interface Draft {
  /** `YYYY-MM-DDTHH:mm`, read as Vietnam time. */
  startsAt: string;
  outing: string;
  gift: string;
  area: string;
}

type FieldErrors = Partial<
  Record<'mode' | 'starts_at' | 'outing_budget_vnd' | 'gift_budget_vnd', string>
>;

/**
 * The request for `draft`, or the messages that stop it. Checks what the
 * server cannot be asked about (empty or malformed boxes) and the P31/P32
 * ranges, with the server's own texts. The server checks again.
 */
function toCreateInput(
  draft: Draft,
  mode: DatePlanMode | null,
  bounds: { now: string; max: string },
): { input: CreateDatePlanInput } | { errors: FieldErrors } {
  const errors: FieldErrors = {};
  if (mode === null) errors.mode = MODE_REQUIRED_MESSAGE;
  const startsAt = vnLocalToRfc3339(draft.startsAt);
  const minute = draft.startsAt.slice(0, 16);
  if (startsAt === null) errors.starts_at = DATE_REQUIRED_MESSAGE;
  // Same format on all sides, so the strings compare as times. The server
  // wants a start strictly after now (the current minute is already too
  // early) and at most 12 months ahead (P31).
  else if (minute <= bounds.now || minute > bounds.max) {
    errors.starts_at = datePlanFieldMessage('starts_at', 'out_of_range');
  }
  const outing = parseBudget(draft.outing);
  if (!outing.ok) {
    errors.outing_budget_vnd = outing.tooLarge
      ? datePlanFieldMessage('outing_budget_vnd', 'out_of_range')
      : MONEY_FORMAT_MESSAGE;
  } else if (outing.value === null) {
    errors.outing_budget_vnd = OUTING_REQUIRED_MESSAGE;
  } else if (outing.value < MIN_OUTING_VND || outing.value > MAX_BUDGET_VND) {
    errors.outing_budget_vnd = datePlanFieldMessage(
      'outing_budget_vnd',
      'out_of_range',
    );
  }
  const gift = parseBudget(draft.gift);
  if (!gift.ok) {
    errors.gift_budget_vnd = gift.tooLarge
      ? datePlanFieldMessage('gift_budget_vnd', 'out_of_range')
      : MONEY_FORMAT_MESSAGE;
  } else if (gift.value !== null && gift.value > MAX_BUDGET_VND) {
    errors.gift_budget_vnd = datePlanFieldMessage(
      'gift_budget_vnd',
      'out_of_range',
    );
  }
  if (
    Object.keys(errors).length > 0 ||
    mode === null ||
    startsAt === null ||
    !outing.ok ||
    outing.value === null ||
    !gift.ok
  ) {
    return { errors };
  }
  const input: CreateDatePlanInput = {
    mode,
    starts_at: startsAt,
    outing_budget_vnd: outing.value,
  };
  if (gift.value !== null) input.gift_budget_vnd = gift.value;
  if (mode === 'surprise' && draft.area !== '') {
    input.partner_area = draft.area;
  }
  return { input };
}

/** `/date-plans/new`. */
export function NewDatePlanPage() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const headingId = useId();
  const formRef = useRef<HTMLFormElement>(null);
  const couple = useQuery({ queryKey: coupleQueryKey, queryFn: getCouple });
  const areasQuery = useQuery(areasQueryOptions);
  const [draft, setDraft] = useState<Draft>({
    startsAt: '',
    outing: '',
    gift: '',
    area: '',
  });
  // The mode the user picked, if any.
  const [chosenMode, setChosenMode] = useState<DatePlanMode | null>(null);
  // Decided once, from the first answer of `GET /couple`: surprise for a
  // user who is not linked, else together. Never changed afterwards, so a
  // later answer cannot switch the mode the user saw selected.
  const [initialMode, setInitialMode] = useState<DatePlanMode | null>(null);
  const [clientErrors, setClientErrors] = useState<FieldErrors>({});
  // Bumped on every submit stopped by a client error, to move focus.
  const [blockedSubmits, setBlockedSubmits] = useState(0);

  // Until `GET /couple` answers, together stays possible (the server
  // answers 409 `not_linked` if it must).
  const notLinked = couple.data?.status === 'single';
  if (initialMode === null && couple.data !== undefined) {
    setInitialMode(notLinked ? 'surprise' : 'together');
  }
  const selected = chosenMode ?? initialMode ?? 'together';
  // Together that is no longer possible (unlinked meanwhile) is not
  // swapped for surprise: no mode is selected until the user picks one.
  const mode: DatePlanMode | null =
    selected === 'together' && notLinked ? null : selected;

  const create = useMutation({
    mutationFn: (input: CreateDatePlanInput) => createDatePlan(input),
    // The cache is updated even if the user has left the page.
    onSuccess: async (plan) => {
      await queryClient.cancelQueries({ queryKey: DATE_PLAN_LISTS_KEY });
      queryClient.setQueryData<DatePlanDto>(datePlanQueryKey(plan.id), plan);
      void queryClient.invalidateQueries({ queryKey: DATE_PLAN_LISTS_KEY });
    },
    onError: (err) => {
      // Unlinked meanwhile: fetch the couple again so together turns off.
      if (err instanceof ApiError && err.code === 'not_linked') {
        void queryClient.invalidateQueries({ queryKey: coupleQueryKey });
      }
    },
  });
  const pending = create.isPending;

  const error = create.error;
  const serverErrors = datePlanFieldErrors(error);
  const errors: Record<string, string | undefined> = {
    ...serverErrors,
    ...clientErrors,
  };
  const formMessage =
    error !== null && Object.keys(serverErrors).length === 0
      ? datePlanErrorMessage(error)
      : null;

  /** The first field with a message, in page order. */
  const focusFirstInvalid = () => {
    formRef.current
      ?.querySelector<HTMLElement>('[aria-invalid="true"]')
      ?.focus();
  };
  // After a 422, or a submit stopped here, the first field with a message
  // gets focus.
  useEffect(() => {
    if (error !== null) focusFirstInvalid();
  }, [error]);
  useEffect(() => {
    if (blockedSubmits > 0) focusFirstInvalid();
  }, [blockedSubmits]);

  const change = (patch: Partial<Draft>) => {
    if (pending) return;
    setDraft((current) => ({ ...current, ...patch }));
    setClientErrors({});
    // Only a finished error is cleared: `reset()` on a running mutation
    // would drop `isPending` and allow a second request.
    if (create.isError) create.reset();
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (pending) return;
    if (create.isError) create.reset();
    const result = toCreateInput(draft, mode, planStartBounds());
    if ('errors' in result) {
      setClientErrors(result.errors);
      setBlockedSubmits((n) => n + 1);
      return;
    }
    setClientErrors({});
    create.mutate(result.input, {
      // Skipped once the form is gone: a user who already left is not
      // pulled to the new plan. `replace`: Back skips the filled form.
      onSuccess: (plan) => {
        void navigate(`/date-plans/${encodeURIComponent(plan.id)}`, {
          replace: true,
        });
      },
    });
  };

  const outing = parseVnd(draft.outing);
  const outingValue = outing.ok ? outing.value : null;
  const bounds = planStartBounds();

  return (
    <section className={styles.page}>
      <h1 id={headingId} className={styles.title}>
        {TITLE}
      </h1>
      <form
        ref={formRef}
        aria-labelledby={headingId}
        className={styles.form}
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
        <div className={styles.field}>
          <MoneyField
            label={OUTING_LABEL}
            value={draft.outing}
            readOnly={pending}
            error={errors.outing_budget_vnd}
            onChange={(outingText) => {
              change({ outing: outingText });
            }}
          />
          <div className={styles.quick}>
            {QUICK_OUTING.map((quick) => (
              <Button
                key={quick.vnd}
                variant="secondary"
                aria-pressed={outingValue === quick.vnd}
                aria-disabled={pending}
                onClick={() => {
                  change({ outing: String(quick.vnd) });
                }}
              >
                {quick.label}
              </Button>
            ))}
          </div>
        </div>
        <MoneyField
          label={GIFT_LABEL}
          hint={GIFT_NOTE}
          value={draft.gift}
          readOnly={pending}
          error={errors.gift_budget_vnd}
          onChange={(gift) => {
            change({ gift });
          }}
        />
        <ModeField
          mode={mode}
          notLinked={notLinked}
          pending={pending}
          error={errors.mode}
          onChange={(next) => {
            if (pending || (next === 'together' && notLinked)) return;
            setChosenMode(next);
            // Picking a mode answers the mode error; the others stay.
            setClientErrors((current) => ({ ...current, mode: undefined }));
            if (create.isError) create.reset();
          }}
        />
        {mode === 'surprise' && (
          <SelectField
            label={AREA_LABEL}
            value={draft.area}
            error={errors.partner_area}
            aria-disabled={pending}
            onChange={(area) => {
              change({ area });
            }}
          >
            <option value="">Chưa chọn</option>
            {(areasQuery.data ?? []).map((area) => (
              <option key={area} value={area}>
                {area}
              </option>
            ))}
          </SelectField>
        )}
        <FormMessage message={formMessage} />
        <p role="status" className={styles.note}>
          {pending ? SENDING_MESSAGE : null}
        </p>
        {/* Never `disabled`: focus must stay put while sending. */}
        <Button type="submit" aria-disabled={pending}>
          {TITLE}
        </Button>
      </form>
      <p>
        <Link to="/date-plans" className={styles.link}>
          Về danh sách buổi hẹn
        </Link>
      </p>
    </section>
  );
}

/** A whole-đồng amount, typed with the number keypad. */
function MoneyField({
  label,
  hint,
  value,
  readOnly,
  error,
  onChange,
}: {
  label: string;
  /** Always shown under the box and read with it. */
  hint?: string;
  value: string;
  readOnly: boolean;
  error?: string;
  onChange: (value: string) => void;
}) {
  const id = useId();
  const errorId = `${id}-error`;
  const hintId = `${id}-hint`;
  const invalid = error !== undefined;
  const describedBy = [invalid ? errorId : null, hint ? hintId : null]
    .filter((part) => part !== null)
    .join(' ');
  return (
    <div className={styles.field}>
      <label htmlFor={id} className={styles.label}>
        {label}
      </label>
      <input
        id={id}
        className={styles.input}
        inputMode="numeric"
        autoComplete="off"
        enterKeyHint="next"
        readOnly={readOnly}
        value={value}
        aria-invalid={invalid}
        aria-describedby={describedBy === '' ? undefined : describedBy}
        onChange={(event) => {
          onChange(event.target.value);
        }}
      />
      {invalid && (
        <p id={errorId} className={styles.error}>
          {error}
        </p>
      )}
      {hint !== undefined && (
        <p id={hintId} className={styles.hint}>
          {hint}
        </p>
      )}
    </div>
  );
}

/** "Cùng chọn" / "Bất ngờ"; together needs a couple (P31). */
function ModeField({
  mode,
  notLinked,
  pending,
  error,
  onChange,
}: {
  /** `null`: none selected (together chosen, then no longer linked). */
  mode: DatePlanMode | null;
  notLinked: boolean;
  pending: boolean;
  /** Shown under the options; marks the ones that can be picked. */
  error?: string;
  onChange: (mode: DatePlanMode) => void;
}) {
  const id = useId();
  const errorId = `${id}-error`;
  return (
    <fieldset className={styles.fieldset}>
      <legend>Chế độ</legend>
      {MODES.map((option) => {
        const inputId = `${id}-${option.mode}`;
        const descriptionId = `${inputId}-description`;
        const linkLineId = `${inputId}-link`;
        const unavailable = option.mode === 'together' && notLinked;
        return (
          <div key={option.mode} className={styles.option}>
            <input
              id={inputId}
              type="radio"
              name={`${id}-mode`}
              value={option.mode}
              checked={mode === option.mode}
              aria-disabled={pending || unavailable}
              aria-invalid={error !== undefined && !unavailable}
              aria-describedby={[
                descriptionId,
                unavailable ? linkLineId : null,
                error !== undefined ? errorId : null,
              ]
                .filter((part) => part !== null)
                .join(' ')}
              onChange={() => {
                onChange(option.mode);
              }}
            />
            <div className={styles.optionText}>
              <label
                htmlFor={inputId}
                className={
                  unavailable
                    ? `${styles.optionLabel} ${styles.unavailable}`
                    : styles.optionLabel
                }
              >
                {option.label}
              </label>
              <span
                id={descriptionId}
                className={
                  unavailable
                    ? `${styles.hint} ${styles.unavailable}`
                    : styles.hint
                }
              >
                {option.description}
              </span>
              {unavailable && (
                <p id={linkLineId} className={styles.hint}>
                  <Link to="/couple" className={styles.link}>
                    {LINK_LINE}
                  </Link>
                </p>
              )}
            </div>
          </div>
        );
      })}
      {error !== undefined && (
        <p id={errorId} className={styles.error}>
          {error}
        </p>
      )}
    </fieldset>
  );
}
