import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link, useNavigate, useSearchParams } from 'react-router';
import { Button } from '../../shared/ui/Button';
import { FormMessage } from '../../shared/ui/FormMessage';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import {
  coupleQueryKey,
  getCouple,
  redeemInvite,
  refreshAfterLinkChange,
  storeCouple,
} from './api';
import type { CouplePageState } from './CouplePage';
import {
  ALREADY_LINKED_MESSAGE,
  isAlreadyLinked,
  linkCodeFromParam,
  MISSING_CODE_MESSAGE,
  redeemErrorText,
} from './messages';
import styles from './CouplePage.module.css';

/**
 * `/link?code=…`, opened from an invite link. It only asks: nothing is sent
 * until the user presses "Liên kết", so a stranger's link cannot pull anyone
 * into a couple (P14).
 */
export function LinkPage() {
  const [searchParams] = useSearchParams();
  const code = linkCodeFromParam(searchParams.get('code'));
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const couple = useQuery({ queryKey: coupleQueryKey, queryFn: getCouple });
  const redeem = useMutation({
    mutationFn: (value: string) => redeemInvite(value),
    onSuccess: async (linked) => {
      await storeCouple(queryClient, linked);
      refreshAfterLinkChange(queryClient);
      // The button that had focus is gone: `/couple` focuses its heading.
      const state: CouplePageState = { focusHeading: true };
      await navigate('/couple', { state });
    },
    onError: (err) => {
      // Reload: the page then shows the "already linked" message.
      if (isAlreadyLinked(err)) {
        void queryClient.invalidateQueries({ queryKey: coupleQueryKey });
      }
    },
  });

  const linked = couple.data?.status === 'linked';
  const errors = redeem.error === null ? null : redeemErrorText(redeem.error);
  const errorText = errors === null ? null : (errors.field ?? errors.form);

  let body;
  if (couple.isPending) {
    body = <LoadingStatus />;
  } else if (linked) {
    body = (
      <div className={styles.card}>
        <p>{ALREADY_LINKED_MESSAGE}</p>
        <Link to="/couple" className={styles.link}>
          Xem trang Người ấy
        </Link>
      </div>
    );
  } else if (code === null) {
    body = (
      <div className={styles.card}>
        <p>{MISSING_CODE_MESSAGE}</p>
        <Link to="/couple" className={styles.link}>
          Xem trang Người ấy
        </Link>
      </div>
    );
  } else {
    // If loading the couple failed, the question is still shown: the server
    // answers `already_linked` when needed.
    body = (
      <div className={styles.card}>
        <p className={styles.partner}>Liên kết với người ấy bằng mã {code}?</p>
        <FormMessage message={errorText} />
        <div className={styles.row}>
          {/* `aria-disabled`, not `disabled`: a disabled button drops
              focus. */}
          <Button
            aria-disabled={redeem.isPending}
            onClick={() => {
              if (!redeem.isPending) redeem.mutate(code);
            }}
          >
            Liên kết
          </Button>
          <Button
            variant="secondary"
            aria-disabled={redeem.isPending}
            onClick={() => {
              if (!redeem.isPending) void navigate('/');
            }}
          >
            Không, quay về
          </Button>
        </div>
      </div>
    );
  }

  return (
    <section className={styles.page}>
      <h1 className={styles.title}>Liên kết với người ấy</h1>
      {body}
    </section>
  );
}
