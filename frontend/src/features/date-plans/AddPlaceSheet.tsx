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
import { ApiError } from '../../shared/api/errors';
import type {
  AddChatItemInput,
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

type Tab = 'suggest' | 'search' | 'custom';

/** In display order. */
const TABS: readonly { tab: Tab; label: string }[] = [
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
  const [tab, setTab] = useState<Tab>('suggest');
  const titleId = useId();
  const tabsId = useId();
  const sheetRef = useRef<HTMLDivElement>(null);
  const tabRefs = useRef<Partial<Record<Tab, HTMLButtonElement>>>({});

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
      tabRefs.current[tab]?.focus();
    }
  });

  const addPlace = (input: AddChatItemInput) => {
    if (adding) return;
    if (add.isError) add.reset();
    // Skipped if the sheet was closed meanwhile.
    add.mutate(input, { onSuccess: onClose });
  };

  const show = (next: Tab) => {
    setTab(next);
    if (add.isError) add.reset();
  };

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
    show(target);
    tabRefs.current[target]?.focus();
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

  const fieldErrors = datePlanFieldErrors(add.error);
  const customFieldErrors =
    tab === 'custom' &&
    (fieldErrors.custom_name !== undefined ||
      fieldErrors.custom_address !== undefined);
  const message =
    add.error === null || customFieldErrors
      ? null
      : datePlanErrorMessage(add.error);

  const tabId = (entry: Tab) => `${tabsId}-${entry}-tab`;
  const panelId = `${tabsId}-panel`;
  const addButton = (place: PlaceCardDto) => (
    <Button
      variant="secondary"
      aria-disabled={adding}
      onClick={() => {
        addPlace({ place_id: place.id });
      }}
    >
      {ADD_TO_CHAT}
    </Button>
  );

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
        <div role="tablist" aria-labelledby={titleId} className={styles.tabs}>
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
                  if (!selected) show(entry.tab);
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
          {tab === 'suggest' && (
            <SuggestionsPanel plan={plan} addButton={addButton} />
          )}
          {tab === 'search' && <SearchPanel addButton={addButton} />}
          {tab === 'custom' && (
            <CustomPanel
              adding={adding}
              serverErrors={fieldErrors}
              onAdd={addPlace}
              onEdit={() => {
                if (add.isError) add.reset();
              }}
            />
          )}
        </div>
        <p role="alert" className={styles.error}>
          {message}
        </p>
      </div>
    </div>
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
 * "Gợi ý". Mounted only while this tab is shown, so the suggestions (each
 * call counts against a limit, P44) are asked for only then. Without a
 * location of the user's own they cannot be computed: the location prompt
 * shows instead, and the server's 409 `location_required` does the same.
 */
function SuggestionsPanel({
  plan,
  addButton,
}: {
  plan: DatePlanDto;
  addButton: (place: PlaceCardDto) => ReactNode;
}) {
  if (!plan.my_location_set) {
    return (
      <LocationPrompt
        planId={plan.id}
        myLocationSet={false}
        partnerLocationSet={plan.partner_location_set}
      />
    );
  }
  return <Suggestions plan={plan} addButton={addButton} />;
}

function Suggestions({
  plan,
  addButton,
}: {
  plan: DatePlanDto;
  addButton: (place: PlaceCardDto) => ReactNode;
}) {
  const query = useQuery(suggestionsQueryOptions(plan.id));
  const error = query.error;
  if (error instanceof ApiError && error.code === 'location_required') {
    return (
      <LocationPrompt
        planId={plan.id}
        myLocationSet={false}
        partnerLocationSet={plan.partner_location_set}
      />
    );
  }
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
  adding,
  serverErrors,
  onAdd,
  onEdit,
}: {
  adding: boolean;
  serverErrors: Record<string, string>;
  onAdd: (input: AddChatItemInput) => void;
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
        {ADD_TO_CHAT}
      </Button>
    </form>
  );
}
