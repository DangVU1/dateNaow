import {
  keepPreviousData,
  useMutation,
  useQuery,
  useQueryClient,
  type QueryKey,
} from '@tanstack/react-query';
import { useEffect, useId, useRef, useState, type FormEvent } from 'react';
import { Link } from 'react-router';
import { ApiError, isNotFound } from '../../shared/api/errors';
import type { AdminPlaceDto } from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { TextField } from '../../shared/ui/TextField';
import { anyErrorMessage } from '../auth/messages';
import { priceRange } from '../date-plans/format';
import styles from './AdminPages.module.css';
import { ADMIN_PLACE_LISTS_KEY, storeSavedPlace } from './cache';
import { SelectField } from './KeywordForm';
import { Pagination } from './Pagination';
import { CATEGORY_LABELS } from './placeForm';
import { retryUnlessClientError } from './retry';
import {
  adminPlacesQueryKey,
  hidePlace,
  listAdminPlaces,
  unhidePlace,
  type ListAdminPlacesParams,
} from './placesApi';

const ADD_LABEL = 'Thêm địa điểm';
const EMPTY_MESSAGE = 'Chưa có địa điểm nào.';
const HIDE_QUESTION = 'Ẩn địa điểm này?';
const HIDE_NOTE = 'Người dùng sẽ không tìm thấy và không được gợi ý chỗ này.';
const HIDDEN_LABEL = 'Đã ẩn';
const SEARCH_TOO_LONG_MESSAGE = 'Cụm tìm dài tối đa 60 ký tự.';
const HIDDEN_MESSAGE = 'Đã ẩn địa điểm.';
const SHOWN_MESSAGE = 'Đã hiện địa điểm.';

type Visibility = 'all' | 'visible' | 'hidden';

/** In the plan's order; `all` is the default. */
const VISIBILITY_LABELS: Record<Visibility, string> = {
  visible: 'Đang hiện',
  hidden: 'Đã ẩn',
  all: 'Tất cả',
};

function isVisibility(value: string): value is Visibility {
  return value in VISIBILITY_LABELS;
}

/** The server's 422 on `q` (at most 60 characters), shown on the box. */
function searchErrorMessage(error: unknown): string | undefined {
  if (!(error instanceof ApiError) || error.status !== 422) return undefined;
  const code = error.fields?.q?.[0];
  if (code === undefined) return undefined;
  return code === 'too_long' ? SEARCH_TOO_LONG_MESSAGE : 'Giá trị chưa hợp lệ.';
}

/** "4,3": one decimal with a Vietnamese comma. */
function formatRating(rating: number): string {
  return rating.toFixed(1).replace('.', ',');
}

/** `/admin/places`: every place, hidden ones included. */
export function PlacesPage() {
  const [visibility, setVisibility] = useState<Visibility>('all');
  // `q` is what was searched; `searchText` is what the box holds. The search
  // runs on submit only, so typing sends no request.
  const [q, setQ] = useState('');
  const [searchText, setSearchText] = useState('');
  const [page, setPage] = useState(1);
  // Page level, outside the list, so it is still there after the card is gone.
  const [announcement, setAnnouncement] = useState<string | null>(null);
  const headingRef = useRef<HTMLHeadingElement>(null);

  const params: ListAdminPlacesParams = { page };
  if (visibility !== 'all') params.hidden = visibility === 'hidden';
  if (q !== '') params.q = q;
  const queryKey = adminPlacesQueryKey(params);
  const query = useQuery({
    queryKey,
    queryFn: () => listAdminPlaces(params),
    // Keeps the list and the page buttons (and their focus) while the next
    // page loads.
    placeholderData: keepPreviousData,
    retry: retryUnlessClientError,
  });
  // Rows from the previous page are on screen under the new key: their
  // actions wait until the page they belong to is shown.
  const stale = query.isPlaceholderData;
  const searchError = searchErrorMessage(query.error);

  const search = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setQ(searchText.trim());
    setPage(1);
    setAnnouncement(null);
  };

  /**
   * A card no longer matches the filter after hide/unhide: say so, move
   * focus off it, and step back from a page it leaves empty.
   */
  const onCardLeft = (hidden: boolean) => {
    setAnnouncement(hidden ? HIDDEN_MESSAGE : SHOWN_MESSAGE);
    headingRef.current?.focus();
    if (page > 1 && query.data?.items.length === 1) setPage(page - 1);
  };

  const data = query.data;
  return (
    <section className={styles.page}>
      <h1 ref={headingRef} tabIndex={-1} className={styles.title}>
        Địa điểm
      </h1>
      <p>
        <Link to="/admin/places/new" className={styles.link}>
          {ADD_LABEL}
        </Link>
      </p>
      <div className={styles.filters}>
        <SelectField
          label="Trạng thái"
          value={visibility}
          onChange={(value) => {
            if (!isVisibility(value)) return;
            setVisibility(value);
            setPage(1);
            setAnnouncement(null);
          }}
        >
          {(Object.keys(VISIBILITY_LABELS) as Visibility[]).map((v) => (
            <option key={v} value={v}>
              {VISIBILITY_LABELS[v]}
            </option>
          ))}
        </SelectField>
        <form role="search" className={styles.search} onSubmit={search}>
          <TextField
            label="Tìm địa điểm"
            type="search"
            autoComplete="off"
            enterKeyHint="search"
            value={searchText}
            error={searchError}
            onChange={(event) => {
              setSearchText(event.target.value);
            }}
          />
          <Button type="submit" variant="secondary">
            Tìm
          </Button>
        </form>
      </div>
      <p role="status" className={styles.note}>
        {announcement}
      </p>
      {searchError !== undefined ? null : data === undefined ? (
        query.isError ? (
          <FormMessage message={anyErrorMessage(query.error)} />
        ) : (
          <LoadingStatus />
        )
      ) : (
        <>
          {query.isError && (
            <FormMessage message={anyErrorMessage(query.error)} />
          )}
          {data.items.length === 0 ? (
            <p className={styles.note}>{EMPTY_MESSAGE}</p>
          ) : (
            <ul
              aria-label="Danh sách địa điểm"
              aria-busy={stale}
              className={styles.list}
            >
              {data.items.map((place) => (
                <PlaceItem
                  key={place.id}
                  place={place}
                  stale={stale}
                  queryKey={queryKey}
                  filtered={visibility !== 'all'}
                  onLeft={onCardLeft}
                />
              ))}
            </ul>
          )}
          <Pagination
            page={page}
            total={data.total}
            perPage={data.per_page}
            onPage={setPage}
          />
        </>
      )}
      <p>
        <Link to="/admin" className={styles.link}>
          Về trang quản trị
        </Link>
      </p>
    </section>
  );
}

function PlaceItem({
  place,
  stale,
  queryKey,
  filtered,
  onLeft,
}: {
  place: AdminPlaceDto;
  /** The card belongs to the previous page while the next one loads. */
  stale: boolean;
  /** The list page the card is on. */
  queryKey: QueryKey;
  /** A visibility filter is on: hide/unhide takes the card off the page. */
  filtered: boolean;
  onLeft: (hidden: boolean) => void;
}) {
  const queryClient = useQueryClient();
  const [confirming, setConfirming] = useState(false);
  const nameId = useId();
  const questionId = useId();
  const toggleArea = useRef<HTMLSpanElement>(null);
  const cancelArea = useRef<HTMLSpanElement>(null);
  // Set when the hide/unhide button should get focus back.
  const focusToggle = useRef(false);

  const toggle = useMutation({
    mutationFn: (hide: boolean) =>
      hide ? hidePlace(place.id) : unhidePlace(place.id),
    onSuccess: async (saved, hide) => {
      if (filtered) {
        // The card is about to leave this page: focus goes to the page.
        onLeft(hide);
        setConfirming(false);
        await storeSavedPlace(queryClient, saved, queryKey);
        return;
      }
      // After unhide the focused button only changes its text; after hide
      // the question closes and focus returns to that button.
      if (hide) {
        focusToggle.current = true;
        setConfirming(false);
      }
      await storeSavedPlace(queryClient, saved);
    },
    onError: (err, hide) => {
      // The place is not there: close the question and show the list as
      // the server has it now.
      if (!isNotFound(err)) return;
      if (hide) {
        focusToggle.current = true;
        setConfirming(false);
      }
      void queryClient.invalidateQueries({ queryKey: ADMIN_PLACE_LISTS_KEY });
    },
  });

  useEffect(() => {
    if (confirming) {
      cancelArea.current?.querySelector('button')?.focus();
    } else if (focusToggle.current) {
      focusToggle.current = false;
      toggleArea.current?.querySelector('button')?.focus();
    }
  }, [confirming]);

  const cancel = () => {
    if (toggle.isPending) return;
    focusToggle.current = true;
    setConfirming(false);
  };

  const toggleError =
    toggle.error === null || isNotFound(toggle.error)
      ? null
      : anyErrorMessage(toggle.error);

  return (
    <li className={styles.item}>
      {place.photo_url !== null && (
        // The name next to it says what it shows.
        <img src={place.photo_url} alt="" className={styles.thumb} />
      )}
      <p id={nameId} className={styles.phrase}>
        {place.name}
      </p>
      {place.hidden && <span className={styles.badge}>{HIDDEN_LABEL}</span>}
      <dl className={styles.facts}>
        <div>
          <dt>Quận</dt>
          <dd>{place.district}</dd>
        </div>
        <div>
          <dt>Loại hình</dt>
          <dd>{CATEGORY_LABELS[place.category]}</dd>
        </div>
        <div>
          <dt>Giá</dt>
          <dd>{priceRange(place.price_min_vnd, place.price_max_vnd)}</dd>
        </div>
        <div>
          <dt>Điểm</dt>
          <dd>{formatRating(place.rating)}</dd>
        </div>
      </dl>
      {confirming ? (
        <div
          role="alertdialog"
          aria-labelledby={questionId}
          aria-describedby={nameId}
          className={styles.confirm}
          onKeyDown={(event) => {
            if (event.key !== 'Escape') return;
            event.preventDefault();
            cancel();
          }}
        >
          <p id={questionId}>{HIDE_QUESTION}</p>
          <p className={styles.hint}>{HIDE_NOTE}</p>
          <FormMessage message={toggleError} />
          <div className={styles.row}>
            <Button
              aria-disabled={stale || toggle.isPending}
              onClick={() => {
                if (!stale && !toggle.isPending) toggle.mutate(true);
              }}
            >
              Ẩn
            </Button>
            <span ref={cancelArea} className={styles.rowItem}>
              <Button
                variant="secondary"
                aria-disabled={toggle.isPending}
                onClick={cancel}
              >
                Thôi
              </Button>
            </span>
          </div>
        </div>
      ) : (
        <>
          {place.hidden && <FormMessage message={toggleError} />}
          <div className={styles.row}>
            <Link
              to={`/admin/places/${encodeURIComponent(place.id)}`}
              className={styles.link}
              aria-describedby={nameId}
            >
              Sửa
            </Link>
            <span ref={toggleArea} className={styles.rowItem}>
              <Button
                variant="secondary"
                aria-describedby={nameId}
                aria-disabled={stale || toggle.isPending}
                onClick={() => {
                  if (stale || toggle.isPending) return;
                  if (toggle.isError) toggle.reset();
                  if (place.hidden) toggle.mutate(false);
                  else setConfirming(true);
                }}
              >
                {place.hidden ? 'Hiện' : 'Ẩn'}
              </Button>
            </span>
          </div>
        </>
      )}
    </li>
  );
}
