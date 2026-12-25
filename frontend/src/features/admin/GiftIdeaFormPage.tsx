import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState, type FormEvent } from 'react';
import { Link, useLocation, useNavigate, useParams } from 'react-router';
import { ApiError, isNotFound } from '../../shared/api/errors';
import type {
  AdminGiftIdeaDto,
  GiftIdeaInput,
  GiftOccasionCode,
} from '../../shared/api/types';
import { parseVnd } from '../../shared/money';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { TextField } from '../../shared/ui/TextField';
import { anyErrorMessage } from '../auth/messages';
import {
  capitalizeFirst,
  GIFT_OCCASION_LABELS,
  GIFT_OCCASIONS,
} from '../cat/occasions';
import styles from './AdminPages.module.css';
import { storeSavedGiftIdea } from './cache';
import {
  draftFromGiftIdea,
  emptyGiftIdeaDraft,
  giftIdeaFieldErrors,
  isStaleGiftType,
  toGiftIdeaInput,
  type GiftIdeaDraft,
  type GiftIdeaFieldErrors,
} from './giftIdeaForm';
import {
  adminGiftIdeaQueryKey,
  createGiftIdea,
  getAdminGiftIdea,
  giftTypesQueryKey,
  listGiftTypes,
  updateGiftIdea,
} from './giftIdeasApi';
import { SelectField } from './KeywordForm';
import { Checkbox } from './OpeningHoursField';
import { retryUnlessClientError } from './retry';

const NOT_FOUND_MESSAGE = 'Không tìm thấy ý tưởng quà này.';
const SAVED_MESSAGE = 'Đã lưu.';
const CREATED_MESSAGE = 'Đã thêm ý tưởng quà.';
const NO_TYPE_LABEL = 'Không gắn loại';
const STALE_TYPE_MESSAGE = 'Loại quà không còn trong từ điển';
const TYPES_FAILED_MESSAGE = 'Chưa tải được danh sách loại quà.';

const QUICK_PRICES: readonly { label: string; vnd: number }[] = [
  { label: '200k', vnd: 200_000 },
  { label: '500k', vnd: 500_000 },
  { label: '1tr', vnd: 1_000_000 },
];

/** Router state set after a create, read by the edit page. */
interface CreatedState {
  created: true;
}

function isCreatedState(state: unknown): state is CreatedState {
  return (
    typeof state === 'object' &&
    state !== null &&
    (state as Partial<CreatedState>).created === true
  );
}

/** `/admin/gift-ideas/new` and `/admin/gift-ideas/:id`. */
export function GiftIdeaFormPage() {
  const { id } = useParams();
  // Both routes render this component at the same place in the tree: the
  // key gives every idea (and "new") its own form state, so nothing typed
  // on one carries over to the next (for example after create → redirect).
  return <GiftIdeaEditor key={id ?? 'new'} id={id} />;
}

function GiftIdeaEditor({ id }: { id: string | undefined }) {
  const location = useLocation() as { pathname: string; state: unknown };
  const navigate = useNavigate();
  // Read once: the state is cleared right below, and the message stays for
  // this visit only (not after F5 or Back).
  const [created] = useState(
    () => id !== undefined && isCreatedState(location.state),
  );
  const noticeRef = useRef<HTMLParagraphElement>(null);
  const { pathname } = location;

  useEffect(() => {
    if (!created) return;
    // The new-idea form was just replaced: focus would fall to <body>.
    // Focusing the message also reads it out.
    noticeRef.current?.focus();
    void navigate(pathname, { replace: true, state: null });
  }, [created, navigate, pathname]);

  return (
    <section className={styles.page}>
      <h1 className={styles.title}>
        {id === undefined ? 'Thêm ý tưởng quà' : 'Sửa ý tưởng quà'}
      </h1>
      {created && (
        <p
          ref={noticeRef}
          role="status"
          tabIndex={-1}
          className={styles.notice}
        >
          {CREATED_MESSAGE}
        </p>
      )}
      {id === undefined ? <GiftIdeaForm /> : <EditGiftIdea id={id} />}
      <p>
        <Link to="/admin/gift-ideas" className={styles.link}>
          Về kho quà
        </Link>
      </p>
    </section>
  );
}

function EditGiftIdea({ id }: { id: string }) {
  const query = useQuery({
    queryKey: adminGiftIdeaQueryKey(id),
    queryFn: () => getAdminGiftIdea(id),
    retry: retryUnlessClientError,
  });

  // The form copies the idea once and a save replaces every field, so it
  // waits for this visit's answer: filled from a copy cached earlier, it
  // could write back values somebody has changed since.
  if (!query.isFetchedAfterMount) return <LoadingStatus />;
  if (query.data === undefined) {
    return isNotFound(query.error) ? (
      <p className={styles.note}>{NOT_FOUND_MESSAGE}</p>
    ) : (
      <FormMessage message={anyErrorMessage(query.error)} />
    );
  }
  return <GiftIdeaForm idea={query.data} />;
}

function GiftIdeaForm({
  idea,
}: {
  /** Edit this idea (PATCH); without it the form creates one. */
  idea?: AdminGiftIdeaDto;
}) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const typesQuery = useQuery({
    queryKey: giftTypesQueryKey,
    queryFn: listGiftTypes,
    retry: retryUnlessClientError,
  });
  const [draft, setDraft] = useState<GiftIdeaDraft>(() =>
    idea === undefined ? emptyGiftIdeaDraft() : draftFromGiftIdea(idea),
  );
  const [clientErrors, setClientErrors] = useState<GiftIdeaFieldErrors>({});
  // Bumped on every submit stopped by a client error, to move focus.
  const [blockedSubmits, setBlockedSubmits] = useState(0);
  const [message, setMessage] = useState<string | null>(null);
  const formRef = useRef<HTMLFormElement>(null);

  const save = useMutation({
    mutationFn: (input: GiftIdeaInput) =>
      idea === undefined
        ? createGiftIdea(input)
        : updateGiftIdea(idea.id, input),
    // The cache is updated even if the admin has left the page.
    onSuccess: async (saved) => {
      await storeSavedGiftIdea(queryClient, saved);
    },
  });

  /**
   * Passed to `mutate`, so it is skipped once the form is gone: an admin
   * who already went back to the list is not pulled to the new idea.
   */
  const afterSave = (saved: AdminGiftIdeaDto) => {
    if (idea === undefined) {
      // `replace`: Back goes to the list, not to an empty new form.
      void navigate(`/admin/gift-ideas/${encodeURIComponent(saved.id)}`, {
        replace: true,
        state: { created: true } satisfies CreatedState,
      });
      return;
    }
    // The server tidies some fields (tags, spaces): show what it stored.
    setDraft(draftFromGiftIdea(saved));
    setMessage(SAVED_MESSAGE);
  };

  const error = save.error;
  const serverErrors =
    error instanceof ApiError && error.status === 422
      ? giftIdeaFieldErrors(error.fields ?? {})
      : {};
  const errors: GiftIdeaFieldErrors = { ...serverErrors, ...clientErrors };
  let formMessage: string | null = null;
  if (error !== null && Object.keys(serverErrors).length === 0) {
    formMessage = isNotFound(error)
      ? NOT_FOUND_MESSAGE
      : anyErrorMessage(error);
  }

  const dictionaryTypes = typesQuery.data?.items;
  // The stored and the chosen type stay options while the list loads, when
  // it cannot load, and when the dictionary no longer has them.
  const keptTypes = [
    ...new Set([idea?.gift_type ?? '', draft.giftType]),
  ].filter((type) => type !== '' && !dictionaryTypes?.includes(type));
  let typeHint: string | undefined;
  if (dictionaryTypes === undefined) {
    if (typesQuery.isError) typeHint = TYPES_FAILED_MESSAGE;
  } else if (isStaleGiftType(draft.giftType, dictionaryTypes)) {
    typeHint = STALE_TYPE_MESSAGE;
  }

  /**
   * The first field with a message, in page order. For the occasions that
   * is the group itself.
   */
  const focusFirstInvalid = () => {
    formRef.current
      ?.querySelector<HTMLElement>(
        '[aria-invalid="true"], [data-invalid="true"]',
      )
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

  const change = (patch: Partial<GiftIdeaDraft>) => {
    if (save.isPending) return;
    setDraft((current) => ({ ...current, ...patch }));
    setClientErrors({});
    setMessage(null);
    // Only a finished error is cleared: `reset()` on a running mutation
    // would drop `isPending` and allow a second request.
    if (save.isError) save.reset();
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (save.isPending) return;
    if (save.isError) save.reset();
    setMessage(null);
    const result = toGiftIdeaInput(draft);
    if ('errors' in result) {
      setClientErrors(result.errors);
      setBlockedSubmits((n) => n + 1);
      return;
    }
    setClientErrors({});
    save.mutate(result.input, { onSuccess: afterSave });
  };

  const pending = save.isPending;
  return (
    <form
      ref={formRef}
      aria-label="Thông tin ý tưởng quà"
      className={styles.form}
      onSubmit={submit}
      noValidate
    >
      <TextField
        label="Tên"
        autoComplete="off"
        readOnly={pending}
        value={draft.name}
        error={errors.name}
        onChange={(event) => {
          change({ name: event.target.value });
        }}
      />
      <SelectField
        label="Loại quà"
        aria-disabled={pending}
        value={draft.giftType}
        error={errors.gift_type}
        hint={typeHint}
        onChange={(giftType) => {
          change({ giftType });
        }}
      >
        <option value="">{NO_TYPE_LABEL}</option>
        {[...keptTypes, ...(dictionaryTypes ?? [])].map((type) => (
          <option key={type} value={type}>
            {type}
          </option>
        ))}
      </SelectField>
      <PriceField
        label="Giá thấp nhất (đ)"
        quickLabel="Chọn nhanh giá thấp nhất"
        readOnly={pending}
        value={draft.priceMin}
        error={errors.price_min_vnd}
        onChange={(priceMin) => {
          change({ priceMin });
        }}
      />
      <PriceField
        label="Giá cao nhất (đ)"
        quickLabel="Chọn nhanh giá cao nhất"
        readOnly={pending}
        value={draft.priceMax}
        error={errors.price_max_vnd}
        onChange={(priceMax) => {
          change({ priceMax });
        }}
      />
      <TextField
        label="Thẻ (cách nhau bằng dấu phẩy)"
        autoComplete="off"
        readOnly={pending}
        value={draft.tags}
        error={errors.tags}
        onChange={(event) => {
          change({ tags: event.target.value });
        }}
      />
      <OccasionsField
        value={draft.occasions}
        readOnly={pending}
        error={errors.occasions}
        onChange={(occasions) => {
          change({ occasions });
        }}
      />
      <FormMessage message={formMessage} />
      <p role="status" className={styles.note}>
        {message}
      </p>
      {/* Never `disabled`: focus must stay put while saving. */}
      <Button type="submit" aria-disabled={pending}>
        Lưu
      </Button>
    </form>
  );
}

/** A whole-đồng price with quick amounts under it. */
function PriceField({
  label,
  quickLabel,
  value,
  readOnly,
  error,
  onChange,
}: {
  label: string;
  /** Names the quick buttons, which look the same for both prices. */
  quickLabel: string;
  value: string;
  /** While saving: the caller ignores every change. */
  readOnly: boolean;
  error?: string;
  onChange: (value: string) => void;
}) {
  const parsed = parseVnd(value);
  const vnd = parsed.ok ? parsed.value : null;
  return (
    <div className={styles.field}>
      <TextField
        label={label}
        inputMode="numeric"
        autoComplete="off"
        readOnly={readOnly}
        value={value}
        error={error}
        onChange={(event) => {
          onChange(event.target.value);
        }}
      />
      <div role="group" aria-label={quickLabel} className={styles.quick}>
        {QUICK_PRICES.map((quick) => (
          <Button
            key={quick.vnd}
            variant="secondary"
            aria-pressed={vnd === quick.vnd}
            aria-disabled={readOnly}
            onClick={() => {
              onChange(String(quick.vnd));
            }}
          >
            {quick.label}
          </Button>
        ))}
      </div>
    </div>
  );
}

/** "Dịp phù hợp": any of the nine occasions (P56). */
function OccasionsField({
  value,
  readOnly,
  error,
  onChange,
}: {
  value: GiftOccasionCode[];
  readOnly: boolean;
  error?: string;
  onChange: (next: GiftOccasionCode[]) => void;
}) {
  const errorId = useId();
  const invalid = error !== undefined;
  return (
    // With an error the whole group is described by it and can take focus
    // (`data-invalid`, see `focusFirstInvalid`), like `OpeningHoursField`.
    <fieldset
      className={styles.fieldset}
      aria-describedby={invalid ? errorId : undefined}
      data-invalid={invalid ? 'true' : undefined}
      tabIndex={invalid ? -1 : undefined}
    >
      <legend className={styles.label}>Dịp phù hợp</legend>
      <div className={styles.checks}>
        {GIFT_OCCASIONS.map((code) => (
          <Checkbox
            key={code}
            label={capitalizeFirst(GIFT_OCCASION_LABELS[code])}
            checked={value.includes(code)}
            readOnly={readOnly}
            onChange={(checked) => {
              onChange(
                checked ? [...value, code] : value.filter((o) => o !== code),
              );
            }}
          />
        ))}
      </div>
      {invalid && (
        <p id={errorId} className={styles.error}>
          {error}
        </p>
      )}
    </fieldset>
  );
}
