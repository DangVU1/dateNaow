import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef, useState, type FormEvent } from 'react';
import { Link, useLocation, useNavigate, useParams } from 'react-router';
import { ApiError, isNotFound } from '../../shared/api/errors';
import type { AdminPlaceDto, PlaceInput } from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { TextField } from '../../shared/ui/TextField';
import { anyErrorMessage } from '../auth/messages';
import { areasQueryOptions } from '../date-plans/api';
import styles from './AdminPages.module.css';
import { storeSavedPlace } from './cache';
import { SelectField } from './KeywordForm';
import { OpeningHoursField } from './OpeningHoursField';
import { PlacePhotoField } from './PlacePhotoField';
import { retryUnlessClientError } from './retry';
import {
  CATEGORY_LABELS,
  draftFromPlace,
  emptyPlaceDraft,
  isPlaceCategory,
  parseCoordinates,
  PLACE_CATEGORIES,
  serverFieldErrors,
  toPlaceInput,
  type PlaceDraft,
  type PlaceFieldErrors,
} from './placeForm';
import {
  adminPlaceQueryKey,
  createPlace,
  getAdminPlace,
  updatePlace,
} from './placesApi';
import { useOpenedFresh } from './useOpenedFresh';

const NOT_FOUND_MESSAGE = 'Không tìm thấy địa điểm này.';
const SAVED_MESSAGE = 'Đã lưu.';
const CREATED_MESSAGE = 'Đã thêm địa điểm. Bạn có thể thêm ảnh ở dưới.';
const COORDINATES_HINT =
  'Dán từ Google Maps, dạng “vĩ độ, kinh độ”, ví dụ 10.7769, 106.7009.';
/** `<option>` value of "Khác…"; no area is called that. */
const OTHER_DISTRICT = '__other__';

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

/** `/admin/places/new` and `/admin/places/:id`. */
export function PlaceFormPage() {
  const { id } = useParams();
  // Both routes render this component at the same place in the tree: the
  // key gives every place (and "new") its own form state, so nothing typed
  // on one carries over to the next (for example after create → redirect).
  return <PlaceEditor key={id ?? 'new'} id={id} />;
}

function PlaceEditor({ id }: { id: string | undefined }) {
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
    // The new-place form was just replaced: focus would fall to <body>.
    // Focusing the message also reads it out.
    noticeRef.current?.focus();
    void navigate(pathname, { replace: true, state: null });
  }, [created, navigate, pathname]);

  return (
    <section className={styles.page}>
      <h1 className={styles.title}>
        {id === undefined ? 'Thêm địa điểm' : 'Sửa địa điểm'}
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
      {id === undefined ? <PlaceForm /> : <EditPlace id={id} />}
      <p>
        <Link to="/admin/places" className={styles.link}>
          Về danh sách địa điểm
        </Link>
      </p>
    </section>
  );
}

function EditPlace({ id }: { id: string }) {
  const query = useQuery({
    queryKey: adminPlaceQueryKey(id),
    queryFn: () => getAdminPlace(id),
    retry: retryUnlessClientError,
  });
  // The form opens with data of this visit only, and then stays open.
  const opened = useOpenedFresh(query);

  if (!opened || query.data === undefined) {
    if (!query.isFetchedAfterMount || !query.isError) return <LoadingStatus />;
    return isNotFound(query.error) ? (
      <p className={styles.note}>{NOT_FOUND_MESSAGE}</p>
    ) : (
      <FormMessage message={anyErrorMessage(query.error)} />
    );
  }
  return (
    <>
      <PlaceForm place={query.data} />
      <PlacePhotoField place={query.data} />
    </>
  );
}

function PlaceForm({
  place,
}: {
  /** Edit this place (PATCH); without it the form creates one. */
  place?: AdminPlaceDto;
}) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const areasQuery = useQuery({
    ...areasQueryOptions,
    retry: retryUnlessClientError,
  });
  const [draft, setDraft] = useState<PlaceDraft>(() =>
    place === undefined ? emptyPlaceDraft() : draftFromPlace(place),
  );
  const [clientErrors, setClientErrors] = useState<PlaceFieldErrors>({});
  // Bumped on every submit stopped by a client error, to move focus.
  const [blockedSubmits, setBlockedSubmits] = useState(0);
  const [message, setMessage] = useState<string | null>(null);
  const formRef = useRef<HTMLFormElement>(null);
  const otherDistrictArea = useRef<HTMLDivElement>(null);
  const focusOtherDistrict = useRef(false);

  const save = useMutation({
    mutationFn: (input: PlaceInput) =>
      place === undefined ? createPlace(input) : updatePlace(place.id, input),
    // The cache is updated even if the admin has left the page.
    onSuccess: async (saved) => {
      await storeSavedPlace(queryClient, saved);
    },
  });

  /**
   * Passed to `mutate`, so it is skipped once the form is gone: an admin
   * who already went back to the list is not pulled to the new place.
   */
  const afterSave = (saved: AdminPlaceDto) => {
    if (place === undefined) {
      // `replace`: Back goes to the list, not to an empty new form.
      void navigate(`/admin/places/${encodeURIComponent(saved.id)}`, {
        replace: true,
        state: { created: true } satisfies CreatedState,
      });
      return;
    }
    // The server tidies some fields (tags, spaces): show what it stored.
    setDraft(draftFromPlace(saved));
    setMessage(SAVED_MESSAGE);
  };

  const error = save.error;
  const serverErrors =
    error instanceof ApiError && error.status === 422
      ? serverFieldErrors(error.fields ?? {})
      : {};
  const errors: PlaceFieldErrors = { ...serverErrors, ...clientErrors };
  let formMessage: string | null = null;
  if (error !== null && Object.keys(serverErrors).length === 0) {
    formMessage = isNotFound(error)
      ? NOT_FOUND_MESSAGE
      : anyErrorMessage(error);
  }

  const areas = areasQuery.data ?? [];
  // While the list loads nothing is decided from it; if it cannot load, a
  // stored district can only be shown (and edited) as free text.
  const otherDistrict =
    draft.otherDistrict ||
    (draft.district !== '' &&
      (areasQuery.isError ||
        (areasQuery.isSuccess && !areas.includes(draft.district))));
  const point = parseCoordinates(draft.coordinates);

  /**
   * The first field with a message, in page order. For the opening hours
   * group that is its first empty time, or else the group itself.
   */
  const focusFirstInvalid = () => {
    const target = formRef.current?.querySelector<HTMLElement>(
      '[aria-invalid="true"], [data-invalid="true"]',
    );
    if (target instanceof HTMLFieldSetElement) {
      const emptyTime = Array.from(
        target.querySelectorAll<HTMLInputElement>('input[type="time"]'),
      ).find((input) => input.value === '');
      (emptyTime ?? target).focus();
      return;
    }
    target?.focus();
  };
  // After a 422, or a submit stopped here, the first field with a message
  // gets focus.
  useEffect(() => {
    if (error !== null) focusFirstInvalid();
  }, [error]);
  useEffect(() => {
    if (blockedSubmits > 0) focusFirstInvalid();
  }, [blockedSubmits]);
  useEffect(() => {
    if (!otherDistrict || !focusOtherDistrict.current) return;
    focusOtherDistrict.current = false;
    otherDistrictArea.current?.querySelector('input')?.focus();
  }, [otherDistrict]);

  const change = (patch: Partial<PlaceDraft>) => {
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
    const result = toPlaceInput(draft);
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
      aria-label="Thông tin địa điểm"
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
      <TextField
        label="Địa chỉ"
        autoComplete="off"
        readOnly={pending}
        value={draft.address}
        error={errors.address}
        onChange={(event) => {
          change({ address: event.target.value });
        }}
      />
      <SelectField
        label="Quận"
        aria-disabled={pending}
        value={otherDistrict ? OTHER_DISTRICT : draft.district}
        error={otherDistrict ? undefined : errors.district}
        onChange={(value) => {
          if (value === OTHER_DISTRICT) {
            focusOtherDistrict.current = true;
            change({ otherDistrict: true, district: '' });
          } else {
            change({ otherDistrict: false, district: value });
          }
        }}
      >
        <option value="">Chọn quận</option>
        {areas.map((area) => (
          <option key={area} value={area}>
            {area}
          </option>
        ))}
        <option value={OTHER_DISTRICT}>Khác…</option>
      </SelectField>
      {otherDistrict && (
        <div ref={otherDistrictArea}>
          <TextField
            label="Quận khác"
            autoComplete="off"
            readOnly={pending}
            value={draft.district}
            error={errors.district}
            onChange={(event) => {
              change({ district: event.target.value });
            }}
          />
        </div>
      )}
      <div className={styles.rowItem}>
        <TextField
          label="Tọa độ"
          autoComplete="off"
          placeholder="10.7769, 106.7009"
          readOnly={pending}
          value={draft.coordinates}
          error={errors.coordinates}
          onChange={(event) => {
            change({ coordinates: event.target.value });
          }}
        />
        <p className={styles.hint}>{COORDINATES_HINT}</p>
        {point !== null && (
          <>
            <p className={styles.hint}>
              {`Vĩ độ ${String(point.lat)}, kinh độ ${String(point.lng)}`}
            </p>
            <a
              href={`https://www.google.com/maps?q=${String(point.lat)},${String(point.lng)}`}
              target="_blank"
              rel="noopener noreferrer"
              className={styles.link}
            >
              Mở Google Maps
            </a>
          </>
        )}
      </div>
      <TextField
        label="Giá thấp nhất mỗi người (đ)"
        inputMode="numeric"
        autoComplete="off"
        readOnly={pending}
        value={draft.priceMin}
        error={errors.price_min_vnd}
        onChange={(event) => {
          change({ priceMin: event.target.value });
        }}
      />
      <TextField
        label="Giá cao nhất mỗi người (đ)"
        inputMode="numeric"
        autoComplete="off"
        readOnly={pending}
        value={draft.priceMax}
        error={errors.price_max_vnd}
        onChange={(event) => {
          change({ priceMax: event.target.value });
        }}
      />
      <TextField
        label="Điểm (1.0 - 5.0)"
        inputMode="decimal"
        autoComplete="off"
        readOnly={pending}
        value={draft.rating}
        error={errors.rating}
        onChange={(event) => {
          change({ rating: event.target.value });
        }}
      />
      <SelectField
        label="Loại hình"
        aria-disabled={pending}
        value={draft.category}
        error={errors.category}
        onChange={(value) => {
          if (isPlaceCategory(value)) change({ category: value });
        }}
      >
        {PLACE_CATEGORIES.map((category) => (
          <option key={category} value={category}>
            {CATEGORY_LABELS[category]}
          </option>
        ))}
      </SelectField>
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
      <OpeningHoursField
        value={draft.hours}
        readOnly={pending}
        error={errors.opening_hours}
        onChange={(hours) => {
          change({ hours });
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
