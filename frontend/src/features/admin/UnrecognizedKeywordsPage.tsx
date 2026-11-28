import {
  keepPreviousData,
  useMutation,
  useQuery,
  useQueryClient,
  type QueryKey,
} from '@tanstack/react-query';
import { useEffect, useId, useRef, useState } from 'react';
import { Link } from 'react-router';
import { ApiError, isNotFound } from '../../shared/api/errors';
import type { UnrecognizedKeywordDto } from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { anyErrorMessage } from '../auth/messages';
import styles from './AdminPages.module.css';
import {
  createKeyword,
  dismissUnrecognized,
  listUnrecognized,
  unrecognizedQueryKey,
} from './api';
import { dropFromPage, removeFromPage } from './cache';
import { KeywordForm } from './KeywordForm';
import { Pagination } from './Pagination';

const EXPLANATION =
  'Các cụm từ người dùng hay viết mà từ điển chưa biết. Chỉ hiện cụm có từ 3 người trở lên, không kèm câu gốc.';
const ADD_LABEL = 'Thêm vào từ điển';
const DISMISS_NOTE = 'Cụm này có thể hiện lại nếu lại có 3 người viết.';
const EMPTY_MESSAGE = 'Chưa có cụm nào.';
const ADDED_MESSAGE = 'Đã thêm vào từ điển.';
const DISMISSED_MESSAGE = 'Đã bỏ qua cụm này.';
const STOPWORD_MESSAGE = 'Cụm này sẽ không hiện lại.';

function isKeywordExists(err: unknown): boolean {
  return err instanceof ApiError && err.code === 'keyword_exists';
}

export function UnrecognizedKeywordsPage() {
  const [page, setPage] = useState(1);
  // Page level, outside the list, so it is still there after the row is gone.
  const [announcement, setAnnouncement] = useState<string | null>(null);
  const headingRef = useRef<HTMLHeadingElement>(null);
  const queryKey = unrecognizedQueryKey(page);
  const query = useQuery({
    queryKey,
    queryFn: () => listUnrecognized(page),
    // Keeps the list and the page buttons (and their focus) while the next
    // page loads.
    placeholderData: keepPreviousData,
  });
  // Rows from the previous page are on screen under the new page's key, so
  // their actions would update the wrong cache entry: they wait.
  const stale = query.isPlaceholderData;

  /** A row is gone: say why, move focus off it, step back from an empty page. */
  const onRowRemoved = (message: string) => {
    setAnnouncement(message);
    headingRef.current?.focus();
    if (page > 1 && query.data?.items.length === 1) setPage(page - 1);
  };

  const data = query.data;
  return (
    <section className={styles.page}>
      <h1 ref={headingRef} tabIndex={-1} className={styles.title}>
        Từ khóa chưa nhận ra
      </h1>
      <p className={styles.note}>{EXPLANATION}</p>
      <p role="status" className={styles.note}>
        {announcement}
      </p>
      {data === undefined ? (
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
              aria-label="Danh sách cụm chưa nhận ra"
              aria-busy={stale}
              className={styles.list}
            >
              {data.items.map((item) => (
                <UnrecognizedItem
                  key={item.id}
                  item={item}
                  queryKey={queryKey}
                  stale={stale}
                  onRemoved={onRowRemoved}
                  announce={setAnnouncement}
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

function UnrecognizedItem({
  item,
  queryKey,
  stale,
  onRemoved,
  announce,
}: {
  item: UnrecognizedKeywordDto;
  queryKey: QueryKey;
  /** The row belongs to the previous page while the next one loads. */
  stale: boolean;
  onRemoved: (message: string) => void;
  announce: (message: string | null) => void;
}) {
  const queryClient = useQueryClient();
  const [adding, setAdding] = useState(false);
  const phraseId = useId();
  const noteId = useId();
  const addButtonArea = useRef<HTMLSpanElement>(null);
  const focusAddOnClose = useRef(false);

  const dismiss = useMutation({
    mutationFn: () => dismissUnrecognized(item.id),
    onSuccess: async () => {
      onRemoved(DISMISSED_MESSAGE);
      await removeFromPage(queryClient, queryKey, item.id);
    },
    onError: async (err) => {
      // Already gone: the outcome the admin asked for.
      if (isNotFound(err)) {
        onRemoved(DISMISSED_MESSAGE);
        await removeFromPage(queryClient, queryKey, item.id);
      }
    },
  });
  // Stored as a stopword, the server drops the phrase from this list.
  const neverShow = useMutation({
    mutationFn: () => createKeyword({ kind: 'stopword', phrase: item.phrase }),
    onSuccess: async () => {
      onRemoved(STOPWORD_MESSAGE);
      await removeFromPage(queryClient, queryKey, item.id);
    },
    onError: async (err) => {
      // Already a stopword: the outcome the admin asked for.
      if (isKeywordExists(err)) {
        onRemoved(STOPWORD_MESSAGE);
        await removeFromPage(queryClient, queryKey, item.id);
      }
    },
  });
  const busy = stale || dismiss.isPending || neverShow.isPending;

  useEffect(() => {
    if (!adding && focusAddOnClose.current) {
      focusAddOnClose.current = false;
      addButtonArea.current?.querySelector('button')?.focus();
    }
  }, [adding]);

  const startAction = () => {
    announce(null);
    if (dismiss.isError) dismiss.reset();
    if (neverShow.isError) neverShow.reset();
  };

  const closeForm = () => {
    focusAddOnClose.current = true;
    setAdding(false);
  };

  const error = dismiss.error ?? neverShow.error;
  const errorMessage =
    error === null || isNotFound(error) || isKeywordExists(error)
      ? null
      : anyErrorMessage(error);

  return (
    <li className={styles.item}>
      <p id={phraseId} className={styles.phrase}>
        {item.phrase}
      </p>
      <dl className={styles.facts}>
        <div>
          <dt>Số người</dt>
          <dd>{`${String(item.user_count)} người`}</dd>
        </div>
      </dl>
      {adding ? (
        <KeywordForm
          label={ADD_LABEL}
          initialPhrase={item.phrase}
          onSaved={(saved) => {
            // The server dropped the phrase only if it was stored unchanged.
            if (saved.phrase === item.phrase) {
              onRemoved(ADDED_MESSAGE);
              dropFromPage(queryClient, queryKey, item.id);
            } else {
              announce(ADDED_MESSAGE);
              closeForm();
            }
          }}
          onCancel={closeForm}
        />
      ) : (
        <>
          <FormMessage message={errorMessage} />
          <div className={styles.row}>
            <span ref={addButtonArea} className={styles.rowItem}>
              <Button
                aria-describedby={phraseId}
                aria-disabled={busy}
                onClick={() => {
                  if (busy) return;
                  startAction();
                  setAdding(true);
                }}
              >
                {ADD_LABEL}
              </Button>
            </span>
            <span className={styles.rowItem}>
              <Button
                variant="secondary"
                aria-describedby={`${phraseId} ${noteId}`}
                aria-disabled={busy}
                onClick={() => {
                  if (busy) return;
                  startAction();
                  dismiss.mutate();
                }}
              >
                Bỏ qua
              </Button>
              <span id={noteId} className={styles.hint}>
                {DISMISS_NOTE}
              </span>
            </span>
            <span className={styles.rowItem}>
              <Button
                variant="secondary"
                aria-describedby={phraseId}
                aria-disabled={busy}
                onClick={() => {
                  if (busy) return;
                  startAction();
                  neverShow.mutate();
                }}
              >
                Không bao giờ hiện lại
              </Button>
            </span>
          </div>
        </>
      )}
    </li>
  );
}
