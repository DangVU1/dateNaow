import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  useEffect,
  useId,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
  type RefObject,
} from 'react';
import { Link, useSearchParams } from 'react-router';
import { ApiError } from '../../shared/api/errors';
import type { PartnerNoteDto, PartnerNotesDto } from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { TextField } from '../../shared/ui/TextField';
import { anyErrorMessage } from '../auth/messages';
import {
  createPartnerNote,
  deletePartnerNote,
  getPartnerNotes,
  partnerNotesQueryKey,
  updatePartnerNote,
} from './api';
import { BirthdayForm } from './BirthdayForm';
import styles from './PartnerNotesPage.module.css';

const MAX_NOTE_LENGTH = 500;
const LIMIT_MESSAGE = 'Bạn đã có 100 ghi chú rồi. Xóa bớt rồi thêm nhé.';
const GONE_MESSAGE = 'Ghi chú này đã bị xóa.';

function noteErrorMessage(err: unknown): string {
  if (err instanceof ApiError && err.code === 'limit_reached') {
    return LIMIT_MESSAGE;
  }
  return anyErrorMessage(err);
}

function isNotFound(err: unknown): boolean {
  return err instanceof ApiError && err.status === 404;
}

/** Applies `change` to the cached notes, if they are loaded. */
function updateNotes(
  old: PartnerNotesDto | undefined,
  change: (notes: PartnerNoteDto[]) => PartnerNoteDto[],
): PartnerNotesDto | undefined {
  return old === undefined ? old : { ...old, notes: change(old.notes) };
}

/** Moves focus to the first button inside `area`, if it is on the page. */
function focusButtonIn(area: RefObject<HTMLElement | null>) {
  area.current?.querySelector<HTMLButtonElement>('button')?.focus();
}

export function PartnerNotesPage() {
  const [searchParams] = useSearchParams();
  const fromUpdate = searchParams.get('from') === 'update';
  const query = useQuery({
    queryKey: partnerNotesQueryKey,
    queryFn: getPartnerNotes,
  });

  return (
    <section className={styles.page}>
      <h1 className={styles.title}>Về người ấy</h1>
      <p className={styles.note}>
        Chỉ mình bạn thấy những ghi chú này, kể cả khi đã liên kết.
      </p>
      {fromUpdate && (
        <p className={styles.reminder}>
          <Link to="/wishes" className={styles.link}>
            Xem lại cả danh sách mong muốn của bạn nhé
          </Link>
        </p>
      )}
      {query.isPending ? (
        <LoadingStatus />
      ) : query.isError ? (
        <FormMessage message={anyErrorMessage(query.error)} />
      ) : (
        <>
          <BirthdayForm saved={query.data.birthday} />
          <NotesSection notes={query.data.notes} />
        </>
      )}
      <p>
        <Link to="/" className={styles.link}>
          Về trang chủ
        </Link>
      </p>
    </section>
  );
}

function NotesSection({ notes }: { notes: PartnerNoteDto[] }) {
  const headingId = useId();
  const addArea = useRef<HTMLDivElement>(null);
  // Outside the rows, so it is still there when the row it is about is gone.
  const [announcement, setAnnouncement] = useState<string | null>(null);

  const focusAddInput = () => {
    addArea.current?.querySelector('input')?.focus();
  };

  return (
    <div className={styles.card}>
      <h2 id={headingId} className={styles.heading}>
        Ghi chú
      </h2>
      <div ref={addArea}>
        <AddNoteForm
          onAdded={focusAddInput}
          onTyping={() => {
            setAnnouncement(null);
          }}
        />
      </div>
      <p role="status" className={styles.note}>
        {announcement}
      </p>
      {notes.length === 0 ? (
        <p className={styles.note}>Chưa có ghi chú nào.</p>
      ) : (
        <ul aria-labelledby={headingId} className={styles.list}>
          {notes.map((note) => (
            <NoteItem
              key={note.id}
              note={note}
              // The row and its buttons are gone: go back to the add input
              // rather than to the top of the page.
              onDeleted={focusAddInput}
              onGone={() => {
                setAnnouncement(GONE_MESSAGE);
                focusAddInput();
              }}
            />
          ))}
        </ul>
      )}
    </div>
  );
}

function AddNoteForm({
  onAdded,
  onTyping,
}: {
  onAdded: () => void;
  onTyping: () => void;
}) {
  const queryClient = useQueryClient();
  const [body, setBody] = useState('');
  const add = useMutation({
    mutationFn: (text: string) => createPartnerNote(text),
    onSuccess: async (created, sent) => {
      await queryClient.cancelQueries({ queryKey: partnerNotesQueryKey });
      queryClient.setQueryData<PartnerNotesDto>(partnerNotesQueryKey, (old) =>
        updateNotes(old, (notes) => [...notes, created]),
      );
      void queryClient.invalidateQueries({ queryKey: partnerNotesQueryKey });
      setBody((current) => (current === sent ? '' : current));
      onAdded();
    },
  });
  const pending = add.isPending;
  const blank = body.trim() === '';

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (pending || blank) return;
    add.mutate(body);
  };

  return (
    <form className={styles.addForm} onSubmit={submit} noValidate>
      <TextField
        label="Thêm ghi chú"
        placeholder="Ví dụ: Thích đồ ngọt, dị ứng tôm"
        autoComplete="off"
        maxLength={MAX_NOTE_LENGTH}
        readOnly={pending}
        value={body}
        onChange={(event) => {
          if (pending) return;
          setBody(event.target.value);
          onTyping();
          // Only a settled error: `reset()` while pending would detach the
          // running request and let a second one through.
          if (add.isError) add.reset();
        }}
      />
      <FormMessage
        message={add.error === null ? null : noteErrorMessage(add.error)}
      />
      {/* `aria-disabled`, not `disabled`: a disabled button drops focus. */}
      <Button type="submit" aria-disabled={pending || blank}>
        Thêm
      </Button>
    </form>
  );
}

type Mode = 'view' | 'edit' | 'confirmDelete';

function NoteItem({
  note,
  onDeleted,
  onGone,
}: {
  note: PartnerNoteDto;
  onDeleted: () => void;
  onGone: () => void;
}) {
  const queryClient = useQueryClient();
  const bodyId = useId();
  const questionId = useId();
  const [mode, setMode] = useState<Mode>('view');
  const [draft, setDraft] = useState(note.body);
  const editArea = useRef<HTMLSpanElement>(null);
  const deleteArea = useRef<HTMLSpanElement>(null);
  const cancelArea = useRef<HTMLDivElement>(null);
  // Which button gets focus back once the view mode is shown again.
  const returnFocusTo = useRef<RefObject<HTMLSpanElement | null> | null>(null);

  /** Drops this note from the cache, then checks with the server. */
  const dropFromCache = async () => {
    await queryClient.cancelQueries({ queryKey: partnerNotesQueryKey });
    queryClient.setQueryData<PartnerNotesDto>(partnerNotesQueryKey, (old) =>
      updateNotes(old, (notes) => notes.filter((n) => n.id !== note.id)),
    );
    void queryClient.invalidateQueries({ queryKey: partnerNotesQueryKey });
  };

  const save = useMutation({
    mutationFn: (text: string) => updatePartnerNote(note.id, text),
    onSuccess: async (updated) => {
      await queryClient.cancelQueries({ queryKey: partnerNotesQueryKey });
      queryClient.setQueryData<PartnerNotesDto>(partnerNotesQueryKey, (old) =>
        updateNotes(old, (notes) =>
          notes.map((n) => (n.id === updated.id ? updated : n)),
        ),
      );
      void queryClient.invalidateQueries({ queryKey: partnerNotesQueryKey });
      returnFocusTo.current = editArea;
      setMode('view');
    },
    onError: async (err) => {
      // Deleted on another device: the row goes and the page says why.
      if (isNotFound(err)) {
        await dropFromCache();
        onGone();
      }
    },
  });
  const remove = useMutation({
    mutationFn: async () => {
      try {
        await deletePartnerNote(note.id);
      } catch (err) {
        // Already deleted (another device): the result is the same.
        if (!isNotFound(err)) throw err;
      }
    },
    onSuccess: async () => {
      await dropFromCache();
      onDeleted();
    },
  });

  useEffect(() => {
    if (mode === 'confirmDelete') {
      // Opening the question focuses the safe choice.
      focusButtonIn(cancelArea);
    } else if (mode === 'view' && returnFocusTo.current !== null) {
      focusButtonIn(returnFocusTo.current);
      returnFocusTo.current = null;
    }
  }, [mode]);

  const backToView = (focus: RefObject<HTMLSpanElement | null>) => {
    returnFocusTo.current = focus;
    setMode('view');
  };

  const cancelEdit = () => {
    if (save.isPending) return;
    backToView(editArea);
  };

  const cancelDelete = () => {
    if (remove.isPending) return;
    backToView(deleteArea);
  };

  const onEscape = (event: KeyboardEvent, cancel: () => void) => {
    if (event.key === 'Escape') {
      event.preventDefault();
      cancel();
    }
  };

  const submitEdit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (save.isPending || draft.trim() === '') return;
    save.mutate(draft);
  };

  if (mode === 'edit') {
    return (
      <li className={styles.item}>
        <form
          className={styles.editForm}
          onSubmit={submitEdit}
          onKeyDown={(event) => {
            onEscape(event, cancelEdit);
          }}
          noValidate
        >
          <TextField
            label="Sửa ghi chú"
            autoComplete="off"
            maxLength={MAX_NOTE_LENGTH}
            // Opening the editor puts the cursor in it.
            autoFocus
            readOnly={save.isPending}
            value={draft}
            onChange={(event) => {
              if (save.isPending) return;
              setDraft(event.target.value);
              if (save.isError) save.reset();
            }}
          />
          <FormMessage
            message={save.error === null ? null : anyErrorMessage(save.error)}
          />
          <div className={styles.row}>
            <Button
              type="submit"
              aria-disabled={save.isPending || draft.trim() === ''}
            >
              Lưu
            </Button>
            <Button
              variant="secondary"
              aria-disabled={save.isPending}
              onClick={cancelEdit}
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
        {note.body}
      </p>
      {mode === 'confirmDelete' ? (
        <div
          role="alertdialog"
          aria-labelledby={questionId}
          aria-describedby={bodyId}
          className={styles.confirm}
          onKeyDown={(event) => {
            onEscape(event, cancelDelete);
          }}
        >
          <p id={questionId}>Xóa ghi chú này?</p>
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
            <div ref={cancelArea} className={styles.rowItem}>
              <Button
                variant="secondary"
                aria-disabled={remove.isPending}
                onClick={cancelDelete}
              >
                Thôi
              </Button>
            </div>
          </div>
        </div>
      ) : (
        <div className={styles.row}>
          <span ref={editArea} className={styles.rowItem}>
            <Button
              variant="secondary"
              aria-describedby={bodyId}
              onClick={() => {
                setDraft(note.body);
                save.reset();
                setMode('edit');
              }}
            >
              Sửa
            </Button>
          </span>
          <span ref={deleteArea} className={styles.rowItem}>
            <Button
              variant="secondary"
              aria-describedby={bodyId}
              onClick={() => {
                remove.reset();
                setMode('confirmDelete');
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
