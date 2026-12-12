import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  useEffect,
  useId,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
  type ReactNode,
} from 'react';
import type {
  AddChatItemInput,
  ConfirmPlaceInput,
  DatePlanDto,
  PlaceCardDto,
} from '../../shared/api/types';
import { Button } from '../../shared/ui/Button';
import { LoadingStatus } from '../../shared/ui/LoadingStatus';
import { TextField } from '../../shared/ui/TextField';
import { retryUnlessClientError } from '../admin/retry';
import {
  addChatItem,
  placesQueryKey,
  searchPlaces,
  suggestionsQueryOptions,
} from './api';
import { LocationPrompt } from './LocationPrompt';
import {
  datePlanErrorMessage,
  datePlanFieldErrors,
  datePlanFieldMessage,
  isLocationRequired,
} from './messages';
import { PlaceCard } from './PlaceCard';
import { reloadPlanAfterConflict, storePlan, withChatItem } from './planCache';
import styles from './AddPlaceSheet.module.css';

const TITLE = 'Thêm chỗ';
const ADD_TO_CHAT = 'Thêm vào chat';
const SEARCH_LABEL = 'Tìm theo tên, địa chỉ hoặc quận';
const NAME_LABEL = 'Tên chỗ';
const ADDRESS_LABEL = 'Địa chỉ';
const NO_SUGGESTIONS =
  'Mèo chưa tìm được chỗ nào hợp. Bạn thử tìm trong kho hoặc tự nhập nhé.';
const NOTHING_FOUND = 'Không tìm thấy chỗ nào.';
const MORE_RESULTS = 'Gõ cụ thể hơn để thấy thêm chỗ.';

/** How long the search box waits after the last key (Task 15). */
const SEARCH_DELAY_MS = 300;
/** The server's limit for `q` (`too_long` past it). */
const MAX_QUERY_LENGTH = 60;
const MAX_NAME_LENGTH = 100;
const MAX_ADDRESS_LENGTH = 200;

/** A tab of `PlaceChooser`. */
export type PlaceTab = 'suggest' | 'search' | 'custom';

/** In display order. */
const TABS: readonly { tab: PlaceTab; label: string }[] = [
  { tab: 'suggest', label: 'Gợi ý' },
  { tab: 'search', label: 'Tìm trong kho' },
  { tab: 'custom', label: 'Tự nhập' },
];

const FOCUSABLE =
  'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])';

/**
 * Bottom sheet to add a place card to the chat: from the suggestions, from
 * a search of the catalogue, or typed in. Closes once a card is added.
 */
export function AddPlaceSheet({
  plan,
  onClose,
}: {
  plan: DatePlanDto;
  /** Closes the sheet; the opener gives focus back to its button. */
  onClose: () => void;
}) {
  const queryClient = useQueryClient();
  const [tab, setTab] = useState<PlaceTab>('suggest');
  const titleId = useId();
  const sheetRef = useRef<HTMLDivElement>(null);

  const add = useMutation({
    mutationFn: (input: AddChatItemInput) => addChatItem(plan.id, input),
    onSuccess: async (item) => {
      await storePlan(queryClient, plan.id, (current) =>
        withChatItem(current, item),
      );
    },
    onError: (err) => {
      reloadPlanAfterConflict(queryClient, plan.id, err);
    },
  });
  const adding = add.isPending;

  // Opening moves focus into the sheet, on the selected tab; so does any
  // render after focus was lost (e.g. the focused location prompt was
  // replaced by the suggestions), since the sheet is modal.
  useEffect(() => {
    const sheet = sheetRef.current;
    if (sheet !== null && !sheet.contains(document.activeElement)) {
      sheet
        .querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')
        ?.focus();
    }
  });

  const addPlace = (input: AddChatItemInput) => {
    if (adding) return;
    if (add.isError) add.reset();
    // Skipped if the sheet was closed meanwhile.
    add.mutate(input, { onSuccess: onClose });
  };

  const resetError = () => {
    if (add.isError) add.reset();
  };

  /** Escape closes; Tab stays inside the sheet (it is modal). */
  const onSheetKey = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      onClose();
      return;
    }
    if (event.key !== 'Tab') return;
    const focusable = Array.from(
      sheetRef.current?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? [],
    );
    const first = focusable.at(0);
    const last = focusable.at(-1);
    if (first === undefined || last === undefined) return;
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  };

  return (
    <div
      className={styles.backdrop}
      onClick={(event) => {
        // A tap on the dimmed area above the sheet closes it.
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        ref={sheetRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        className={styles.sheet}
        onKeyDown={onSheetKey}
      >
        <div className={styles.header}>
          <h2 id={titleId} className={styles.title}>
            {TITLE}
          </h2>
          <Button
            variant="secondary"
            className={styles.close}
            onClick={onClose}
          >
            Đóng
          </Button>
        </div>
        <PlaceChooser
          plan={plan}
          labelledBy={titleId}
          tab={tab}
          onTabChange={(next) => {
            setTab(next);
            resetError();
          }}
          actionLabel={ADD_TO_CHAT}
          choosing={adding}
          error={add.error}
          noLocation={
            <LocationPrompt
              planId={plan.id}
              myLocationSet={false}
              partnerLocationSet={plan.partner_location_set}
            />
          }
          onChoose={addPlace}
          onEdit={resetError}
        />
      </div>
    </div>
  );
}

/**
 * The three ways to choose a place (Task 15, reused by surprise plans in
 * Task 17): "Gợi ý" (the suggestions), "Tìm trong kho" (a search of the
 * catalogue) and "Tự nhập" (a name and an address). Every place gets a
 * button `actionLabel` that calls `onChoose`; the caller sends it and
 * passes its request's state back (`choosing`, `error`). The error shows
 * under the panel, or next to the boxes of "Tự nhập" for their own fields.
 */
export function PlaceChooser({
  plan,
  labelledBy,
  tab,
  onTabChange,
  actionLabel,
  choosing,
  error,
  noLocation,
  onChoose,
  onEdit,
}: {
  plan: DatePlanDto;
  /** The id of the heading that names the tab list. */
  labelledBy: string;
  tab: PlaceTab;
  onTabChange: (tab: PlaceTab) => void;
  /** The text of every choose button ("Thêm vào chat", "Chốt chỗ này"). */
  actionLabel: string;
  /** The chosen place is being sent: the choose buttons wait. */
  choosing: boolean;
  /** The error of the last choice, if any. */
  error: Error | null;
  /**
   * What "Gợi ý" shows without the user's own location (the plan has none,
   * or the server answered `location_required`): suggestions need it.
   */
  noLocation: ReactNode;
  onChoose: (input: ConfirmPlaceInput) => void;
  /** A box of "Tự nhập" changed: an earlier error no longer applies. */
  onEdit: () => void;
}) {
  const tabsId = useId();
  const tabRefs = useRef<Partial<Record<PlaceTab, HTMLButtonElement>>>({});

  /** Left / Right (and Home / End) move between the tabs and select. */
  const onTabKey = (event: KeyboardEvent<HTMLButtonElement>) => {
    const index = TABS.findIndex((entry) => entry.tab === tab);
    let next: number;
    if (event.key === 'ArrowRight') next = (index + 1) % TABS.length;
    else if (event.key === 'ArrowLeft')
      next = (index - 1 + TABS.length) % TABS.length;
    else if (event.key === 'Home') next = 0;
    else if (event.key === 'End') next = TABS.length - 1;
    else return;
    event.preventDefault();
    const target = TABS[next].tab;
    onTabChange(target);
    tabRefs.current[target]?.focus();
  };

  const fieldErrors = datePlanFieldErrors(error);
  const customFieldErrors =
    tab === 'custom' &&
    (fieldErrors.custom_name !== undefined ||
      fieldErrors.custom_address !== undefined);
  const message =
    error === null || customFieldErrors ? null : datePlanErrorMessage(error);

  const tabId = (entry: PlaceTab) => `${tabsId}-${entry}-tab`;
  const panelId = `${tabsId}-panel`;
  const chooseButton = (place: PlaceCardDto) => (
    <Button
      variant="secondary"
      aria-disabled={choosing}
      onClick={() => {
        onChoose({ place_id: place.id });
      }}
    >
      {actionLabel}
    </Button>
  );

  return (
    <>
      <div role="tablist" aria-labelledby={labelledBy} className={styles.tabs}>
        {TABS.map((entry) => {
          const selected = entry.tab === tab;
          return (
            <button
              key={entry.tab}
              ref={(node) => {
                if (node === null) delete tabRefs.current[entry.tab];
                else tabRefs.current[entry.tab] = node;
              }}
              type="button"
              role="tab"
              id={tabId(entry.tab)}
              aria-selected={selected}
              aria-controls={panelId}
              tabIndex={selected ? 0 : -1}
              className={styles.tab}
              onClick={() => {
                if (!selected) onTabChange(entry.tab);
              }}
              onKeyDown={onTabKey}
            >
              {entry.label}
            </button>
          );
        })}
      </div>
      <div
        role="tabpanel"
        id={panelId}
        aria-labelledby={tabId(tab)}
        className={styles.panel}
      >
        {tab === 'suggest' &&
          (plan.my_location_set ? (
            <Suggestions
              plan={plan}
              addButton={chooseButton}
              noLocation={noLocation}
            />
          ) : (
            noLocation
          ))}
        {tab === 'search' && <SearchPanel addButton={chooseButton} />}
        {tab === 'custom' && (
          <CustomPanel
            actionLabel={actionLabel}
            adding={choosing}
            serverErrors={fieldErrors}
            onAdd={onChoose}
            onEdit={onEdit}
          />
        )}
      </div>
      <p role="alert" className={styles.error}>
        {message}
      </p>
    </>
  );
}

function PlaceResults({
  places,
  label,
  addButton,
}: {
  places: PlaceCardDto[];
  label: string;
  addButton: (place: PlaceCardDto) => ReactNode;
}) {
  return (
    <ul aria-label={label} className={styles.results}>
      {places.map((place) => (
        <li key={place.id}>
          <PlaceCard place={place} action={addButton(place)} />
        </li>
      ))}
    </ul>
  );
}

/**
 * "Gợi ý", with the user's own location set. Mounted only while this tab
 * is shown, so the suggestions (each call counts against a limit, P44) are
 * asked for only then. The server's 409 `location_required` shows
 * `noLocation` instead.
 */
function Suggestions({
  plan,
  addButton,
  noLocation,
}: {
  plan: DatePlanDto;
  addButton: (place: PlaceCardDto) => ReactNode;
  noLocation: ReactNode;
}) {
  const query = useQuery(suggestionsQueryOptions(plan.id));
  const error = query.error;
  if (isLocationRequired(error)) return noLocation;
  if (query.data === undefined) {
    return error === null ? (
      <LoadingStatus />
    ) : (
      <p role="alert" className={styles.error}>
        {datePlanErrorMessage(error)}
      </p>
    );
  }
  return (
    <>
      {error !== null && (
        <p role="alert" className={styles.error}>
          {datePlanErrorMessage(error)}
        </p>
      )}
      {query.data.items.length === 0 ? (
        <p className={styles.hint}>{NO_SUGGESTIONS}</p>
      ) : (
        <PlaceResults
          places={query.data.items}
          label="Gợi ý của mèo"
          addButton={addButton}
        />
      )}
    </>
  );
}

/** A search needs a letter or digit; the server rejects punctuation only. */
function isSearchable(q: string): boolean {
  return /[\p{L}\p{N}]/u.test(q);
}

/** "Tìm trong kho": searches 300 ms after the last key. */
function SearchPanel({
  addButton,
}: {
  addButton: (place: PlaceCardDto) => ReactNode;
}) {
  const [text, setText] = useState('');
  const [q, setQ] = useState('');
  useEffect(() => {
    const timer = setTimeout(() => {
      setQ(text.trim());
    }, SEARCH_DELAY_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [text]);
  const searchable = isSearchable(q);
  const query = useQuery({
    queryKey: placesQueryKey(q, 1),
    queryFn: () => searchPlaces(q, 1),
    enabled: searchable,
    retry: retryUnlessClientError,
    // The previous results stay while the next search runs.
    placeholderData: (previous) => previous,
  });

  let results: ReactNode = null;
  if (searchable) {
    if (query.data === undefined) {
      results =
        query.error === null ? (
          <LoadingStatus />
        ) : (
          <p role="alert" className={styles.error}>
            {datePlanErrorMessage(query.error)}
          </p>
        );
    } else if (query.data.items.length === 0) {
      results = <p className={styles.hint}>{NOTHING_FOUND}</p>;
    } else {
      results = (
        <>
          <PlaceResults
            places={query.data.items}
            label="Kết quả tìm"
            addButton={addButton}
          />
          {query.data.total > query.data.items.length && (
            <p className={styles.hint}>{MORE_RESULTS}</p>
          )}
        </>
      );
    }
  }

  return (
    <div className={styles.stack}>
      <TextField
        label={SEARCH_LABEL}
        type="search"
        autoComplete="off"
        enterKeyHint="search"
        maxLength={MAX_QUERY_LENGTH}
        value={text}
        onChange={(event) => {
          setText(event.target.value);
        }}
      />
      {results}
    </div>
  );
}

type CustomErrors = Partial<Record<'custom_name' | 'custom_address', string>>;

/** "Tự nhập": a name (1-100) and an address (1-200), P35. */
function CustomPanel({
  actionLabel,
  adding,
  serverErrors,
  onAdd,
  onEdit,
}: {
  actionLabel: string;
  adding: boolean;
  serverErrors: Record<string, string>;
  onAdd: (input: ConfirmPlaceInput) => void;
  /** A box changed: an earlier error no longer applies. */
  onEdit: () => void;
}) {
  const [name, setName] = useState('');
  const [address, setAddress] = useState('');
  const [clientErrors, setClientErrors] = useState<CustomErrors>({});
  // Bumped on every submit stopped by a client error, to move focus.
  const [blockedSubmits, setBlockedSubmits] = useState(0);
  const formRef = useRef<HTMLFormElement>(null);
  const errors: CustomErrors = {
    custom_name: serverErrors.custom_name,
    custom_address: serverErrors.custom_address,
    ...clientErrors,
  };
  const serverNameError = serverErrors.custom_name;
  const serverAddressError = serverErrors.custom_address;

  useEffect(() => {
    if (
      blockedSubmits > 0 ||
      serverNameError !== undefined ||
      serverAddressError !== undefined
    ) {
      formRef.current
        ?.querySelector<HTMLElement>('[aria-invalid="true"]')
        ?.focus();
    }
  }, [blockedSubmits, serverNameError, serverAddressError]);

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (adding) return;
    const found: CustomErrors = {};
    const customName = name.trim();
    const customAddress = address.trim();
    if (customName === '') {
      found.custom_name = datePlanFieldMessage('custom_name', 'required');
    }
    if (customAddress === '') {
      found.custom_address = datePlanFieldMessage('custom_address', 'required');
    }
    if (Object.keys(found).length > 0) {
      setClientErrors(found);
      setBlockedSubmits((n) => n + 1);
      return;
    }
    setClientErrors({});
    onAdd({ custom_name: customName, custom_address: customAddress });
  };

  return (
    <form
      ref={formRef}
      aria-label="Tự nhập chỗ"
      className={styles.stack}
      onSubmit={submit}
      noValidate
    >
      <TextField
        label={NAME_LABEL}
        autoComplete="off"
        maxLength={MAX_NAME_LENGTH}
        readOnly={adding}
        value={name}
        error={errors.custom_name}
        onChange={(event) => {
          if (adding) return;
          setName(event.target.value);
          setClientErrors({});
          onEdit();
        }}
      />
      <TextField
        label={ADDRESS_LABEL}
        autoComplete="off"
        maxLength={MAX_ADDRESS_LENGTH}
        readOnly={adding}
        value={address}
        error={errors.custom_address}
        onChange={(event) => {
          if (adding) return;
          setAddress(event.target.value);
          setClientErrors({});
          onEdit();
        }}
      />
      <Button type="submit" aria-disabled={adding}>
        {actionLabel}
      </Button>
    </form>
  );
}
