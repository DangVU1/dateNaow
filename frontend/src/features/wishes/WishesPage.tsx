import {
  useMutation,
  useQuery,
  useQueryClient,
  type QueryClient,
} from '@tanstack/react-query';
import {
  useEffect,
  useId,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
  type RefObject,
} from 'react';
import { Link } from 'react-router';
import { ApiError } from '../../shared/api/errors';
import type { WishDto, WishesDto } from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { TextField } from '../../shared/ui/TextField';
import { anyErrorMessage } from '../auth/messages';
import {
  createWish,
  deleteWish,
  getWishes,
  updateWish,
  wishesQueryKey,
} from './api';
import styles from './WishesPage.module.css';

/** A wish is one line of at most 200 characters (P21). */
const MAX_LENGTH = 200;
const ADD_LABEL = 'Thêm mong muốn';
const EDIT_LABEL = 'Sửa mong muốn';
const PLACEHOLDER = 'Ví dụ: Dạo này mệt quá, rất muốn có hộp nến thơm tầm 300k';
const PRIVACY_NOTE =
  'Người ấy không bao giờ thấy danh sách này. Mèo chỉ chọn sẵn một món hợp ngân sách cho người ấy.';
const EMPTY_MESSAGE = 'Chưa có mong muốn nào. Bạn muốn được tặng gì?';
const LIMIT_MESSAGE = 'Bạn đã có 100 mong muốn rồi. Xóa bớt rồi thêm nhé.';
const DELETE_QUESTION = 'Xóa mong muốn này?';
const DELETED_ELSEWHERE_MESSAGE = 'Mong muốn này đã bị xóa.';

function wishErrorMessage(err: unknown): string {
  if (err instanceof ApiError && err.code === 'limit_reached') {
    return LIMIT_MESSAGE;
  }
  return anyErrorMessage(err);
}

/** Escape acts as "Thôi" in the edit form and the delete question. */
function isEscape(event: KeyboardEvent<HTMLElement>): boolean {
  if (event.key !== 'Escape') return false;
  event.preventDefault();
  return true;
}

function isNotFound(err: unknown): boolean {
  return err instanceof ApiError && err.status === 404;
}

/**
 * Applies `change` to the cached list, then refetches to match the server.
 * A refetch already running is cancelled first, so its older answer cannot
 * overwrite the change.
 */
async function updateCachedWishes(
  queryClient: QueryClient,
  change: (wishes: WishDto[]) => WishDto[],
) {
  await queryClient.cancelQueries({ queryKey: wishesQueryKey });
  const current = queryClient.getQueryData<WishesDto>(wishesQueryKey);
  if (current !== undefined) {
    queryClient.setQueryData<WishesDto>(wishesQueryKey, {
      wishes: change(current.wishes),
    });
  }
  void queryClient.invalidateQueries({ queryKey: wishesQueryKey });
}

export function WishesPage() {
  const query = useQuery({ queryKey: wishesQueryKey, queryFn: getWishes });
  const addArea = useRef<HTMLFormElement>(null);
  // Page level, outside the list, so it is still there after the item is gone.
  const [announcement, setAnnouncement] = useState<string | null>(null);
  const focusAddInput = () => {
    addArea.current?.querySelector<HTMLInputElement>('input')?.focus();
  };

  return (
    <section className={styles.page}>
      <h1 className={styles.title}>Mong muốn của mình</h1>
      <p className={styles.note}>{PRIVACY_NOTE}</p>
      <AddWishForm
        formRef={addArea}
        onInput={() => {
          setAnnouncement(null);
        }}
      />
      <p role="status" className={styles.note}>
        {announcement}
      </p>
      {query.isPending ? (
        <LoadingStatus />
      ) : query.isError ? (
        <FormMessage message={anyErrorMessage(query.error)} />
      ) : query.data.wishes.length === 0 ? (
        <p className={styles.note}>{EMPTY_MESSAGE}</p>
      ) : (
        <ul className={styles.list}>
          {query.data.wishes.map((wish) => (
            <WishItem
              key={wish.id}
              wish={wish}
              onDeleted={focusAddInput}
              onGoneElsewhere={() => {
                setAnnouncement(DELETED_ELSEWHERE_MESSAGE);
                focusAddInput();
              }}
            />
          ))}
        </ul>
      )}
      <p>
        <Link to="/" className={styles.link}>
          Về trang chủ
        </Link>
      </p>
    </section>
  );
}

function AddWishForm({
  formRef,
  onInput,
}: {
  formRef: RefObject<HTMLFormElement | null>;
  onInput: () => void;
}) {
  const queryClient = useQueryClient();
  const [body, setBody] = useState('');
  const create = useMutation({
    mutationFn: (text: string) => createWish(text),
    onSuccess: async (created, sent) => {
      // Cleared only if it still holds what was sent.
      setBody((current) => (current === sent ? '' : current));
      await updateCachedWishes(queryClient, (wishes) =>
        wishes.some((w) => w.id === created.id) ? wishes : [...wishes, created],
      );
    },
  });
  const blank = body.trim() === '';

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (create.isPending || blank) return;
    create.mutate(body);
  };

  return (
    <form
      ref={formRef}
      aria-label={ADD_LABEL}
      className={styles.card}
      onSubmit={submit}
      noValidate
    >
      <TextField
        label={ADD_LABEL}
        placeholder={PLACEHOLDER}
        maxLength={MAX_LENGTH}
        autoComplete="off"
        enterKeyHint="done"
        readOnly={create.isPending}
        value={body}
        onChange={(event) => {
          setBody(event.target.value);
          onInput();
          // Only a finished error is cleared: `reset()` on a running mutation
          // would drop `isPending` and allow a second request.
          if (create.isError) create.reset();
        }}
      />
      <FormMessage
        message={create.error === null ? null : wishErrorMessage(create.error)}
      />
      {/* Never `disabled`: that would drop keyboard focus to the page while
          saving. `submit` ignores blank text and a running save. */}
      <Button type="submit" aria-disabled={create.isPending}>
        Lưu
      </Button>
    </form>
  );
}

type Mode = 'view' | 'edit' | 'confirm';

function WishItem({
  wish,
  onDeleted,
  onGoneElsewhere,
}: {
  wish: WishDto;
  onDeleted: () => void;
  onGoneElsewhere: () => void;
}) {
  const queryClient = useQueryClient();
  const [mode, setMode] = useState<Mode>('view');
  const [draft, setDraft] = useState(wish.body);
  const bodyId = useId();
  const questionId = useId();
  const editButtonArea = useRef<HTMLSpanElement>(null);
  const deleteButtonArea = useRef<HTMLSpanElement>(null);
  const editArea = useRef<HTMLFormElement>(null);
  const cancelArea = useRef<HTMLSpanElement>(null);
  // Which trigger gets focus back when the item returns to "view".
  const returnFocus = useRef<'edit' | 'delete' | null>(null);

  const removeFromCache = () =>
    updateCachedWishes(queryClient, (wishes) =>
      wishes.filter((w) => w.id !== wish.id),
    );

  const save = useMutation({
    mutationFn: (text: string) => updateWish(wish.id, text),
    onSuccess: async (updated) => {
      returnFocus.current = 'edit';
      setMode('view');
      await updateCachedWishes(queryClient, (wishes) =>
        wishes.map((w) => (w.id === updated.id ? updated : w)),
      );
    },
    onError: async (err) => {
      // Deleted on another device: drop it like a delete and say so.
      if (isNotFound(err)) {
        onGoneElsewhere();
        await removeFromCache();
      }
    },
  });
  const remove = useMutation({
    mutationFn: () => deleteWish(wish.id),
    onSuccess: async () => {
      onDeleted();
      await removeFromCache();
    },
    onError: async (err) => {
      // Already gone: the outcome the user asked for.
      if (isNotFound(err)) {
        onDeleted();
        await removeFromCache();
      }
    },
  });

  useEffect(() => {
    if (mode === 'edit') {
      editArea.current?.querySelector<HTMLInputElement>('input')?.focus();
    } else if (mode === 'confirm') {
      cancelArea.current?.querySelector<HTMLButtonElement>('button')?.focus();
    } else if (returnFocus.current !== null) {
      const area =
        returnFocus.current === 'edit' ? editButtonArea : deleteButtonArea;
      returnFocus.current = null;
      area.current?.querySelector<HTMLButtonElement>('button')?.focus();
    }
  }, [mode]);

  const cancelEdit = () => {
    returnFocus.current = 'edit';
    setMode('view');
  };
  const cancelDelete = () => {
    returnFocus.current = 'delete';
    setMode('view');
  };

  if (mode === 'edit') {
    const blank = draft.trim() === '';
    const submit = (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (save.isPending || blank) return;
      save.mutate(draft);
    };
    return (
      <li className={styles.item}>
        <form
          ref={editArea}
          className={styles.edit}
          onSubmit={submit}
          onKeyDown={(event) => {
            if (isEscape(event) && !save.isPending) cancelEdit();
          }}
          noValidate
        >
          <TextField
            label={EDIT_LABEL}
            maxLength={MAX_LENGTH}
            autoComplete="off"
            enterKeyHint="done"
            readOnly={save.isPending}
            value={draft}
            onChange={(event) => {
              setDraft(event.target.value);
              if (save.isError) save.reset();
            }}
          />
          <FormMessage
            message={save.error === null ? null : wishErrorMessage(save.error)}
          />
          <div className={styles.row}>
            <Button type="submit" aria-disabled={save.isPending}>
              Lưu
            </Button>
            <Button
              variant="secondary"
              aria-disabled={save.isPending}
              onClick={() => {
                if (!save.isPending) cancelEdit();
              }}
            >
              Thôi
            </Button>
          </div>
        </form>
      </li>
    );
  }

  return (
    <li className={styles.item}>
      <p id={bodyId} className={styles.body}>
        {wish.body}
      </p>
      {mode === 'confirm' ? (
        <div
          role="alertdialog"
          aria-labelledby={questionId}
          aria-describedby={bodyId}
          className={styles.confirm}
          onKeyDown={(event) => {
            if (isEscape(event) && !remove.isPending) cancelDelete();
          }}
        >
          <p id={questionId}>{DELETE_QUESTION}</p>
          <FormMessage
            message={
              remove.error === null ? null : anyErrorMessage(remove.error)
            }
          />
          <div className={styles.row}>
            <Button
              aria-disabled={remove.isPending}
              onClick={() => {
                if (!remove.isPending) remove.mutate();
              }}
            >
              Xóa
            </Button>
            <span ref={cancelArea} className={styles.rowItem}>
              <Button
                variant="secondary"
                aria-disabled={remove.isPending}
                onClick={() => {
                  if (!remove.isPending) cancelDelete();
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
              aria-describedby={bodyId}
              onClick={() => {
                setDraft(wish.body);
                if (!save.isPending) save.reset();
                setMode('edit');
              }}
            >
              Sửa
            </Button>
          </span>
          <span ref={deleteButtonArea} className={styles.rowItem}>
            <Button
              variant="secondary"
              aria-describedby={bodyId}
              onClick={() => {
                remove.reset();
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
