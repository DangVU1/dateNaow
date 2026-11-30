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
import type { KeywordDto, KeywordKind, Paged } from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { TextField } from '../../shared/ui/TextField';
import { anyErrorMessage } from '../auth/messages';
import styles from './AdminPages.module.css';
import {
  deleteKeyword,
  keywordsQueryKey,
  listKeywords,
  type ListKeywordsParams,
} from './api';
import { removeFromPage } from './cache';
import { KeywordForm, SelectField } from './KeywordForm';
import { isKeywordKind, KEYWORD_KINDS, KIND_LABELS } from './keywordKinds';
import { Pagination } from './Pagination';

const ADD_LABEL = 'Thêm từ khóa';
const EDIT_LABEL = 'Sửa từ khóa';
const DELETE_QUESTION = 'Xóa từ khóa này?';
const EMPTY_MESSAGE = 'Chưa có từ khóa nào.';
const DELETED_ELSEWHERE_MESSAGE = 'Từ khóa này đã bị xóa.';
const ADDED_MESSAGE = 'Đã thêm từ khóa.';
const SEARCH_TOO_LONG_MESSAGE = 'Cụm tìm dài tối đa 60 ký tự.';

/** A 4xx (such as a 422 for a too long `q`) will not change on retry. */
function retryList(failureCount: number, error: unknown): boolean {
  if (error instanceof ApiError && error.status >= 400 && error.status < 500) {
    return false;
  }
  return failureCount < 1;
}

/**
 * The server checks `q` (at most 60 NFC characters) and answers 422 with a
 * `q` field code; it is shown on the search box instead of the list.
 */
function searchErrorMessage(error: unknown): string | undefined {
  if (!(error instanceof ApiError) || error.status !== 422) return undefined;
  const code = error.fields?.q?.[0];
  if (code === undefined) return undefined;
  return code === 'too_long' ? SEARCH_TOO_LONG_MESSAGE : 'Giá trị chưa hợp lệ.';
}

export function KeywordsPage() {
  const [kind, setKind] = useState<KeywordKind | null>(null);
  // `q` is what was searched; `searchText` is what the box holds. The search
  // runs on submit only, so typing sends no request.
  const [q, setQ] = useState('');
  const [searchText, setSearchText] = useState('');
  const [page, setPage] = useState(1);
  const [adding, setAdding] = useState(false);
  // Page level, outside the list, so it is still there after the item is gone.
  const [announcement, setAnnouncement] = useState<string | null>(null);
  const headingRef = useRef<HTMLHeadingElement>(null);
  const addButtonArea = useRef<HTMLDivElement>(null);
  const focusAddOnClose = useRef(false);

  const params: ListKeywordsParams = { page };
  if (kind !== null) params.kind = kind;
  if (q.trim() !== '') params.q = q;
  const queryKey = keywordsQueryKey(params);
  const query = useQuery({
    queryKey,
    queryFn: () => listKeywords(params),
    // Keeps the list and the page buttons (and their focus) while the next
    // page loads.
    placeholderData: keepPreviousData,
    retry: retryList,
  });
  // Rows from the previous page are on screen under the new key, so their
  // actions would update the wrong cache entry: they wait.
  const stale = query.isPlaceholderData;
  const searchError = searchErrorMessage(query.error);

  /** The "Thêm từ khóa" button, or the heading while the add form is open. */
  const focusAddButton = () => {
    const button = addButtonArea.current?.querySelector('button');
    if (button) button.focus();
    else headingRef.current?.focus();
  };

  useEffect(() => {
    if (!adding && focusAddOnClose.current) {
      focusAddOnClose.current = false;
      focusAddButton();
    }
  }, [adding]);

  const closeAdd = () => {
    focusAddOnClose.current = true;
    setAdding(false);
  };
  const onAdded = () => {
    setAnnouncement(ADDED_MESSAGE);
    closeAdd();
  };

  /** A row is gone: focus a stable control; step back from an empty page. */
  const onRowRemoved = (message: string | null) => {
    setAnnouncement(message);
    focusAddButton();
    if (page > 1 && query.data?.items.length === 1) setPage(page - 1);
  };

  const search = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setQ(searchText.trim());
    setPage(1);
  };

  const data = query.data;
  return (
    <section className={styles.page}>
      <h1 ref={headingRef} tabIndex={-1} className={styles.title}>
        Từ điển từ khóa
      </h1>
      {adding ? (
        <KeywordForm label={ADD_LABEL} onSaved={onAdded} onCancel={closeAdd} />
      ) : (
        <div ref={addButtonArea}>
          <Button
            onClick={() => {
              setAnnouncement(null);
              setAdding(true);
            }}
          >
            {ADD_LABEL}
          </Button>
        </div>
      )}
      <div className={styles.filters}>
        <SelectField
          label="Lọc theo nhóm"
          value={kind ?? ''}
          onChange={(value) => {
            setKind(isKeywordKind(value) ? value : null);
            setPage(1);
          }}
        >
          <option value="">Tất cả</option>
          {KEYWORD_KINDS.map((k) => (
            <option key={k} value={k}>
              {KIND_LABELS[k]}
            </option>
          ))}
        </SelectField>
        <form role="search" className={styles.search} onSubmit={search}>
          <TextField
            label="Tìm cụm từ"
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
              aria-label="Danh sách từ khóa"
              aria-busy={stale}
              className={styles.list}
            >
              {data.items.map((keyword) => (
                <KeywordItem
                  key={keyword.id}
                  keyword={keyword}
                  queryKey={queryKey}
                  stale={stale}
                  onRemoved={() => {
                    onRowRemoved(null);
                  }}
                  onGoneElsewhere={() => {
                    onRowRemoved(DELETED_ELSEWHERE_MESSAGE);
                  }}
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

type Mode = 'view' | 'edit' | 'confirm';

function KeywordItem({
  keyword,
  queryKey,
  stale,
  onRemoved,
  onGoneElsewhere,
}: {
  keyword: KeywordDto;
  queryKey: QueryKey;
  /** The row belongs to the previous page while the next one loads. */
  stale: boolean;
  onRemoved: () => void;
  onGoneElsewhere: () => void;
}) {
  const queryClient = useQueryClient();
  const [mode, setMode] = useState<Mode>('view');
  const phraseId = useId();
  const questionId = useId();
  const editButtonArea = useRef<HTMLSpanElement>(null);
  const deleteButtonArea = useRef<HTMLSpanElement>(null);
  const cancelArea = useRef<HTMLSpanElement>(null);
  // Which trigger gets focus back when the item returns to "view".
  const returnFocus = useRef<'edit' | 'delete' | null>(null);

  const remove = useMutation({
    mutationFn: () => deleteKeyword(keyword.id),
    onSuccess: async () => {
      onRemoved();
      await removeFromPage(queryClient, queryKey, keyword.id);
    },
    onError: async (err) => {
      // Already gone: the outcome the admin asked for.
      if (isNotFound(err)) {
        onRemoved();
        await removeFromPage(queryClient, queryKey, keyword.id);
      }
    },
  });

  useEffect(() => {
    if (mode === 'confirm') {
      cancelArea.current?.querySelector('button')?.focus();
    } else if (mode === 'view' && returnFocus.current !== null) {
      const area =
        returnFocus.current === 'edit' ? editButtonArea : deleteButtonArea;
      returnFocus.current = null;
      area.current?.querySelector('button')?.focus();
    }
  }, [mode]);

  const backToView = (trigger: 'edit' | 'delete') => {
    returnFocus.current = trigger;
    setMode('view');
  };

  if (mode === 'edit') {
    return (
      <li className={styles.item}>
        <KeywordForm
          label={EDIT_LABEL}
          keyword={keyword}
          onSaved={(saved) => {
            queryClient.setQueryData<Paged<KeywordDto>>(queryKey, (current) =>
              current === undefined
                ? current
                : {
                    ...current,
                    items: current.items.map((k) =>
                      k.id === saved.id ? saved : k,
                    ),
                  },
            );
            backToView('edit');
          }}
          onCancel={() => {
            backToView('edit');
          }}
          onGone={() => {
            onGoneElsewhere();
            void removeFromPage(queryClient, queryKey, keyword.id);
          }}
        />
      </li>
    );
  }

  return (
    <li className={styles.item}>
      <p id={phraseId} className={styles.phrase}>
        {keyword.phrase}
      </p>
      <dl className={styles.facts}>
        <div>
          <dt>Nhóm</dt>
          <dd>{KIND_LABELS[keyword.kind]}</dd>
        </div>
        {keyword.gift_name !== null && (
          <div>
            <dt>Tên món</dt>
            <dd>{keyword.gift_name}</dd>
          </div>
        )}
        {keyword.tags.length > 0 && (
          <div>
            <dt>Thẻ</dt>
            <dd>{keyword.tags.join(', ')}</dd>
          </div>
        )}
        {keyword.replacement !== null && (
          <div>
            <dt>Thay bằng</dt>
            <dd>{keyword.replacement}</dd>
          </div>
        )}
      </dl>
      {mode === 'confirm' ? (
        <div
          role="alertdialog"
          aria-labelledby={questionId}
          aria-describedby={phraseId}
          className={styles.confirm}
          onKeyDown={(event) => {
            if (event.key !== 'Escape') return;
            event.preventDefault();
            if (!remove.isPending) backToView('delete');
          }}
        >
          <p id={questionId}>{DELETE_QUESTION}</p>
          <FormMessage
            message={
              remove.error === null || isNotFound(remove.error)
                ? null
                : anyErrorMessage(remove.error)
            }
          />
          <div className={styles.row}>
            <Button
              aria-disabled={stale || remove.isPending}
              onClick={() => {
                if (!stale && !remove.isPending) remove.mutate();
              }}
            >
              Xóa
            </Button>
            <span ref={cancelArea} className={styles.rowItem}>
              <Button
                variant="secondary"
                aria-disabled={remove.isPending}
                onClick={() => {
                  if (!remove.isPending) backToView('delete');
                }}
              >
                Thôi
              </Button>
            </span>
          </div>
        </div>
      ) : (
        <div className={styles.row}>
          <span ref={editButtonArea} className={styles.rowItem}>
            <Button
              variant="secondary"
              aria-describedby={phraseId}
              aria-disabled={stale}
              onClick={() => {
                if (!stale) setMode('edit');
              }}
            >
              Sửa
            </Button>
          </span>
          <span ref={deleteButtonArea} className={styles.rowItem}>
            <Button
              variant="secondary"
              aria-describedby={phraseId}
              aria-disabled={stale}
              onClick={() => {
                if (stale) return;
                if (remove.isError) remove.reset();
                setMode('confirm');
              }}
            >
              Xóa
            </Button>
          </span>
        </div>
      )}
    </li>
  );
}
