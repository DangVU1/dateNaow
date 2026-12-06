import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState, type ChangeEvent } from 'react';
import { ApiError, isNotFound } from '../../shared/api/errors';
import type { AdminPlaceDto } from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { anyErrorMessage } from '../auth/messages';
import styles from './AdminPages.module.css';
import { storeSavedPlace } from './cache';
import {
  adminPlacesRootKey,
  removePlacePhoto,
  uploadPlacePhoto,
} from './placesApi';

/** The server's limit (P39): 2 MiB. Larger files are never sent. */
export const MAX_PHOTO_BYTES = 2 * 1024 * 1024;
const ACCEPT = 'image/jpeg,image/png,image/webp';

// O8 (DECISIONS #36): photos are stored as uploaded, EXIF included.
const LOCATION_REMINDER =
  'Nên dùng ảnh đã xuất lại hoặc chụp màn hình; ảnh gốc từ điện thoại có thể chứa vị trí nơi chụp.';
const FORMAT_HINT = 'JPG, PNG hoặc WebP, tối đa 2 MB.';
const TOO_BIG_MESSAGE = 'Ảnh lớn hơn 2 MB.';
const UNSUPPORTED_MESSAGE = 'Chỉ nhận ảnh JPG, PNG hoặc WebP.';
const NO_PHOTO_MESSAGE = 'Chưa có ảnh.';
const REPLACE_NOTE = 'Lưu ảnh này sẽ thay ảnh hiện tại.';
const CHOSEN_MESSAGE = 'Đã chọn ảnh. Bấm “Lưu ảnh” để tải lên.';
const UPLOADING_MESSAGE = 'Đang tải ảnh lên…';
const UPLOADED_MESSAGE = 'Đã lưu ảnh.';
const REMOVED_MESSAGE = 'Đã xóa ảnh.';
const REMOVE_QUESTION = 'Xóa ảnh này?';

function uploadErrorMessage(err: unknown): string | null {
  if (err === null) return null;
  if (err instanceof ApiError) {
    if (err.status === 413) return TOO_BIG_MESSAGE;
    if (err.status === 422) {
      const code = err.fields?.photo?.[0];
      if (code === 'unsupported_type') return UNSUPPORTED_MESSAGE;
      if (code === 'required') return 'Bạn chọn ảnh nhé.';
    }
  }
  return anyErrorMessage(err);
}

/** A picked file waiting for "Lưu ảnh", with its local preview URL. */
interface Chosen {
  file: File;
  url: string;
}

type FocusTarget = 'input' | 'remove';

/**
 * The one photo of a place (edit page only). A picked file is checked for
 * size, previewed locally and only uploaded on "Lưu ảnh" (it replaces the
 * stored photo); removal asks first.
 */
export function PlacePhotoField({ place }: { place: AdminPlaceDto }) {
  const queryClient = useQueryClient();
  const inputId = useId();
  const errorId = useId();
  const questionId = useId();
  const [chosen, setChosen] = useState<Chosen | null>(null);
  const [tooBig, setTooBig] = useState(false);
  const [announcement, setAnnouncement] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const removeArea = useRef<HTMLSpanElement>(null);
  const cancelArea = useRef<HTMLSpanElement>(null);
  // Where focus goes after the next render that changes `chosen` or
  // `confirming`.
  const focusAfter = useRef<FocusTarget | null>(null);

  const upload = useMutation({
    mutationFn: (file: File) => uploadPlacePhoto(place.id, file),
    onSuccess: async (saved) => {
      await storeSavedPlace(queryClient, saved);
    },
  });

  const remove = useMutation({
    mutationFn: () => removePlacePhoto(place.id),
    onSuccess: async (saved) => {
      focusAfter.current = 'input';
      setConfirming(false);
      setAnnouncement(REMOVED_MESSAGE);
      await storeSavedPlace(queryClient, saved);
    },
    onError: (err) => {
      // No such place: close the question and reload what the server has.
      if (isNotFound(err)) {
        focusAfter.current = 'input';
        setConfirming(false);
        void queryClient.invalidateQueries({ queryKey: adminPlacesRootKey });
      }
    },
  });

  const busy = upload.isPending || remove.isPending;

  // The preview URL lives as long as its file is chosen (and the field).
  useEffect(() => {
    if (chosen === null) return;
    const { url } = chosen;
    return () => {
      URL.revokeObjectURL(url);
    };
  }, [chosen]);

  useEffect(() => {
    if (confirming) {
      cancelArea.current?.querySelector('button')?.focus();
      return;
    }
    const target = focusAfter.current;
    focusAfter.current = null;
    if (target === 'input') inputRef.current?.focus();
    else if (target === 'remove') {
      removeArea.current?.querySelector('button')?.focus();
    }
  }, [confirming, chosen]);

  const choose = (event: ChangeEvent<HTMLInputElement>) => {
    const input = event.currentTarget;
    const file = input.files?.[0];
    // Cleared so that picking the same file again still fires a change.
    input.value = '';
    if (busy || file === undefined) return;
    setAnnouncement(null);
    // Only a finished error is cleared (never a running mutation).
    if (upload.isError) upload.reset();
    if (file.size > MAX_PHOTO_BYTES) {
      setTooBig(true);
      setChosen(null);
      return;
    }
    setTooBig(false);
    // Focus stays on the picker (where the browser returns it after the
    // file dialog); "Lưu ảnh" is the next control and is announced.
    setChosen({ file, url: URL.createObjectURL(file) });
    setAnnouncement(CHOSEN_MESSAGE);
  };

  const save = () => {
    if (busy || chosen === null) return;
    // Per-call callback: skipped if the page is gone by then.
    upload.mutate(chosen.file, {
      onSuccess: () => {
        focusAfter.current = 'input';
        setChosen(null);
        setAnnouncement(UPLOADED_MESSAGE);
      },
    });
  };

  const dropChosen = () => {
    if (upload.isPending) return;
    if (upload.isError) upload.reset();
    focusAfter.current = 'input';
    setChosen(null);
  };

  const cancelRemove = () => {
    if (remove.isPending) return;
    focusAfter.current = 'remove';
    setConfirming(false);
  };

  const error = tooBig ? TOO_BIG_MESSAGE : uploadErrorMessage(upload.error);
  const removeError =
    remove.error === null || isNotFound(remove.error)
      ? null
      : anyErrorMessage(remove.error);

  return (
    <fieldset className={styles.fieldset}>
      <legend className={styles.label}>Ảnh</legend>
      {place.photo_url !== null ? (
        <img
          src={place.photo_url}
          alt={`Ảnh của ${place.name}`}
          className={styles.photo}
        />
      ) : (
        <p className={styles.note}>{NO_PHOTO_MESSAGE}</p>
      )}
      <p className={styles.hint}>{LOCATION_REMINDER}</p>
      <div className={styles.field}>
        <label htmlFor={inputId} className={styles.label}>
          Chọn ảnh
        </label>
        <input
          ref={inputRef}
          id={inputId}
          type="file"
          accept={ACCEPT}
          aria-disabled={busy}
          aria-invalid={error !== null}
          aria-describedby={error !== null ? errorId : undefined}
          onChange={choose}
        />
        <p className={styles.hint}>{FORMAT_HINT}</p>
        {error !== null && (
          // An alert: a pick or an upload can fail long after the click.
          <p id={errorId} role="alert" className={styles.error}>
            {error}
          </p>
        )}
      </div>
      {chosen !== null && (
        <div className={styles.rowItem}>
          <img src={chosen.url} alt="Ảnh mới chọn" className={styles.photo} />
          {place.photo_url !== null && (
            <p className={styles.hint}>{REPLACE_NOTE}</p>
          )}
          <div className={styles.row}>
            <Button aria-disabled={busy} onClick={save}>
              Lưu ảnh
            </Button>
            <Button
              variant="secondary"
              aria-disabled={upload.isPending}
              onClick={dropChosen}
            >
              Thôi
            </Button>
          </div>
        </div>
      )}
      {place.photo_url !== null &&
        (confirming ? (
          <div
            role="alertdialog"
            aria-labelledby={questionId}
            className={styles.confirm}
            onKeyDown={(event) => {
              if (event.key !== 'Escape') return;
              event.preventDefault();
              cancelRemove();
            }}
          >
            <p id={questionId}>{REMOVE_QUESTION}</p>
            <FormMessage message={removeError} />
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
                  onClick={cancelRemove}
                >
                  Thôi
                </Button>
              </span>
            </div>
          </div>
        ) : (
          <span ref={removeArea} className={styles.rowItem}>
            <Button
              variant="secondary"
              aria-disabled={busy}
              onClick={() => {
                if (busy) return;
                if (remove.isError) remove.reset();
                setConfirming(true);
              }}
            >
              Xóa ảnh
            </Button>
          </span>
        ))}
      <p role="status" className={styles.hint}>
        {upload.isPending ? UPLOADING_MESSAGE : announcement}
      </p>
    </fieldset>
  );
}
