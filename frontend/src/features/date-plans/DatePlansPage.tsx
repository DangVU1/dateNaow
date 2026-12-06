import { useQuery } from '@tanstack/react-query';
import { useEffect, useId, useRef, type KeyboardEvent } from 'react';
import { Link, useSearchParams } from 'react-router';
import type {
  DatePlanScope,
  DatePlanSummaryDto,
  Paged,
} from '../../shared/api/types';
import { FormMessage } from '../../shared/ui/FormMessage';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { Pagination } from '../admin/Pagination';
import { datePlansQueryKey, listDatePlans } from './api';
import { formatVnd, planDateTime, planTitle } from './format';
import { datePlanErrorMessage } from './messages';
import styles from './DatePlans.module.css';

const EMPTY_MESSAGE = 'Chưa có buổi hẹn nào. Tạo một buổi nhé!';
const CREATE_LABEL = 'Tạo buổi hẹn';

/** In display order. */
const TABS: readonly { scope: DatePlanScope; label: string }[] = [
  { scope: 'upcoming', label: 'Sắp tới' },
  { scope: 'past', label: 'Đã qua' },
];

/**
 * The tab and page live in the address (`?scope=past&page=2`), so Back from
 * a plan returns to the same tab and page. Anything unknown is the default.
 */
function readListParams(params: URLSearchParams): {
  scope: DatePlanScope;
  page: number;
} {
  const scope: DatePlanScope =
    params.get('scope') === 'past' ? 'past' : 'upcoming';
  const raw = params.get('page') ?? '';
  const page = /^[1-9]\d{0,5}$/.test(raw) ? Number(raw) : 1;
  return { scope, page };
}

function listParams(scope: DatePlanScope, page: number): URLSearchParams {
  const params = new URLSearchParams();
  if (scope !== 'upcoming') params.set('scope', scope);
  if (page > 1) params.set('page', String(page));
  return params;
}

/** `/date-plans`: the signed-in user's plans, upcoming or past. */
export function DatePlansPage() {
  const [searchParams, setSearchParams] = useSearchParams();
  const { scope, page } = readListParams(searchParams);
  const headingId = useId();
  const tabsId = useId();
  const tabRefs = useRef<Partial<Record<DatePlanScope, HTMLButtonElement>>>({});

  const query = useQuery({
    queryKey: datePlansQueryKey(scope, page),
    queryFn: () => listDatePlans(scope, page),
    // Keeps the rows and the page buttons (and their focus) while the next
    // page of the same tab loads; another tab starts empty.
    placeholderData: (previous, previousQuery) =>
      previousQuery?.queryKey[1] === scope ? previous : undefined,
  });

  // A page past the last one (the list shrank, e.g. the only plan of the
  // last page was cancelled, or a typed `?page=99`) moves to the last page.
  const data = query.isPlaceholderData ? undefined : query.data;
  const lastPage =
    data === undefined
      ? null
      : Math.max(1, Math.ceil(data.total / Math.max(1, data.per_page)));
  const pastTheEnd =
    data !== undefined &&
    data.items.length === 0 &&
    lastPage !== null &&
    page > lastPage;
  useEffect(() => {
    if (!pastTheEnd || lastPage === null) return;
    void setSearchParams(listParams(scope, lastPage), { replace: true });
  }, [pastTheEnd, lastPage, scope, setSearchParams]);

  const show = (next: DatePlanScope, nextPage = 1) => {
    void setSearchParams(listParams(next, nextPage), { replace: true });
  };

  /** Left / Right (and Home / End) move between the tabs and select. */
  const onTabKey = (event: KeyboardEvent<HTMLButtonElement>) => {
    const index = TABS.findIndex((tab) => tab.scope === scope);
    let next: number;
    if (event.key === 'ArrowRight') next = (index + 1) % TABS.length;
    else if (event.key === 'ArrowLeft')
      next = (index - 1 + TABS.length) % TABS.length;
    else if (event.key === 'Home') next = 0;
    else if (event.key === 'End') next = TABS.length - 1;
    else return;
    event.preventDefault();
    const target = TABS[next].scope;
    show(target);
    tabRefs.current[target]?.focus();
  };

  const tabId = (tab: DatePlanScope) => `${tabsId}-${tab}-tab`;
  const panelId = `${tabsId}-panel`;

  return (
    <section className={styles.page}>
      <h1 id={headingId} className={styles.title}>
        Buổi hẹn
      </h1>
      <Link to="/date-plans/new" className={styles.createLink}>
        {CREATE_LABEL}
      </Link>
      <div role="tablist" aria-labelledby={headingId} className={styles.tabs}>
        {TABS.map((tab) => {
          const selected = tab.scope === scope;
          return (
            <button
              key={tab.scope}
              ref={(node) => {
                if (node === null) delete tabRefs.current[tab.scope];
                else tabRefs.current[tab.scope] = node;
              }}
              type="button"
              role="tab"
              id={tabId(tab.scope)}
              aria-selected={selected}
              aria-controls={panelId}
              tabIndex={selected ? 0 : -1}
              className={styles.tab}
              onClick={() => {
                if (!selected) show(tab.scope);
              }}
              onKeyDown={onTabKey}
            >
              {tab.label}
            </button>
          );
        })}
      </div>
      <div
        role="tabpanel"
        id={panelId}
        aria-labelledby={tabId(scope)}
        className={styles.panel}
      >
        <PlanList
          data={query.data}
          error={query.error}
          stale={query.isPlaceholderData}
          movingToLastPage={pastTheEnd}
          page={page}
          onPage={(next) => {
            show(scope, next);
          }}
        />
      </div>
      <p>
        <Link to="/" className={styles.link}>
          Về trang chủ
        </Link>
      </p>
    </section>
  );
}

function PlanList({
  data,
  error,
  stale,
  movingToLastPage,
  page,
  onPage,
}: {
  data: Paged<DatePlanSummaryDto> | undefined;
  error: Error | null;
  stale: boolean;
  /** Past the last page: the address is being changed to the last one. */
  movingToLastPage: boolean;
  page: number;
  onPage: (page: number) => void;
}) {
  if (data === undefined || movingToLastPage) {
    return error === null || movingToLastPage ? (
      <LoadingStatus />
    ) : (
      <FormMessage message={datePlanErrorMessage(error)} />
    );
  }
  const paged = data.total > data.per_page || page > 1;
  return (
    <>
      {error !== null && <FormMessage message={datePlanErrorMessage(error)} />}
      {data.items.length === 0 ? (
        // Only when there is really nothing: an empty page of a non-empty
        // list (a race with a cancel) shows just the page buttons.
        data.total === 0 && <p className={styles.note}>{EMPTY_MESSAGE}</p>
      ) : (
        <ul
          aria-label="Danh sách buổi hẹn"
          aria-busy={stale}
          className={styles.list}
        >
          {data.items.map((plan) => (
            <PlanRow key={plan.id} plan={plan} />
          ))}
        </ul>
      )}
      {paged && (
        <Pagination
          page={page}
          total={data.total}
          perPage={data.per_page}
          onPage={onPage}
        />
      )}
    </>
  );
}

function cancelledText(plan: DatePlanSummaryDto): string | null {
  if (plan.status !== 'cancelled') return null;
  return plan.cancel_reason === 'unlinked'
    ? 'Đã hủy vì đã hủy liên kết'
    : 'Đã hủy';
}

function PlanRow({ plan }: { plan: DatePlanSummaryDto }) {
  const cancelled = cancelledText(plan);
  return (
    <li className={styles.item}>
      <Link
        to={`/date-plans/${encodeURIComponent(plan.id)}`}
        className={
          cancelled === null
            ? styles.rowLink
            : `${styles.rowLink} ${styles.cancelledRow}`
        }
      >
        <span className={styles.rowTitle}>{planTitle(plan.starts_at)}</span>
        <span className={styles.meta}>{planDateTime(plan.starts_at)}</span>
        <span className={styles.badges}>
          <span className={styles.badge}>
            {plan.mode === 'surprise' ? 'Bất ngờ 🤫' : 'Cùng chọn'}
          </span>
          {cancelled !== null && (
            <span className={`${styles.badge} ${styles.cancelledBadge}`}>
              {cancelled}
            </span>
          )}
        </span>
        <span className={styles.meta}>
          {`Ngân sách ${formatVnd(plan.outing_budget_vnd)}`}
        </span>
        {plan.confirmed_place_name !== null && (
          <span className={styles.place}>
            {`Đã chốt: ${plan.confirmed_place_name}`}
          </span>
        )}
      </Link>
    </li>
  );
}
