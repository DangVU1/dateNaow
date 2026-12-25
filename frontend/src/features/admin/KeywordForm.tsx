import { useMutation, useQueryClient } from '@tanstack/react-query';
import {
  useEffect,
  useId,
  useRef,
  useState,
  type FormEvent,
  type ReactNode,
} from 'react';
import {
  ApiError,
  isNotFound,
  type FieldErrors,
} from '../../shared/api/errors';
import type {
  KeywordDto,
  KeywordInput,
  KeywordKind,
} from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { TextField } from '../../shared/ui/TextField';
import { anyErrorMessage } from '../auth/messages';
import styles from './AdminPages.module.css';
import { createKeyword, updateKeyword } from './api';
import { refreshAdminLists, stopAdminListFetches } from './cache';
import {
  isKeywordKind,
  KEYWORD_EXISTS_MESSAGE,
  KEYWORD_KINDS,
  KIND_LABELS,
  takesGiftName,
  takesReplacement,
  takesTags,
} from './keywordKinds';

const INVALID_MESSAGE = 'Giá trị chưa hợp lệ.';

type FieldName = 'kind' | 'phrase' | 'gift_name' | 'tags' | 'replacement';

/** Vietnamese text for a 422 field code (Task 2 codes). */
function fieldMessage(
  field: FieldName,
  code: string,
  kind: KeywordKind,
): string {
  switch (field) {
    case 'kind':
      return code === 'required' ? 'Bạn chọn nhóm nhé.' : INVALID_MESSAGE;
    case 'phrase':
      if (code === 'required') return 'Bạn nhập cụm từ nhé.';
      if (code === 'too_long') return 'Cụm từ dài tối đa 60 ký tự.';
      if (code === 'too_many_words') {
        return kind === 'alias'
          ? 'Teencode chỉ có một từ.'
          : 'Cụm từ có tối đa 4 từ.';
      }
      if (code === 'has_digits') return 'Cụm từ không được có chữ số.';
      return INVALID_MESSAGE;
    case 'gift_name':
      if (code === 'required') return 'Bạn nhập tên món nhé.';
      if (code === 'too_long') return 'Tên món dài tối đa 60 ký tự.';
      if (code === 'invalid') return 'Tên món có ký tự không hợp lệ.';
      return INVALID_MESSAGE;
    case 'tags':
      if (code === 'too_many') return 'Tối đa 10 thẻ.';
      if (code === 'required') return 'Có thẻ bị trống.';
      if (code === 'too_long') return 'Mỗi thẻ dài tối đa 60 ký tự.';
      if (code === 'too_many_words') return 'Mỗi thẻ có tối đa 4 từ.';
      if (code === 'has_digits') return 'Thẻ không được có chữ số.';
      return INVALID_MESSAGE;
    case 'replacement':
      if (code === 'required') return 'Bạn nhập từ thay thế nhé.';
      if (code === 'too_long') return 'Từ thay thế dài tối đa 60 ký tự.';
      if (code === 'too_many_words') return 'Từ thay thế có tối đa 4 từ.';
      if (code === 'has_digits') return 'Từ thay thế không được có chữ số.';
      return INVALID_MESSAGE;
  }
}

function fieldShown(field: FieldName, kind: KeywordKind): boolean {
  if (field === 'gift_name') return takesGiftName(kind);
  if (field === 'tags') return takesTags(kind);
  if (field === 'replacement') return takesReplacement(kind);
  return true;
}

interface Draft {
  kind: KeywordKind;
  phrase: string;
  giftName: string;
  tags: string;
  replacement: string;
}

function initialDraft(keyword?: KeywordDto, phrase?: string): Draft {
  if (keyword !== undefined) {
    return {
      kind: keyword.kind,
      phrase: keyword.phrase,
      giftName: keyword.gift_name ?? '',
      tags: keyword.tags.join(', '),
      replacement: keyword.replacement ?? '',
    };
  }
  return {
    kind: 'gift',
    phrase: phrase ?? '',
    giftName: '',
    tags: '',
    replacement: '',
  };
}

/** "a, , b ," → ["a", "b"]. */
function parseTags(raw: string): string[] {
  return raw
    .split(',')
    .map((tag) => tag.trim())
    .filter((tag) => tag !== '');
}

/**
 * Fields that do not apply to the kind are sent as `null`, so what the admin
 * typed before switching kind is kept on screen but never stored.
 */
function toInput(draft: Draft): KeywordInput {
  return {
    kind: draft.kind,
    phrase: draft.phrase,
    gift_name: takesGiftName(draft.kind) ? draft.giftName : null,
    tags: takesTags(draft.kind) ? parseTags(draft.tags) : null,
    replacement: takesReplacement(draft.kind) ? draft.replacement : null,
  };
}

export interface KeywordFormProps {
  /** Accessible name of the form. */
  label: string;
  /** Edit this keyword (PATCH); without it the form creates one. */
  keyword?: KeywordDto;
  /** Phrase to start with when creating. */
  initialPhrase?: string;
  /** Called after the save, once list fetches already running are stopped. */
  onSaved: (saved: KeywordDto) => void;
  onCancel: () => void;
  /** Editing answered 404: the keyword was deleted elsewhere. */
  onGone?: () => void;
}

/**
 * Add or edit one keyword. Lists are refetched after every save: creating a
 * keyword also drops that exact phrase from the unrecognised list.
 */
export function KeywordForm({
  label,
  keyword,
  initialPhrase,
  onSaved,
  onCancel,
  onGone,
}: KeywordFormProps) {
  const queryClient = useQueryClient();
  const [draft, setDraft] = useState(() =>
    initialDraft(keyword, initialPhrase),
  );
  const formRef = useRef<HTMLFormElement>(null);
  const save = useMutation({
    mutationFn: (input: KeywordInput) =>
      keyword === undefined
        ? createKeyword(input)
        : updateKeyword(keyword.id, input),
    onSuccess: async (saved) => {
      await stopAdminListFetches(queryClient);
      onSaved(saved);
      refreshAdminLists(queryClient);
    },
    onError: (err) => {
      if (keyword !== undefined && isNotFound(err)) onGone?.();
    },
  });

  const error = save.error;
  const serverFields: FieldErrors =
    error instanceof ApiError && error.status === 422
      ? (error.fields ?? {})
      : {};
  const fieldError = (field: FieldName): string | undefined => {
    const code = serverFields[field]?.[0];
    if (code === undefined || !fieldShown(field, draft.kind)) return undefined;
    return fieldMessage(field, code, draft.kind);
  };
  const anyFieldShown = (Object.keys(serverFields) as FieldName[]).some(
    (field) => fieldError(field) !== undefined,
  );
  // 404 on edit: the page removes the row and says so (`onGone`).
  const goneWhileEditing = keyword !== undefined && isNotFound(error);
  let formMessage: string | null = null;
  if (error instanceof ApiError && error.code === 'keyword_exists') {
    formMessage = KEYWORD_EXISTS_MESSAGE;
  } else if (error !== null && !anyFieldShown && !goneWhileEditing) {
    formMessage = anyErrorMessage(error);
  }

  useEffect(() => {
    formRef.current?.querySelector<HTMLSelectElement>('select')?.focus();
  }, []);

  // After a 422, the first field with a message gets focus.
  useEffect(() => {
    if (error === null) return;
    formRef.current
      ?.querySelector<HTMLElement>('[aria-invalid="true"]')
      ?.focus();
  }, [error]);

  const change = (patch: Partial<Draft>) => {
    if (save.isPending) return;
    setDraft((current) => ({ ...current, ...patch }));
    // Only a finished error is cleared: `reset()` on a running mutation
    // would drop `isPending` and allow a second request.
    if (save.isError) save.reset();
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (save.isPending) return;
    save.mutate(toInput(draft));
  };

  const cancel = () => {
    if (!save.isPending) onCancel();
  };

  return (
    <form
      ref={formRef}
      aria-label={label}
      className={styles.form}
      onSubmit={submit}
      onKeyDown={(event) => {
        if (event.key !== 'Escape') return;
        event.preventDefault();
        cancel();
      }}
      noValidate
    >
      <SelectField
        label="Nhóm"
        aria-disabled={save.isPending}
        value={draft.kind}
        error={fieldError('kind')}
        onChange={(value) => {
          if (isKeywordKind(value)) change({ kind: value });
        }}
      >
        {KEYWORD_KINDS.map((kind) => (
          <option key={kind} value={kind}>
            {KIND_LABELS[kind]}
          </option>
        ))}
      </SelectField>
      <TextField
        label="Cụm từ"
        autoComplete="off"
        readOnly={save.isPending}
        value={draft.phrase}
        error={fieldError('phrase')}
        onChange={(event) => {
          change({ phrase: event.target.value });
        }}
      />
      {takesGiftName(draft.kind) && (
        <TextField
          label="Tên món"
          autoComplete="off"
          readOnly={save.isPending}
          value={draft.giftName}
          error={fieldError('gift_name')}
          onChange={(event) => {
            change({ giftName: event.target.value });
          }}
        />
      )}
      {takesTags(draft.kind) && (
        <TextField
          label="Thẻ (cách nhau bằng dấu phẩy)"
          autoComplete="off"
          readOnly={save.isPending}
          value={draft.tags}
          error={fieldError('tags')}
          onChange={(event) => {
            change({ tags: event.target.value });
          }}
        />
      )}
      {takesReplacement(draft.kind) && (
        <TextField
          label="Thay bằng"
          autoComplete="off"
          readOnly={save.isPending}
          value={draft.replacement}
          error={fieldError('replacement')}
          onChange={(event) => {
            change({ replacement: event.target.value });
          }}
        />
      )}
      <FormMessage message={formMessage} />
      <div className={styles.row}>
        {/* Never `disabled`: focus must stay put while saving. */}
        <Button type="submit" aria-disabled={save.isPending}>
          Lưu
        </Button>
        <Button
          variant="secondary"
          aria-disabled={save.isPending}
          onClick={cancel}
        >
          Thôi
        </Button>
      </div>
    </form>
  );
}

/** A labelled `<select>` styled like `TextField`. */
export function SelectField({
  label,
  value,
  error,
  hint,
  onChange,
  children,
  'aria-disabled': ariaDisabled,
}: {
  label: string;
  value: string;
  error?: string;
  /** Shown under the box and read with it; does not mark it invalid. */
  hint?: string;
  /** Set while saving: changes are then ignored by the caller. */
  'aria-disabled'?: boolean;
  onChange: (value: string) => void;
  children: ReactNode;
}) {
  const id = useId();
  const errorId = `${id}-error`;
  const hintId = `${id}-hint`;
  const invalid = error !== undefined;
  const describedBy = [
    invalid ? errorId : null,
    hint !== undefined ? hintId : null,
  ]
    .filter((part) => part !== null)
    .join(' ');
  return (
    <div className={styles.field}>
      <label htmlFor={id} className={styles.label}>
        {label}
      </label>
      <select
        id={id}
        className={styles.select}
        value={value}
        aria-invalid={invalid}
        aria-describedby={describedBy === '' ? undefined : describedBy}
        aria-disabled={ariaDisabled}
        onChange={(event) => {
          onChange(event.target.value);
        }}
      >
        {children}
      </select>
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
