import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState, type FormEvent } from 'react';
import type {
  ChatItemDto,
  ConfirmPlaceInput,
  DatePlanDto,
} from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { SelectField } from '../admin/KeywordForm';
import { retryUnlessClientError } from '../admin/retry';
import { CatHost, type CatHandle } from '../cat/CatHost';
import { PlaceChooser, type PlaceTab } from './AddPlaceSheet';
import {
  areasQueryOptions,
  confirmSurprisePlace,
  DATE_PLAN_LISTS_KEY,
  suggestionsQueryKey,
  suggestionsQueryOptions,
  updateDatePlan,
} from './api';
import { PlanControls } from './ChatBar';
import { planDateTime, planTitle } from './format';
import { LocationPrompt } from './LocationPrompt';
import {
  datePlanErrorMessage,
  datePlanFieldErrors,
  isLocationRequired,
} from './messages';
import { PlaceCard } from './PlaceCard';
import { reloadPlanAfterConflict, storePlan } from './planCache';
import styles from './DatePlan.module.css';

const PRIVATE_LINE =
  'Chỉ mình bạn thấy buổi hẹn này. Muốn báo trước thì bạn tự nhắn người ấy nhé.';
/** Only the creator sees a surprise plan: nobody else to warn (P31). */
const CANCEL_QUESTION = 'Hủy buổi hẹn này?';
const CONFIRM = 'Chốt chỗ này';
const CHANGE = 'Đổi chỗ';
const CHOOSER_TITLE = 'Chọn chỗ';
const AREA_LABEL = 'Người ấy ở khu nào?';
const SAVE_AREA = 'Lưu khu của người ấy';
const NO_LOCATION = 'Cho mèo biết bạn đang ở đâu trước nhé.';
const SAVED = 'Đã lưu.';
const SUGGEST_GIFT = 'Gợi ý quà';

/** The plan's chosen place line, if it can be shown as a card. */
function chosenItem(plan: DatePlanDto): ChatItemDto | undefined {
  if (plan.confirmed_item_id === null) return undefined;
  const item = plan.items.find((line) => line.id === plan.confirmed_item_id);
  if (item === undefined || (item.place === null && item.custom === null)) {
    return undefined;
  }
  return item;
}

/**
 * A surprise plan (P31, P36), seen by its creator only: the title and the
 * creator's controls (time, outing budget, gift budget, cancel), the chosen
 * place, and while the plan is open a chooser to pick one: the partner's
 * area, the creator's own location, then the suggestions, a search or a
 * place typed in, each with "Chốt chỗ này". No chat and no WebSocket: only
 * this user can change the plan. `closed` says why the plan is read-only,
 * or is `null` while it is open.
 */
export function SurprisePlan({
  plan,
  closed,
}: {
  plan: DatePlanDto;
  closed: string | null;
}) {
  const queryClient = useQueryClient();
  const readOnly = closed !== null;
  // "Đổi chỗ" pressed: the chooser shows although a place is chosen.
  const [changing, setChanging] = useState(false);
  // Read by screen readers once a place is chosen ("Đã chốt …").
  const [announced, setAnnounced] = useState<string | null>(null);
  const chooserId = useId();
  const changeArea = useRef<HTMLDivElement>(null);
  // Set when a place was just chosen: the chooser that had focus is gone,
  // so focus moves to "Đổi chỗ".
  const focusChange = useRef(false);
  const catRef = useRef<CatHandle>(null);

  const chosen = chosenItem(plan);
  const chooserOpen = !readOnly && (chosen === undefined || changing);

  useEffect(() => {
    if (!focusChange.current) return;
    const button = changeArea.current?.querySelector('button');
    if (button === null || button === undefined) return;
    focusChange.current = false;
    button.focus();
  });

  const confirm = useMutation({
    mutationFn: (input: ConfirmPlaceInput) =>
      confirmSurprisePlace(plan.id, input),
    onSuccess: async (updated) => {
      await storePlan(queryClient, plan.id, () => updated);
      // The list shows the chosen place's name.
      void queryClient.invalidateQueries({ queryKey: DATE_PLAN_LISTS_KEY });
    },
    onError: (err) => {
      reloadPlanAfterConflict(queryClient, plan.id, err);
    },
  });

  const choose = (input: ConfirmPlaceInput) => {
    if (confirm.isPending) return;
    if (confirm.isError) confirm.reset();
    setAnnounced(null);
    confirm.mutate(input, {
      onSuccess: (updated) => {
        const item = chosenItem(updated);
        const name = item?.place?.name ?? item?.custom?.name;
        setChanging(false);
        focusChange.current = true;
        setAnnounced(name === undefined ? null : `Đã chốt ${name}`);
      },
    });
  };

  return (
    <>
      <header className={styles.chatBar}>
        <h1 className={styles.barTitle}>
          {`Buổi hẹn bất ngờ 🤫 · ${planTitle(plan.starts_at)}`}
        </h1>
        <p className={styles.muted}>{planDateTime(plan.starts_at)}</p>
        <p>{PRIVATE_LINE}</p>
        <PlanControls
          plan={plan}
          closed={closed}
          cancelQuestion={CANCEL_QUESTION}
        />
      </header>
      {!readOnly && (
        <div className={styles.giftAsk}>
          <Button
            variant="secondary"
            className={styles.smallButton}
            onClick={() => {
              catRef.current?.ask();
            }}
          >
            {SUGGEST_GIFT}
          </Button>
        </div>
      )}
      {chosen !== undefined && (
        <PlaceCard
          place={chosen.place}
          custom={chosen.custom}
          confirmed
          action={
            readOnly ? undefined : (
              <div ref={changeArea} className={styles.rowItem}>
                <Button
                  variant="secondary"
                  aria-expanded={changing}
                  aria-controls={chooserId}
                  aria-disabled={confirm.isPending}
                  onClick={() => {
                    // A choice is on its way: the chooser shows it.
                    if (confirm.isPending) return;
                    // An old failed choice is not shown on reopening.
                    if (confirm.isError) confirm.reset();
                    setChanging((open) => !open);
                  }}
                >
                  {CHANGE}
                </Button>
              </div>
            )
          }
        />
      )}
      <p role="status" className={styles.srOnly}>
        {announced}
      </p>
      {chooserOpen && (
        <SurpriseChooser
          id={chooserId}
          plan={plan}
          choosing={confirm.isPending}
          error={confirm.error}
          onChoose={choose}
          onEdit={() => {
            if (confirm.isError) confirm.reset();
          }}
        />
      )}
      <CatHost context="date_plan" plan={plan} ref={catRef} />
    </>
  );
}

/**
 * Everything that decides the place: the partner's area, the user's own
 * location and the three ways to choose (`PlaceChooser`).
 */
function SurpriseChooser({
  id,
  plan,
  choosing,
  error,
  onChoose,
  onEdit,
}: {
  id: string;
  plan: DatePlanDto;
  choosing: boolean;
  error: Error | null;
  onChoose: (input: ConfirmPlaceInput) => void;
  /** Clears a settled error of the last choice. */
  onEdit: () => void;
}) {
  const [tab, setTab] = useState<PlaceTab>('suggest');
  const titleId = useId();
  // Reads the suggestions' state without asking for them (each call counts
  // against a limit, P44): `PlaceChooser` asks while "Gợi ý" is shown. A
  // 409 `location_required` means the server has no location of mine,
  // whatever the cached plan says, so the prompt offers its buttons again.
  const suggestions = useQuery({
    ...suggestionsQueryOptions(plan.id),
    enabled: false,
  });
  const locationRequired =
    isLocationRequired(suggestions.error) &&
    suggestions.fetchStatus !== 'fetching';

  return (
    <section id={id} aria-labelledby={titleId} className={styles.chooser}>
      <h2 id={titleId} className={styles.sectionTitle}>
        {CHOOSER_TITLE}
      </h2>
      <PartnerArea plan={plan} />
      <LocationPrompt
        planId={plan.id}
        myLocationSet={plan.my_location_set && !locationRequired}
        partnerLocationSet={null}
      />
      <PlaceChooser
        plan={plan}
        labelledBy={titleId}
        tab={tab}
        onTabChange={(next) => {
          setTab(next);
          onEdit();
        }}
        actionLabel={CONFIRM}
        choosing={choosing}
        error={error}
        noLocation={<p className={styles.hint}>{NO_LOCATION}</p>}
        onChoose={onChoose}
        onEdit={onEdit}
      />
    </section>
  );
}

/**
 * "Người ấy ở khu nào?": the creator picks the partner's area instead of
 * asking them (P33); suggestions are centred between it and the creator's
 * own location. "Chưa chọn" clears it.
 */
function PartnerArea({ plan }: { plan: DatePlanDto }) {
  const queryClient = useQueryClient();
  const saved = plan.partner_area ?? '';
  const [value, setValue] = useState(saved);
  const [shownSaved, setShownSaved] = useState(saved);
  const [status, setStatus] = useState<string | null>(null);
  // Bumped on every failure, so focus goes back to the select.
  const [failures, setFailures] = useState(0);
  const formRef = useRef<HTMLFormElement>(null);
  // When the saved area changes (saved here, or a reload), the select
  // follows it.
  if (saved !== shownSaved) {
    setShownSaved(saved);
    setValue(saved);
  }
  const areas = useQuery({
    ...areasQueryOptions,
    retry: retryUnlessClientError,
  });

  const save = useMutation({
    mutationFn: (area: string | null) =>
      updateDatePlan(plan.id, { partner_area: area }),
    onSuccess: async (updated) => {
      await storePlan(queryClient, plan.id, () => updated);
      // The suggestions depend on the partner's area (#46).
      void queryClient.invalidateQueries({
        queryKey: suggestionsQueryKey(plan.id),
      });
    },
    onError: (err) => {
      setFailures((n) => n + 1);
      reloadPlanAfterConflict(queryClient, plan.id, err);
    },
  });
  const pending = save.isPending;
  const unchanged = value === saved;
  const fieldError = datePlanFieldErrors(save.error).partner_area;
  const message =
    save.error !== null && fieldError === undefined
      ? datePlanErrorMessage(save.error)
      : null;

  useEffect(() => {
    if (failures > 0) {
      formRef.current
        ?.querySelector<HTMLElement>('[aria-invalid="true"]')
        ?.focus();
    }
  }, [failures]);

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (pending || unchanged) return;
    setStatus(null);
    if (save.isError) save.reset();
    save.mutate(value === '' ? null : value, {
      onSuccess: () => {
        setStatus(SAVED);
      },
    });
  };

  return (
    <form
      ref={formRef}
      className={styles.location}
      onSubmit={submit}
      noValidate
    >
      {areas.data === undefined ? (
        areas.error === null ? (
          <LoadingStatus />
        ) : (
          <p role="alert" className={styles.error}>
            {datePlanErrorMessage(areas.error)}
          </p>
        )
      ) : (
        <>
          <SelectField
            label={AREA_LABEL}
            value={value}
            error={fieldError}
            aria-disabled={pending}
            onChange={(next) => {
              if (pending) return;
              setValue(next);
              setStatus(null);
              if (save.isError) save.reset();
            }}
          >
            <option value="">Chưa chọn</option>
            {areas.data.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </SelectField>
          <div className={styles.row}>
            {/* Never `disabled`: focus must stay put while sending. */}
            <Button
              type="submit"
              variant="secondary"
              aria-label={SAVE_AREA}
              aria-disabled={pending || unchanged}
            >
              Lưu
            </Button>
          </div>
        </>
      )}
      <p role="alert" className={styles.error}>
        {message}
      </p>
      <p role="status" className={styles.hint}>
        {status}
      </p>
    </form>
  );
}
