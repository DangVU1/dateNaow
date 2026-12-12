import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef, useState } from 'react';
import { ApiError } from '../../shared/api/errors';
import type { LocationInput } from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { SelectField } from '../admin/KeywordForm';
import { retryUnlessClientError } from '../admin/retry';
import { areasQueryOptions, setMyLocation, suggestionsQueryKey } from './api';
import {
  datePlanErrorMessage,
  datePlanFieldErrors,
  datePlanFieldMessage,
} from './messages';
import { reloadPlanAfterConflict, storePlan } from './planCache';
import { useGeolocation } from './useGeolocation';
import styles from './DatePlan.module.css';

const PROMPT = 'Cho mèo biết bạn đang ở đâu để gợi ý chỗ gần cả hai.';
const USE_HERE = 'Dùng vị trí hiện tại';
const CHOOSE_AREA = 'Chọn quận';
const AREA_LABEL = 'Bạn đang ở quận nào?';
const FAILED = 'Không lấy được vị trí. Bạn chọn quận nhé.';
const LOCATING = 'Đang lấy vị trí…';
const SAVING = 'Đang lưu vị trí…';
const HAS_LOCATION = 'Đã có vị trí của bạn';
const PARTNER_NOT_SHARED =
  'Người ấy chưa chia sẻ vị trí, mèo gợi ý quanh chỗ bạn trước.';

/**
 * `closed`: only the short line (a location is set). `choose`: the two
 * buttons. `area`: the buttons and the area select.
 */
type Mode = 'closed' | 'choose' | 'area';

/**
 * Asks for the user's own location for this plan (P33). The browser's
 * permission prompt appears only after "Dùng vị trí hiện tại" is pressed;
 * coordinates are rounded by `setMyLocation` before they are sent. Neither
 * the coordinates nor the chosen area is ever shown back, and nothing
 * about the partner's location is known but whether they shared one.
 */
export function LocationPrompt({
  planId,
  myLocationSet,
  partnerLocationSet,
}: {
  planId: string;
  myLocationSet: boolean;
  /** `null` on a surprise plan: nothing to say about the partner. */
  partnerLocationSet: boolean | null;
}) {
  const queryClient = useQueryClient();
  const { locating, locate } = useGeolocation();
  const [mode, setMode] = useState<Mode>(myLocationSet ? 'closed' : 'choose');
  const [area, setArea] = useState('');
  const [problem, setProblem] = useState<string | null>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  // Where focus goes after the next render, if anywhere.
  const focusNext = useRef<'area' | 'update' | null>(null);
  // Numbers each "Dùng vị trí hiện tại"; choosing an area or "Thôi" moves
  // it on, so a position that arrives later is ignored. The browser's
  // permission prompt may never be answered: nothing waits for it.
  const locateRequest = useRef(0);
  const areas = useQuery({
    ...areasQueryOptions,
    enabled: mode === 'area',
    retry: retryUnlessClientError,
  });

  const save = useMutation({
    mutationFn: (input: LocationInput) => setMyLocation(planId, input),
    onSuccess: async () => {
      await storePlan(queryClient, planId, (plan) => ({
        ...plan,
        my_location_set: true,
      }));
      // Suggestions are centred on this location (#46).
      void queryClient.invalidateQueries({
        queryKey: suggestionsQueryKey(planId),
      });
    },
    onError: (err) => {
      reloadPlanAfterConflict(queryClient, planId, err);
    },
  });
  const saving = save.isPending;
  // With no location yet the prompt always shows its buttons.
  const shownMode: Mode = !myLocationSet && mode === 'closed' ? 'choose' : mode;

  useEffect(() => {
    const target = focusNext.current;
    if (target === null) return;
    const selector = target === 'area' ? 'select' : 'button';
    // The area select appears once the list has loaded: wait for it.
    const element = rootRef.current?.querySelector<HTMLElement>(selector);
    if (element === null || element === undefined) return;
    focusNext.current = null;
    element.focus();
  });

  /** Forgets a position still being looked up. */
  const abandonLocate = () => {
    locateRequest.current += 1;
  };

  const start = () => {
    setProblem(null);
    if (save.isError) save.reset();
  };

  const send = (input: LocationInput) => {
    save.mutate(input, {
      onSuccess: () => {
        setMode('closed');
        setArea('');
        focusNext.current = 'update';
      },
      onError: (err) => {
        // Outside the city (lat/lng out of range): offer the areas.
        if (err instanceof ApiError && err.status === 422) {
          setMode('area');
          focusNext.current = 'area';
        }
      },
    });
  };

  const locateHere = async () => {
    if (locating || saving) return;
    start();
    locateRequest.current += 1;
    const request = locateRequest.current;
    const position = await locate();
    // The user chose an area (or gave up) meanwhile.
    if (request !== locateRequest.current) return;
    if (!position.ok) {
      setProblem(FAILED);
      setMode('area');
      focusNext.current = 'area';
      return;
    }
    send({ lat: position.lat, lng: position.lng });
  };

  const fieldErrors = datePlanFieldErrors(save.error);
  const serverProblem =
    save.error === null
      ? null
      : (fieldErrors.lat ??
        fieldErrors.lng ??
        fieldErrors.area ??
        datePlanErrorMessage(save.error));
  const message = problem ?? serverProblem;

  let status: string | null = null;
  if (saving) status = SAVING;
  else if (locating && shownMode === 'choose') status = LOCATING;

  return (
    <div ref={rootRef} className={styles.location}>
      {shownMode === 'closed' || myLocationSet ? (
        <p className={styles.locationLine}>
          <span>{`${HAS_LOCATION} · `}</span>
          {shownMode === 'closed' && (
            <button
              type="button"
              className={styles.linkButton}
              onClick={() => {
                start();
                setMode('choose');
              }}
            >
              Cập nhật
            </button>
          )}
        </p>
      ) : (
        <p>{PROMPT}</p>
      )}
      {shownMode !== 'closed' && (
        <div className={styles.row}>
          <Button
            variant="secondary"
            aria-disabled={locating || saving}
            onClick={() => {
              void locateHere();
            }}
          >
            {USE_HERE}
          </Button>
          <Button
            variant="secondary"
            aria-disabled={saving}
            onClick={() => {
              if (saving) return;
              abandonLocate();
              start();
              setMode('area');
              focusNext.current = 'area';
            }}
          >
            {CHOOSE_AREA}
          </Button>
        </div>
      )}
      {shownMode === 'area' && (
        <form
          className={styles.inlineForm}
          noValidate
          onSubmit={(event) => {
            event.preventDefault();
            if (saving) return;
            start();
            if (area === '') {
              setProblem(datePlanFieldMessage('area', 'invalid_choice'));
              focusNext.current = 'area';
              return;
            }
            send({ area });
          }}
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
                value={area}
                aria-disabled={saving}
                onChange={(value) => {
                  if (saving) return;
                  setArea(value);
                  start();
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
                <Button type="submit" aria-disabled={saving}>
                  Lưu
                </Button>
              </div>
            </>
          )}
        </form>
      )}
      {myLocationSet && shownMode !== 'closed' && (
        <div className={styles.row}>
          <Button
            variant="secondary"
            aria-disabled={saving}
            onClick={() => {
              if (saving) return;
              abandonLocate();
              start();
              setMode('closed');
              focusNext.current = 'update';
            }}
          >
            Thôi
          </Button>
        </div>
      )}
      {partnerLocationSet === false && (
        <p className={styles.hint}>{PARTNER_NOT_SHARED}</p>
      )}
      <p role="status" className={styles.hint}>
        {status}
      </p>
      <p role="alert" className={styles.error}>
        {message}
      </p>
    </div>
  );
}
