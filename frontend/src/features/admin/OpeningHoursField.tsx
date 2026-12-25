import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { Button } from '../../shared/ui/Button';
import { TextField } from '../../shared/ui/TextField';
import styles from './AdminPages.module.css';
import {
  applyToAllDays,
  blankRange,
  MAX_RANGES_PER_DAY,
  WEEKDAY_LABELS,
  type DayHours,
  type HoursDraft,
  type TimeRange,
} from './placeForm';

const OVERNIGHT_NOTE = 'Giờ đóng nhỏ hơn giờ mở nghĩa là đóng sau nửa đêm.';
const APPLY_SOURCE_DAY = 0;
const APPLY_HINT = `Chép giờ của ${WEEKDAY_LABELS[APPLY_SOURCE_DAY]} sang mọi ngày.`;
const APPLIED_MESSAGE = `Đã áp dụng giờ ${WEEKDAY_LABELS[APPLY_SOURCE_DAY]} cho mọi ngày.`;

/**
 * Opening hours, one row per weekday (Thứ 2 first, like the server's 0).
 * "Chưa rõ giờ mở cửa" sends an empty list; otherwise a day ticked "Đóng
 * cửa" sends nothing and is closed (see `hoursToEntries`).
 */
export function OpeningHoursField({
  value,
  onChange,
  readOnly,
  error,
}: {
  value: HoursDraft;
  onChange: (next: HoursDraft) => void;
  /** While saving: inputs are read-only and every change is ignored. */
  readOnly: boolean;
  error?: string;
}) {
  const errorId = useId();
  const [announcement, setAnnouncement] = useState<string | null>(null);
  const invalid = error !== undefined;

  const change = (next: HoursDraft) => {
    if (readOnly) return;
    setAnnouncement(null);
    onChange(next);
  };
  const changeDay = (weekday: number, next: DayHours) => {
    change({
      ...value,
      days: value.days.map((day, i) => (i === weekday ? next : day)),
    });
  };

  return (
    // With an error the whole group is described by it and can take focus
    // (`data-invalid`, see `focusFirstInvalid` in PlaceFormPage); no single
    // control is marked, so focus never lands on "Chưa rõ giờ mở cửa".
    <fieldset
      className={styles.fieldset}
      aria-describedby={invalid ? errorId : undefined}
      data-invalid={invalid ? 'true' : undefined}
      tabIndex={invalid ? -1 : undefined}
    >
      <legend className={styles.label}>Giờ mở cửa</legend>
      <Checkbox
        label="Chưa rõ giờ mở cửa"
        checked={value.unknown}
        readOnly={readOnly}
        onChange={(checked) => {
          change({ ...value, unknown: checked });
        }}
      />
      {!value.unknown && (
        <>
          <p className={styles.hint}>{OVERNIGHT_NOTE}</p>
          {value.days.map((day, weekday) => (
            <DayRow
              key={WEEKDAY_LABELS[weekday]}
              label={WEEKDAY_LABELS[weekday] ?? ''}
              day={day}
              readOnly={readOnly}
              onChange={(next) => {
                changeDay(weekday, next);
              }}
            >
              {weekday === APPLY_SOURCE_DAY && (
                <ApplyToAll
                  readOnly={readOnly}
                  onApply={() => {
                    if (readOnly) return;
                    onChange(applyToAllDays(value, APPLY_SOURCE_DAY));
                    setAnnouncement(APPLIED_MESSAGE);
                  }}
                />
              )}
            </DayRow>
          ))}
        </>
      )}
      <p role="status" className={styles.hint}>
        {announcement}
      </p>
      {invalid && (
        <p id={errorId} className={styles.error}>
          {error}
        </p>
      )}
    </fieldset>
  );
}

function ApplyToAll({
  readOnly,
  onApply,
}: {
  readOnly: boolean;
  onApply: () => void;
}) {
  const hintId = useId();
  return (
    <div className={styles.rowItem}>
      <Button
        variant="secondary"
        aria-disabled={readOnly}
        aria-describedby={hintId}
        onClick={onApply}
      >
        Áp dụng cho mọi ngày
      </Button>
      <p id={hintId} className={styles.hint}>
        {APPLY_HINT}
      </p>
    </div>
  );
}

function DayRow({
  label,
  day,
  readOnly,
  onChange,
  children,
}: {
  label: string;
  day: DayHours;
  readOnly: boolean;
  onChange: (next: DayHours) => void;
  children?: ReactNode;
}) {
  const rowRef = useRef<HTMLFieldSetElement>(null);
  // Where focus goes after a range is added or dropped.
  const focusAfter = useRef<'added' | 'dropped' | null>(null);
  const rangeCount = day.ranges.length;

  useEffect(() => {
    const target = focusAfter.current;
    if (target === null) return;
    focusAfter.current = null;
    const row = rowRef.current;
    if (row === null) return;
    if (target === 'added') {
      row.querySelectorAll<HTMLInputElement>('input[type="time"]')[2]?.focus();
    } else {
      row.querySelector<HTMLButtonElement>('[data-add-range]')?.focus();
    }
  }, [rangeCount]);

  const setRange = (index: number, patch: Partial<TimeRange>) => {
    onChange({
      ...day,
      ranges: day.ranges.map((range, i) =>
        i === index ? { ...range, ...patch } : range,
      ),
    });
  };

  return (
    <fieldset ref={rowRef} className={styles.day}>
      <legend className={styles.dayLabel}>{label}</legend>
      <Checkbox
        label="Đóng cửa"
        checked={day.closed}
        readOnly={readOnly}
        onChange={(checked) => {
          onChange({ ...day, closed: checked });
        }}
      />
      {!day.closed && (
        <>
          {day.ranges.map((range, index) => {
            const suffix = index === 0 ? '' : ` ca ${String(index + 1)}`;
            return (
              <div key={index} className={styles.row}>
                <TextField
                  label={`Giờ mở${suffix}`}
                  type="time"
                  readOnly={readOnly}
                  value={range.opens}
                  onChange={(event) => {
                    setRange(index, { opens: event.target.value });
                  }}
                />
                <TextField
                  label={`Giờ đóng${suffix}`}
                  type="time"
                  readOnly={readOnly}
                  value={range.closes}
                  onChange={(event) => {
                    setRange(index, { closes: event.target.value });
                  }}
                />
              </div>
            );
          })}
          <div className={styles.row}>
            {rangeCount < MAX_RANGES_PER_DAY ? (
              <Button
                variant="secondary"
                data-add-range
                aria-disabled={readOnly}
                onClick={() => {
                  if (readOnly) return;
                  focusAfter.current = 'added';
                  onChange({ ...day, ranges: [...day.ranges, blankRange()] });
                }}
              >
                Thêm ca
              </Button>
            ) : (
              <Button
                variant="secondary"
                aria-disabled={readOnly}
                onClick={() => {
                  if (readOnly) return;
                  focusAfter.current = 'dropped';
                  onChange({ ...day, ranges: day.ranges.slice(0, 1) });
                }}
              >
                Bỏ ca 2
              </Button>
            )}
            {children}
          </div>
        </>
      )}
      {day.closed && children}
    </fieldset>
  );
}

/**
 * A labelled checkbox. Checkboxes cannot be `readOnly`, so while saving it
 * is `aria-disabled` and the change is ignored (it stays focusable).
 */
export function Checkbox({
  label,
  checked,
  readOnly,
  onChange,
}: {
  label: string;
  checked: boolean;
  readOnly: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label className={styles.check}>
      <input
        type="checkbox"
        checked={checked}
        aria-disabled={readOnly}
        onChange={(event) => {
          if (!readOnly) onChange(event.target.checked);
        }}
      />
      {label}
    </label>
  );
}
