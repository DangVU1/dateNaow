import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState, type FormEvent } from 'react';
import { Link, useLocation, useNavigate } from 'react-router';
import { isNotFound } from '../../shared/api/errors';
import type { InviteDto, LinkedCoupleDto } from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { TextField } from '../../shared/ui/TextField';
import { anyErrorMessage } from '../auth/messages';
import { DATE_PLAN_DETAILS_KEY } from '../date-plans/api';
import {
  coupleQueryKey,
  createInvite,
  getCouple,
  redeemInvite,
  refreshAfterLinkChange,
  setPartnerNickname,
  storeCouple,
  unlink,
  updateAnniversary,
} from './api';
import {
  anniversaryErrorMessage,
  cleanNickname,
  COPIED_MESSAGE,
  COPY_FAILED_MESSAGE,
  INVALID_DATE_MESSAGE,
  inviteExpiryText,
  isAlreadyLinked,
  isNicknameTooLong,
  linkedSinceText,
  linkErrorMessage,
  NICKNAME_MAX_CHARS,
  NICKNAME_TOO_LONG_MESSAGE,
  nicknameErrorMessage,
  redeemErrorText,
  vnTodayIso,
} from './messages';
import styles from './CouplePage.module.css';

/** Router state asking `/couple` to focus its heading (after `/link`). */
export interface CouplePageState {
  focusHeading?: boolean;
}

export function CouplePage() {
  const query = useQuery({ queryKey: coupleQueryKey, queryFn: getCouple });
  const heading = useRef<HTMLHeadingElement>(null);
  const location = useLocation();
  const navigate = useNavigate();
  const focusHeadingOnOpen =
    (location.state as CouplePageState | null)?.focusHeading === true;
  // Linking or unlinking removes the control that had focus; the heading
  // takes it so it never falls back to the page body.
  const focusHeading = () => {
    heading.current?.focus();
  };

  useEffect(() => {
    if (!focusHeadingOnOpen) return;
    heading.current?.focus();
    // Asked once: Back or reload must not move focus again.
    void navigate(
      {
        pathname: location.pathname,
        search: location.search,
        hash: location.hash,
      },
      { replace: true, state: null },
    );
  }, [
    focusHeadingOnOpen,
    navigate,
    location.pathname,
    location.search,
    location.hash,
  ]);

  return (
    <section className={styles.page}>
      <h1 ref={heading} tabIndex={-1} className={styles.title}>
        Người ấy
      </h1>
      {query.isPending ? (
        <LoadingStatus />
      ) : query.isError ? (
        <FormMessage message={anyErrorMessage(query.error)} />
      ) : query.data.status === 'linked' ? (
        <LinkedView couple={query.data} onUnlinked={focusHeading} />
      ) : (
        <SingleView invite={query.data.invite} onLinked={focusHeading} />
      )}
      <p>
        <Link to="/" className={styles.link}>
          Về trang chủ
        </Link>
      </p>
    </section>
  );
}

function SingleView({
  invite,
  onLinked,
}: {
  invite: InviteDto | null;
  onLinked: () => void;
}) {
  const queryClient = useQueryClient();
  const create = useMutation({
    mutationFn: () => createInvite(),
    onSuccess: async (created) => {
      await storeCouple(queryClient, { status: 'single', invite: created });
    },
    onError: (err) => {
      // Linked from another device or by the partner: show the couple.
      if (isAlreadyLinked(err)) {
        void queryClient.invalidateQueries({ queryKey: coupleQueryKey });
      }
    },
  });

  return (
    <>
      <div className={styles.card}>
        <h2 className={styles.heading}>Mã mời của bạn</h2>
        {/* Keyed by code so "Đã sao chép." does not carry over to a new code. */}
        {invite !== null && <InviteDetails key={invite.code} invite={invite} />}
        <Button
          variant={invite === null ? 'primary' : 'secondary'}
          // `aria-disabled`, not `disabled`: a disabled button drops focus.
          aria-disabled={create.isPending}
          onClick={() => {
            if (!create.isPending) create.mutate();
          }}
        >
          Tạo mã mời
        </Button>
        <FormMessage
          message={
            create.error === null ? null : linkErrorMessage(create.error)
          }
        />
      </div>
      <RedeemForm onLinked={onLinked} />
    </>
  );
}

function InviteDetails({ invite }: { invite: InviteDto }) {
  const [copyStatus, setCopyStatus] = useState<string | null>(null);

  const copy = async () => {
    // Cleared first so a second copy is announced again.
    setCopyStatus(null);
    try {
      await navigator.clipboard.writeText(invite.link);
      setCopyStatus(COPIED_MESSAGE);
    } catch {
      setCopyStatus(COPY_FAILED_MESSAGE);
    }
  };

  return (
    <div className={styles.invite}>
      <p className={styles.code}>{invite.code}</p>
      <p className={styles.inviteLink}>{invite.link}</p>
      <p className={styles.note}>{inviteExpiryText(invite.expires_at)}</p>
      <Button
        onClick={() => {
          void copy();
        }}
      >
        Sao chép link
      </Button>
      <p role="status" className={styles.note}>
        {copyStatus}
      </p>
    </div>
  );
}

function RedeemForm({ onLinked }: { onLinked: () => void }) {
  const queryClient = useQueryClient();
  const [code, setCode] = useState('');
  const redeem = useMutation({
    mutationFn: (code: string) => redeemInvite(code),
    onSuccess: async (linked) => {
      await storeCouple(queryClient, linked);
      refreshAfterLinkChange(queryClient);
      onLinked();
    },
    onError: (err) => {
      if (isAlreadyLinked(err)) {
        void queryClient.invalidateQueries({ queryKey: coupleQueryKey });
      }
    },
  });
  const errors =
    redeem.error === null
      ? { field: null, form: null }
      : redeemErrorText(redeem.error);

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (redeem.isPending || code.trim() === '') return;
    redeem.mutate(code);
  };

  return (
    <form className={styles.card} onSubmit={submit} noValidate>
      <h2 className={styles.heading}>Đã có mã của người ấy?</h2>
      <TextField
        label="Nhập mã của người ấy"
        placeholder="MEO-XXXXXX"
        autoComplete="off"
        autoCapitalize="characters"
        spellCheck={false}
        readOnly={redeem.isPending}
        value={code}
        onChange={(event) => {
          if (redeem.isPending) return;
          setCode(event.target.value);
          // Only a settled error: `reset()` while pending would detach the
          // running request and let a second one through.
          if (redeem.isError) redeem.reset();
        }}
        error={errors.field ?? undefined}
      />
      <FormMessage message={errors.form} />
      <Button
        type="submit"
        aria-disabled={redeem.isPending || code.trim() === ''}
      >
        Liên kết
      </Button>
    </form>
  );
}

function LinkedView({
  couple,
  onUnlinked,
}: {
  couple: LinkedCoupleDto;
  onUnlinked: () => void;
}) {
  return (
    <>
      <div className={styles.card}>
        <p className={styles.partner}>
          Bạn đang liên kết với {couple.partner_email}
        </p>
        <p className={styles.note}>{linkedSinceText(couple.linked_at)}</p>
      </div>
      <NicknameForm saved={couple.partner_nickname} />
      <AnniversaryForm saved={couple.anniversary_on} />
      <UnlinkSection
        partnerEmail={couple.partner_email}
        onUnlinked={onUnlinked}
      />
    </>
  );
}

function AnniversaryForm({ saved }: { saved: string | null }) {
  const queryClient = useQueryClient();
  const [value, setValue] = useState(saved ?? '');
  const [shownSaved, setShownSaved] = useState(saved);
  const [localError, setLocalError] = useState<string | null>(null);
  // When the saved date changes (saved here, or by the partner and fetched
  // again), the input follows it.
  if (saved !== shownSaved) {
    setShownSaved(saved);
    setValue(saved ?? '');
  }
  const save = useMutation({
    mutationFn: (date: string | null) => updateAnniversary(date),
    onSuccess: async (linked) => {
      await storeCouple(queryClient, linked);
    },
  });
  const today = vnTodayIso();
  const error =
    localError ??
    (save.error === null ? null : anniversaryErrorMessage(save.error));

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (save.isPending || value === '') return;
    // `YYYY-MM-DD` strings compare in date order. The browser does not stop a
    // typed date after `max`, and the server checks again (P24).
    if (value > today) {
      if (save.isError) save.reset();
      setLocalError(INVALID_DATE_MESSAGE);
      return;
    }
    setLocalError(null);
    save.mutate(value);
  };

  return (
    <form className={styles.card} onSubmit={submit} noValidate>
      <TextField
        label="Ngày bắt đầu yêu nhau"
        type="date"
        min="1950-01-01"
        max={today}
        readOnly={save.isPending}
        value={value}
        onChange={(event) => {
          if (save.isPending) return;
          setValue(event.target.value);
          setLocalError(null);
          if (save.isError) save.reset();
        }}
        error={error ?? undefined}
      />
      <div className={styles.row}>
        {/* `aria-disabled`, not `disabled`: a disabled button drops focus. */}
        <Button type="submit" aria-disabled={save.isPending || value === ''}>
          Lưu
        </Button>
        <Button
          variant="secondary"
          aria-disabled={save.isPending || saved === null}
          onClick={() => {
            if (save.isPending || saved === null) return;
            setLocalError(null);
            save.mutate(null);
          }}
        >
          Xóa ngày
        </Button>
      </div>
    </form>
  );
}

const NICKNAME_LABEL = 'Bạn gọi người ấy là gì? (chỉ mình bạn thấy)';
const NICKNAME_SAVED_MESSAGE = 'Đã lưu.';

/**
 * The user's own private name for the partner (DECISIONS #34): shown on
 * their together plans instead of "Người ấy", never to the partner.
 */
function NicknameForm({ saved }: { saved: string | null }) {
  const queryClient = useQueryClient();
  const [value, setValue] = useState(saved ?? '');
  const [shownSaved, setShownSaved] = useState(saved);
  const [localError, setLocalError] = useState<string | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  // Bumped on every error (client or server), so even the same message
  // twice in a row moves focus back to the box.
  const [failures, setFailures] = useState(0);
  const formRef = useRef<HTMLFormElement>(null);
  // When the saved nickname changes (saved here, or fetched again), the
  // input follows it.
  if (saved !== shownSaved) {
    setShownSaved(saved);
    setValue(saved ?? '');
  }
  const save = useMutation({
    mutationFn: (nickname: string | null) => setPartnerNickname(nickname),
    onSuccess: async (linked) => {
      await storeCouple(queryClient, linked);
      // Together plans show it on their chat bar (`partner_label`).
      void queryClient.invalidateQueries({ queryKey: DATE_PLAN_DETAILS_KEY });
    },
    onError: (err) => {
      setFailures((n) => n + 1);
      // No couple any more (unlinked meanwhile): show what is true now.
      if (isNotFound(err)) {
        void queryClient.invalidateQueries({ queryKey: coupleQueryKey });
      }
    },
  });
  const pending = save.isPending;
  const nickname = cleanNickname(value);
  const unchanged = nickname === saved;
  const error =
    localError ??
    (save.error === null ? null : nicknameErrorMessage(save.error));

  useEffect(() => {
    if (failures > 0) focusInput();
  }, [failures]);

  function focusInput() {
    formRef.current?.querySelector('input')?.focus();
  }

  const send = (next: string | null, afterSave?: () => void) => {
    setStatus(null);
    if (save.isError) save.reset();
    save.mutate(next, {
      onSuccess: () => {
        setStatus(NICKNAME_SAVED_MESSAGE);
        afterSave?.();
      },
    });
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (pending || unchanged) return;
    // `maxLength` stops typing past the limit, not a pasted value.
    if (nickname !== null && isNicknameTooLong(nickname)) {
      if (save.isError) save.reset();
      setLocalError(NICKNAME_TOO_LONG_MESSAGE);
      setFailures((n) => n + 1);
      return;
    }
    setLocalError(null);
    // A blank box clears the nickname, like "Xóa".
    send(nickname);
  };

  return (
    <form ref={formRef} className={styles.card} onSubmit={submit} noValidate>
      <TextField
        label={NICKNAME_LABEL}
        autoComplete="off"
        maxLength={NICKNAME_MAX_CHARS}
        readOnly={pending}
        value={value}
        onChange={(event) => {
          if (pending) return;
          setValue(event.target.value);
          setLocalError(null);
          setStatus(null);
          if (save.isError) save.reset();
        }}
        error={error ?? undefined}
      />
      <div className={styles.row}>
        {/* `aria-disabled`, not `disabled`: a disabled button drops focus.
            Named apart from the anniversary's "Lưu" on the same page. */}
        <Button
          type="submit"
          aria-label="Lưu biệt danh"
          aria-disabled={pending || unchanged}
        >
          Lưu
        </Button>
        {saved !== null && (
          <Button
            variant="secondary"
            aria-label="Xóa biệt danh"
            aria-disabled={pending}
            onClick={() => {
              if (pending) return;
              setLocalError(null);
              // The button is gone once cleared: focus goes to the box.
              send(null, focusInput);
            }}
          >
            Xóa
          </Button>
        )}
      </div>
      <p role="status" className={styles.note}>
        {status}
      </p>
    </form>
  );
}

function UnlinkSection({
  partnerEmail,
  onUnlinked,
}: {
  partnerEmail: string;
  onUnlinked: () => void;
}) {
  const queryClient = useQueryClient();
  const [confirming, setConfirming] = useState(false);
  const questionId = useId();
  const triggerArea = useRef<HTMLDivElement>(null);
  const cancelArea = useRef<HTMLDivElement>(null);
  const returnFocus = useRef(false);
  const remove = useMutation({
    mutationFn: () => unlink(),
    onSuccess: async () => {
      // Single at once, so the dialog is gone even if the refetch is slow.
      await storeCouple(queryClient, { status: 'single', invite: null });
      refreshAfterLinkChange(queryClient);
      onUnlinked();
    },
  });

  // Opening focuses the safe choice; "Thôi" gives focus back to the trigger.
  useEffect(() => {
    if (confirming) {
      cancelArea.current?.querySelector<HTMLButtonElement>('button')?.focus();
    } else if (returnFocus.current) {
      returnFocus.current = false;
      triggerArea.current?.querySelector<HTMLButtonElement>('button')?.focus();
    }
  }, [confirming]);

  if (!confirming) {
    return (
      <div ref={triggerArea} className={styles.card}>
        <Button
          variant="secondary"
          onClick={() => {
            if (remove.isError) remove.reset();
            setConfirming(true);
          }}
        >
          Hủy liên kết
        </Button>
      </div>
    );
  }

  return (
    <div
      role="alertdialog"
      aria-labelledby={questionId}
      aria-describedby={questionId}
      className={`${styles.card} ${styles.confirm}`}
    >
      <p id={questionId}>
        Hủy liên kết với {partnerEmail}? Muốn liên kết lại, hai bạn phải dùng mã
        mới.
      </p>
      <FormMessage
        message={remove.error === null ? null : anyErrorMessage(remove.error)}
      />
      <div className={styles.row}>
        <Button
          aria-disabled={remove.isPending}
          onClick={() => {
            if (!remove.isPending) remove.mutate();
          }}
        >
          Hủy liên kết
        </Button>
        <div ref={cancelArea} className={styles.rowItem}>
          <Button
            variant="secondary"
            aria-disabled={remove.isPending}
            onClick={() => {
              if (remove.isPending) return;
              returnFocus.current = true;
              setConfirming(false);
            }}
          >
            Thôi
          </Button>
        </div>
      </div>
    </div>
  );
}
