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
import type { AdminGiftIdeaDto } from '../../shared/api/types';
import { formatVndRange } from '../../shared/money';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { TextField } from '../../shared/ui/TextField';
import { anyErrorMessage } from '../auth/messages';
import { capitalizeFirst, GIFT_OCCASION_LABELS } from '../cat/occasions';
import styles from './AdminPages.module.css';
import { ADMIN_GIFT_IDEA_LISTS_KEY, storeSavedGiftIdea } from './cache';
import {
  adminGiftIdeasQueryKey,
  hideGiftIdea,
  listAdminGiftIdeas,
  unhideGiftIdea,
  type ListAdminGiftIdeasParams,
} from './giftIdeasApi';
import { SelectField } from './KeywordForm';
import { Pagination } from './Pagination';
import { retryUnlessClientError } from './retry';

const ADD_LABEL = 'Thêm ý tưởng quà';
const EMPTY_MESSAGE = 'Chưa có ý tưởng quà nào.';
const HIDE_QUESTION = 'Ẩn ý tưởng quà này?';
const HIDE_NOTE = 'Mèo sẽ không gợi ý món này nữa.';
const HIDDEN_LABEL = 'Đã ẩn';
const NO_TYPE = 'Không gắn loại';
/** For an empty list of tags or occasions. */
const NONE = 'Chưa có';
const SEARCH_TOO_LONG_MESSAGE = 'Cụm tìm dài tối đa 60 ký tự.';
const HIDDEN_MESSAGE = 'Đã ẩn ý tưởng quà.';
const SHOWN_MESSAGE = 'Đã hiện ý tưởng quà.';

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

/**
 * The server's 422 on `q` (`too_long` above 60 characters, `invalid` for
 * punctuation only), shown on the box.
 */
function searchErrorMessage(error: unknown): string | undefined {
  if (!(error instanceof ApiError) || error.status !== 422) return undefined;
  const code = error.fields?.q?.[0];
  if (code === undefined) return undefined;
  return code === 'too_long' ? SEARCH_TOO_LONG_MESSAGE : 'Giá trị chưa hợp lệ.';
}

/** "Ngày 8/3, sinh nhật người ấy". */
function occasionList(idea: AdminGiftIdeaDto): string {
  return capitalizeFirst(
    idea.occasions.map((code) => GIFT_OCCASION_LABELS[code]).join(', '),
  );
}

/** `/admin/gift-ideas`: every gift idea, hidden ones included. */
export function GiftIdeasPage() {
  const [visibility, setVisibility] = useState<Visibility>('all');
  // `q` is what was searched; `searchText` is what the box holds. The search
  // runs on submit only, so typing sends no request.
  const [q, setQ] = useState('');
  const [searchText, setSearchText] = useState('');
  const [page, setPage] = useState(1);
  // Page level, outside the list, so it is still there after the card is gone.
  const [announcement, setAnnouncement] = useState<string | null>(null);
  const headingRef = useRef<HTMLHeadingElement>(null);

  const params: ListAdminGiftIdeasParams = { page };
  if (visibility !== 'all') params.hidden = visibility === 'hidden';
  if (q !== '') params.q = q;
  const queryKey = adminGiftIdeasQueryKey(params);
  const query = useQuery({
    queryKey,
    queryFn: () => listAdminGiftIdeas(params),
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
        Kho quà
      </h1>
      <p>
        <Link to="/admin/gift-ideas/new" className={styles.link}>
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
            label="Tìm ý tưởng quà"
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
              aria-label="Danh sách ý tưởng quà"
              aria-busy={stale}
              className={styles.list}
            >
              {data.items.map((idea) => (
                <GiftIdeaItem
                  key={idea.id}
                  idea={idea}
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

function GiftIdeaItem({
  idea,
  stale,
  queryKey,
  filtered,
  onLeft,
}: {
  idea: AdminGiftIdeaDto;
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
      hide ? hideGiftIdea(idea.id) : unhideGiftIdea(idea.id),
    onSuccess: async (saved, hide) => {
      if (filtered) {
        // The card is about to leave this page: focus goes to the page.
        onLeft(hide);
        setConfirming(false);
        await storeSavedGiftIdea(queryClient, saved, queryKey);
        return;
      }
      // After unhide the focused button only changes its text; after hide
      // the question closes and focus returns to that button.
      if (hide) {
        focusToggle.current = true;
        setConfirming(false);
      }
      await storeSavedGiftIdea(queryClient, saved);
    },
    onError: (err, hide) => {
      // The idea is not there: close the question and show the list as
      // the server has it now.
      if (!isNotFound(err)) return;
      if (hide) {
        focusToggle.current = true;
        setConfirming(false);
      }
      void queryClient.invalidateQueries({
        queryKey: ADMIN_GIFT_IDEA_LISTS_KEY,
      });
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
      <p id={nameId} className={styles.phrase}>
        {idea.name}
      </p>
      {idea.hidden && <span className={styles.badge}>{HIDDEN_LABEL}</span>}
      <dl className={styles.facts}>
        <div>
          <dt>Loại quà</dt>
          <dd>{idea.gift_type ?? NO_TYPE}</dd>
        </div>
        <div>
          <dt>Giá</dt>
          <dd>{formatVndRange(idea.price_min_vnd, idea.price_max_vnd)}</dd>
        </div>
        <div>
          <dt>Thẻ</dt>
          <dd>{idea.tags.length === 0 ? NONE : idea.tags.join(', ')}</dd>
        </div>
        <div>
          <dt>Dịp phù hợp</dt>
          <dd>{idea.occasions.length === 0 ? NONE : occasionList(idea)}</dd>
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
          {idea.hidden && <FormMessage message={toggleError} />}
          <div className={styles.row}>
            <Link
              to={`/admin/gift-ideas/${encodeURIComponent(idea.id)}`}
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
                  if (idea.hidden) toggle.mutate(false);
                  else setConfirming(true);
                }}
              >
                {idea.hidden ? 'Hiện' : 'Ẩn'}
              </Button>
            </span>
          </div>
        </>
      )}
    </li>
  );
}
