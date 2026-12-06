import { useQuery } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { Link, useParams } from 'react-router';
import { isNotFound } from '../../shared/api/errors';
import type { DatePlanDto } from '../../shared/api/types';
import { FormMessage } from '../../shared/ui/FormMessage';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { retryUnlessClientError } from '../admin/retry';
import { datePlanQueryKey, getDatePlan } from './api';
import { PlanStatusLine } from './ChatBar';
import { planTitle } from './format';
import { datePlanErrorMessage } from './messages';
import { closedText } from './planStatus';
import { TogetherPlan } from './TogetherPlan';
import styles from './DatePlan.module.css';

/** Same text for a plan that does not exist and one the user may not see. */
const NOT_FOUND_MESSAGE = 'Không tìm thấy buổi hẹn này.';

/** `setTimeout` takes at most 2^31 - 1 ms (about 24.8 days). */
const MAX_TIMEOUT_MS = 2_147_483_647;

/**
 * Renders again once `startsAt` has passed, so an open page turns read-only
 * at the start time even if nothing else changes (a reload of the same
 * plan would not re-render it). Plans further away than `setTimeout` can
 * wait are left alone: the page will have been reloaded long before.
 */
function useRenderAtStart(startsAt: string | undefined): void {
  const [, setTick] = useState(0);
  useEffect(() => {
    if (startsAt === undefined) return;
    const start = new Date(startsAt).getTime();
    let timer: ReturnType<typeof setTimeout> | undefined;
    const wait = () => {
      const delay = start - Date.now();
      if (!(delay >= 0 && delay < MAX_TIMEOUT_MS)) return;
      timer = setTimeout(() => {
        // A timer may fire a little early (or the clock moved): check
        // again and wait for the rest.
        if (Date.now() <= start) wait();
        else setTick((tick) => tick + 1);
      }, delay + 1);
    };
    wait();
    return () => {
      clearTimeout(timer);
    };
  }, [startsAt]);
}

/** `/date-plans/:id`. */
export function DatePlanPage() {
  const { id = '' } = useParams();
  const query = useQuery({
    queryKey: datePlanQueryKey(id),
    queryFn: () => getDatePlan(id),
    // A 404 (no such plan, or one this user may not see) is final.
    retry: retryUnlessClientError,
  });
  useRenderAtStart(query.data?.starts_at);

  let content;
  const heading = <h1 className={styles.title}>Buổi hẹn</h1>;
  // A 404 wins over a plan still cached: the user may no longer see it.
  // A malformed id answers 404 as well (the server reads it as no plan),
  // so every id that cannot be shown gets this same text.
  if (isNotFound(query.error)) {
    content = (
      <>
        {heading}
        <p className={styles.muted}>{NOT_FOUND_MESSAGE}</p>
      </>
    );
  } else if (query.data === undefined) {
    content = (
      <>
        {heading}
        {query.error === null ? (
          <LoadingStatus />
        ) : (
          <FormMessage message={datePlanErrorMessage(query.error)} />
        )}
      </>
    );
  } else {
    content = <PlanView plan={query.data} />;
  }

  return (
    <section className={styles.page}>
      {content}
      <p>
        <Link to="/date-plans" className={styles.link}>
          Về danh sách buổi hẹn
        </Link>
      </p>
    </section>
  );
}

function PlanView({ plan }: { plan: DatePlanDto }) {
  const closed = closedText(plan);
  if (plan.mode === 'together') {
    return <TogetherPlan plan={plan} closed={closed} />;
  }
  // Task 17 replaces this with `SurprisePlan` (suggestions, "Chốt chỗ này",
  // the partner's area). Until then: the title only, no actions.
  return (
    <>
      <h1 className={styles.barTitle}>
        {`Buổi hẹn bất ngờ 🤫 · ${planTitle(plan.starts_at)}`}
      </h1>
      <PlanStatusLine text={closed} />
    </>
  );
}
