import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useRef, useState, type FormEvent } from 'react';
import { ApiError } from '../../shared/api/errors';
import type {
  PartnerBirthdayDto,
  PartnerNotesDto,
} from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { anyErrorMessage } from '../auth/messages';
import {
  clearPartnerBirthday,
  partnerNotesQueryKey,
  setPartnerBirthday,
} from './api';
import styles from './PartnerNotesPage.module.css';

const INVALID_DATE_MESSAGE = 'Ngày này không có thật, bạn kiểm tra lại nhé.';
const YEAR_MESSAGE = 'Năm sinh chưa hợp lệ.';
const SAVED_MESSAGE = 'Đã lưu ngày sinh.';
const MONTHS = Array.from({ length: 12 }, (_, i) => i + 1);

interface BirthdayErrors {
  date: string | null;
  year: string | null;
  form: string | null;
}

const NO_ERRORS: BirthdayErrors = { date: null, year: null, form: null };

/** Where a server error from saving or clearing the birthday is shown. */
function serverErrors(err: unknown): BirthdayErrors {
  if (err instanceof ApiError && err.status === 422) {
    const date = err.fields?.date !== undefined ? INVALID_DATE_MESSAGE : null;
    const year = err.fields?.year !== undefined ? YEAR_MESSAGE : null;
    if (date !== null || year !== null) return { date, year, form: null };
  }
  return { ...NO_ERRORS, form: anyErrorMessage(err) };
}

/**
 * The day, month and optional year as the API wants them, or the local
 * errors. Ranges such as 31/4, 29/2 or a year after today are left to the
 * server (P22), which knows today in Vietnam.
 */
function parseBirthday(
  day: string,
  month: string,
  year: string,
): PartnerBirthdayDto | BirthdayErrors {
  const dayText = day.trim();
  const yearText = year.trim();
  const dayNumber = Number(dayText);
  const dateOk = /^\d{1,2}$/.test(dayText) && dayNumber >= 1 && dayNumber <= 31;
  const yearOk = yearText === '' || /^\d{4}$/.test(yearText);
  if (!dateOk || !yearOk) {
    return {
      date: dateOk ? null : INVALID_DATE_MESSAGE,
      year: yearOk ? null : YEAR_MESSAGE,
      form: null,
    };
  }
  return {
    day: dayNumber,
    month: Number(month),
    year: yearText === '' ? null : Number(yearText),
  };
}

function isBirthday(
  value: PartnerBirthdayDto | BirthdayErrors,
): value is PartnerBirthdayDto {
  return 'day' in value;
}

function fieldsFrom(saved: PartnerBirthdayDto | null) {
  return {
    day: saved === null ? '' : String(saved.day),
    month: saved === null ? '' : String(saved.month),
    year: saved?.year == null ? '' : String(saved.year),
  };
}

function sameBirthday(
  a: PartnerBirthdayDto | null,
  b: PartnerBirthdayDto | null,
): boolean {
  if (a === null || b === null) return a === b;
  return a.day === b.day && a.month === b.month && a.year === b.year;
}

function storeBirthday(
  old: PartnerNotesDto | undefined,
  birthday: PartnerBirthdayDto | null,
): PartnerNotesDto | undefined {
  return old === undefined ? old : { ...old, birthday };
}

export function BirthdayForm({ saved }: { saved: PartnerBirthdayDto | null }) {
  const queryClient = useQueryClient();
  const headingId = useId();
  const dayId = useId();
  const monthId = useId();
  const yearId = useId();
  const dateErrorId = useId();
  const yearErrorId = useId();
  const dayInput = useRef<HTMLInputElement>(null);
  const yearInput = useRef<HTMLInputElement>(null);
  const [fields, setFields] = useState(() => fieldsFrom(saved));
  const [shownSaved, setShownSaved] = useState(saved);
  const [localErrors, setLocalErrors] = useState<BirthdayErrors | null>(null);
  const [justSaved, setJustSaved] = useState(false);
  // When the saved birthday changes (saved or cleared here, or fetched
  // again), the inputs follow it.
  if (!sameBirthday(saved, shownSaved)) {
    setShownSaved(saved);
    setFields(fieldsFrom(saved));
  }

  /** Focus goes to the first control the error is about. */
  const focusInvalid = (errors: BirthdayErrors) => {
    if (errors.date !== null) dayInput.current?.focus();
    else if (errors.year !== null) yearInput.current?.focus();
  };

  const store = async (birthday: PartnerBirthdayDto | null) => {
    await queryClient.cancelQueries({ queryKey: partnerNotesQueryKey });
    queryClient.setQueryData<PartnerNotesDto>(partnerNotesQueryKey, (old) =>
      storeBirthday(old, birthday),
    );
    void queryClient.invalidateQueries({ queryKey: partnerNotesQueryKey });
  };
  const save = useMutation({
    mutationFn: (birthday: PartnerBirthdayDto) => setPartnerBirthday(birthday),
    onSuccess: async (birthday) => {
      await store(birthday);
      setJustSaved(true);
    },
    onError: (err) => {
      focusInvalid(serverErrors(err));
    },
  });
  const clear = useMutation({
    mutationFn: () => clearPartnerBirthday(),
    onSuccess: async () => {
      await store(null);
      // "Xóa" is inactive now that nothing is saved: focus the first input.
      dayInput.current?.focus();
    },
  });
  const pending = save.isPending || clear.isPending;
  const serverError = save.error ?? clear.error;
  const errors =
    localErrors ??
    (serverError === null ? NO_ERRORS : serverErrors(serverError));
  const incomplete = fields.day.trim() === '' || fields.month === '';

  /** Clears settled errors only: `reset()` while pending would let a second
   * request through. */
  const clearSettledErrors = () => {
    setLocalErrors(null);
    if (save.isError) save.reset();
    if (clear.isError) clear.reset();
  };

  const edit = (patch: Partial<typeof fields>) => {
    if (pending) return;
    setFields((current) => ({ ...current, ...patch }));
    setJustSaved(false);
    clearSettledErrors();
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (pending || incomplete) return;
    setJustSaved(false);
    clearSettledErrors();
    const parsed = parseBirthday(fields.day, fields.month, fields.year);
    if (!isBirthday(parsed)) {
      setLocalErrors(parsed);
      focusInvalid(parsed);
      return;
    }
    save.mutate(parsed);
  };

  const remove = () => {
    if (pending || saved === null) return;
    setJustSaved(false);
    clearSettledErrors();
    clear.mutate();
  };

  const dateInvalid = errors.date !== null;
  const yearInvalid = errors.year !== null;

  return (
    <form
      className={styles.card}
      onSubmit={submit}
      aria-labelledby={headingId}
      aria-busy={pending}
      noValidate
    >
      <h2 id={headingId} className={styles.heading}>
        Ngày sinh của người ấy
      </h2>
      <div className={styles.birthdayFields}>
        <div className={`${styles.field} ${styles.dayField}`}>
          <label htmlFor={dayId} className={styles.label}>
            Ngày
          </label>
          <input
            ref={dayInput}
            id={dayId}
            className={styles.input}
            inputMode="numeric"
            autoComplete="off"
            maxLength={2}
            readOnly={pending}
            value={fields.day}
            aria-invalid={dateInvalid}
            aria-describedby={dateInvalid ? dateErrorId : undefined}
            onChange={(event) => {
              edit({ day: event.target.value });
            }}
          />
        </div>
        <div className={`${styles.field} ${styles.monthField}`}>
          <label htmlFor={monthId} className={styles.label}>
            Tháng
          </label>
          {/* A select has no read-only state; `edit` ignores changes while
              a request is pending. */}
          <select
            id={monthId}
            className={styles.input}
            value={fields.month}
            aria-invalid={dateInvalid}
            aria-describedby={dateInvalid ? dateErrorId : undefined}
            onChange={(event) => {
              edit({ month: event.target.value });
            }}
          >
            <option value="">Chọn tháng</option>
            {MONTHS.map((m) => (
              <option key={m} value={String(m)}>
                Tháng {m}
              </option>
            ))}
          </select>
        </div>
        <div className={`${styles.field} ${styles.yearField}`}>
          <label htmlFor={yearId} className={styles.label}>
            Năm (không bắt buộc)
          </label>
          <input
            ref={yearInput}
            id={yearId}
            className={styles.input}
            inputMode="numeric"
            autoComplete="off"
            maxLength={4}
            readOnly={pending}
            value={fields.year}
            aria-invalid={yearInvalid}
            aria-describedby={yearInvalid ? yearErrorId : undefined}
            onChange={(event) => {
              edit({ year: event.target.value });
            }}
          />
          {yearInvalid && (
            <p id={yearErrorId} className={styles.error}>
              {errors.year}
            </p>
          )}
        </div>
      </div>
      {/* One message for both day and month, which it describes. */}
      {dateInvalid && (
        <p id={dateErrorId} className={styles.error}>
          {errors.date}
        </p>
      )}
      <FormMessage message={errors.form} />
      <p role="status" className={styles.note}>
        {justSaved ? SAVED_MESSAGE : null}
      </p>
      {/* `aria-disabled`, not `disabled`: a disabled button drops focus. */}
      <div className={styles.row}>
        <Button type="submit" aria-disabled={pending || incomplete}>
          Lưu
        </Button>
        <Button
          variant="secondary"
          aria-disabled={pending || saved === null}
          onClick={remove}
        >
          Xóa
        </Button>
      </div>
    </form>
  );
}
