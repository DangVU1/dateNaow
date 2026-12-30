import { useQueryClient } from '@tanstack/react-query';
import {
  useEffect,
  useEffectEvent,
  useImperativeHandle,
  useReducer,
  useRef,
  useState,
  type Ref,
} from 'react';
import { useNavigate } from 'react-router';
import { ApiError } from '../../shared/api/errors';
import type { GiftAnswer } from '../../shared/api/types';
import {
  datePlanQueryKey,
  datePlansQueryKey,
  listDatePlans,
} from '../date-plans/api';
import { storePlan } from '../date-plans/planCache';
import {
  answerGift,
  getGiftOccasions,
  getNextCatBubble,
  giftOccasionsQueryKey,
  setOccasionBudget,
  suggestGift,
} from './api';
import { CatBubble } from './CatBubble';
import bubbleStyles from './CatBubble.module.css';
import {
  ASK_KIND_LINE,
  budgetQuestion,
  EXHAUSTED_LINE,
  GONE_LINES,
  noFitLine,
  PICK_OCCASION_LINE,
  PICK_PLAN_LINE,
  reminderLine,
  suggestionLine,
  THINKING_LINE,
} from './catLines';
import {
  casualTarget,
  giftFlow,
  IDLE,
  occasionTarget,
  planTarget,
  type GiftAction,
  type GiftPlan,
  type GiftStep,
  type GiftTarget,
} from './giftFlow';
import { GiftActions, type BudgetDraft } from './GiftActions';
import styles from './GiftCat.module.css';

const ASK_LABEL = 'Nhờ mèo gợi ý quà';
const TIRED_MESSAGE = 'Mèo hơi mệt, bạn thử lại sau ít phút nhé.';
const ERROR_MESSAGE = 'Mèo chưa làm được, bạn thử lại nhé.';

const NO_DRAFT: BudgetDraft = { text: '' };

export interface GiftCatHandle {
  /** The page's own "Gợi ý quà": starts a manual ask (P52). */
  ask: () => void;
}

/** What the cat says at `step`; "" while it has nothing to say. */
function stepLine(step: GiftStep): string {
  switch (step.kind) {
    case 'idle':
      return '';
    case 'reminder':
      return reminderLine(step.bubble);
    case 'askKind':
      return ASK_KIND_LINE;
    case 'pickOccasion':
      return PICK_OCCASION_LINE;
    case 'pickPlan':
      return PICK_PLAN_LINE;
    case 'thinking':
      return THINKING_LINE;
    case 'askBudget':
      return budgetQuestion(step.target);
    case 'suggest':
      return suggestionLine(step.suggestion, step.target);
    case 'exhausted':
      return EXHAUSTED_LINE;
    case 'none':
      return noFitLine(step.target);
    case 'notice':
      return GONE_LINES[step.what];
  }
}

/**
 * The cat that reminds of occasions and suggests gifts (spec §7.3, P50-P53).
 * It asks the server once per visit what to say; with nothing to say it stays
 * collapsed, and a tap starts a manual ask.
 *
 * Focus: a bubble that arrives by itself never takes it. A step the user
 * asked for does, and so does the answer to it, unless the user has moved on
 * to something else on the page meanwhile.
 */
export function GiftCat({
  plan,
  mayAsk,
  checkBeforeAsk,
  hidden = false,
  onUsed,
  ref,
}: {
  /** The plan of a date plan page; without it, the home page. */
  plan?: GiftPlan;
  /** `false` while the cat must not ask the server what to say. */
  mayAsk: boolean;
  /** A last check just before it asks; `false` stops it for this visit. */
  checkBeforeAsk?: () => Promise<boolean>;
  /** Takes the cat off the page; what it was doing is kept. */
  hidden?: boolean;
  /** Called when the cat speaks on the page, by itself or when asked. */
  onUsed?: () => void;
  ref?: Ref<GiftCatHandle>;
}) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [{ step, open }, dispatch] = useReducer(giftFlow, IDLE);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState<BudgetDraft>(NO_DRAFT);
  // A new key makes the cat slide in with a bubble of its own.
  const [arrivals, setArrivals] = useState(0);
  // The line shows but focus is elsewhere: the live region reads it.
  const [announce, setAnnounce] = useState(false);
  const hostRef = useRef<HTMLDivElement>(null);
  const focusRequest = useRef(false);
  // Refs, not the state above: a second press comes before the next render.
  const sending = useRef(false);
  // Counts the user's own changes: an answer from before one is dropped.
  const turn = useRef(0);

  /** A change the user made. */
  const act = (action: GiftAction) => {
    turn.current += 1;
    sending.current = false;
    focusRequest.current = true;
    setBusy(false);
    setError(null);
    setDraft(NO_DRAFT);
    setAnnounce(false);
    dispatch(action);
  };

  const focusInCat = () =>
    hostRef.current?.contains(document.activeElement) === true;

  /** A change that came from the server; `takeFocus` when it may. */
  const receive = (action: GiftAction, takeFocus: boolean) => {
    if (takeFocus) focusRequest.current = true;
    // Focus that is on the text already does not move, so the new line would
    // not be read. Only the text is focusable without being a tab stop.
    const active = document.activeElement;
    const onText =
      focusInCat() && active instanceof HTMLElement && active.tabIndex === -1;
    setAnnounce(!takeFocus || onText);
    dispatch(action);
  };

  /** The answer to something the user asked for in the bubble. */
  const settle = (action: GiftAction) => {
    receive(action, focusInCat() || document.activeElement === document.body);
  };

  /**
   * Runs one request at a time; presses while it runs do nothing. `target`
   * is what it is about, for its errors.
   */
  const send = <T,>(
    request: () => Promise<T>,
    onDone: (result: T) => void,
    target?: GiftTarget,
  ) => {
    if (sending.current) return;
    sending.current = true;
    setBusy(true);
    setError(null);
    const started = turn.current;
    const finish = (then: () => void) => {
      if (turn.current !== started) return;
      sending.current = false;
      setBusy(false);
      then();
    };
    request().then(
      (result) => {
        finish(() => {
          onDone(result);
        });
      },
      (err: unknown) => {
        finish(() => {
          fail(err, target);
        });
      },
    );
  };

  const fail = (err: unknown, target: GiftTarget | undefined) => {
    if (err instanceof ApiError && target !== undefined) {
      if (err.code === 'budget_required') {
        settle({ type: 'budget', target });
        return;
      }
      if (err.code === 'no_suggestion') {
        suggest(target, true);
        return;
      }
      if (err.code === 'plan_closed' || err.status === 404) {
        if (target.planId !== null) {
          // The page may still show the plan as open.
          void queryClient.invalidateQueries({
            queryKey: datePlanQueryKey(target.planId),
          });
        }
        settle({
          type: 'gone',
          what: target.planId === null ? 'occasion' : 'plan',
        });
        return;
      }
    }
    const tired = err instanceof ApiError && err.status === 429;
    setError(tired ? TIRED_MESSAGE : ERROR_MESSAGE);
  };

  const suggest = (target: GiftTarget, restart: boolean) => {
    send(
      () => suggestGift(target.key, restart),
      ({ suggestion }) => {
        settle({ type: 'suggestion', target, suggestion, restart });
      },
      target,
    );
  };

  /** An occasion is known: the server says if it still needs a budget. */
  const choose = (target: GiftTarget) => {
    act({ type: 'think', target });
    suggest(target, true);
  };

  const saveBudget = (target: GiftTarget, vnd: number) => {
    const started = turn.current;
    send(
      async () => {
        await setOccasionBudget(target.key, vnd);
        if (target.planId !== null) {
          await storePlan(queryClient, target.planId, (current) => ({
            ...current,
            my_gift_budget_vnd: vnd,
          }));
        }
        // The user moved on: a new round now would change the gift that the
        // server takes "Chốt món này" to be about. This answer is dropped.
        if (turn.current !== started) return { suggestion: null };
        return suggestGift(target.key, true);
      },
      ({ suggestion }) => {
        settle({
          type: 'suggestion',
          target: { ...target, budgetVnd: vnd },
          suggestion,
          restart: true,
        });
      },
      target,
    );
  };

  const answer = (target: GiftTarget, value: GiftAnswer) => {
    send(
      () => answerGift(target.key, value),
      () => {
        settle({ type: 'finish' });
      },
      target,
    );
  };

  const listOccasions = () => {
    send(
      () =>
        queryClient.fetchQuery({
          queryKey: giftOccasionsQueryKey,
          queryFn: getGiftOccasions,
          retry: false,
        }),
      ({ items }) => {
        settle({ type: 'occasions', items });
      },
    );
  };

  /** The first page holds the nearest plans; more would not fit a bubble. */
  const upcomingPlans = async () => {
    const page = await queryClient.fetchQuery({
      queryKey: datePlansQueryKey('upcoming', 1),
      queryFn: () => listDatePlans('upcoming', 1),
      retry: false,
    });
    return page.items;
  };

  const listPlans = () => {
    send(upcomingPlans, (plans) => {
      // Not `choose`: the user may have moved on while the list loaded.
      if (plans.length === 0) suggest(casualTarget(), true);
      else settle({ type: 'plans', plans });
    });
  };

  const ask = () => {
    onUsed?.();
    // On a plan page the occasion is known: no question (P52).
    if (plan !== undefined && step.kind === 'thinking' && busy) {
      // Asked already: only bring the bubble back.
      focusRequest.current = true;
      dispatch({ type: 'open' });
    } else if (plan === undefined) act({ type: 'askKind' });
    else choose(planTarget(plan));
  };
  useImperativeHandle(ref, () => ({ ask }));

  // A request made while the cat is off the page must not take focus when it
  // comes back: by then the user is doing something else.
  useEffect(() => {
    if (hidden) focusRequest.current = false;
  });

  /** On the home page a bubble names its plan by id only. */
  const findPlan = async (
    planId: string | null,
  ): Promise<GiftPlan | undefined> => {
    if (plan !== undefined || planId === null) return plan;
    try {
      return (await upcomingPlans()).find((row) => row.id === planId);
    } catch {
      // The bubble then says "buổi hẹn" without the time.
      return undefined;
    }
  };

  // Once per visit, when the page is looked at: the server counts what it
  // answers as shown. The ref outlives StrictMode's second effect.
  const asked = useRef(false);

  const askWhatToSay = useEffectEvent(async () => {
    const started = turn.current;
    try {
      if (checkBeforeAsk !== undefined && !(await checkBeforeAsk())) return;
    } catch {
      // Nothing was asked yet: the next look at the tab tries again.
      asked.current = false;
      return;
    }
    try {
      // Left the page: the server would count a bubble nobody saw.
      if (hostRef.current === null) return;
      if (turn.current !== started) {
        // The user was faster: ask once their flow is over.
        asked.current = false;
        return;
      }
      const { bubble } = await getNextCatBubble(
        plan === undefined
          ? { context: 'home' }
          : { context: 'date_plan', plan_id: plan.id },
      );
      if (bubble === null) return;
      const { occasion } = bubble;
      const target = occasionTarget(occasion, await findPlan(occasion.plan_id));
      // The user started a flow meanwhile: it is not replaced.
      if (turn.current !== started) return;
      setArrivals((n) => n + 1);
      // Only a user already on the cat moves into the bubble.
      receive({ type: 'bubble', bubble, target }, focusInCat());
    } catch {
      // Silent (P57): the cat stays collapsed and can still be asked.
    }
  });

  const ready = mayAsk && !hidden && step.kind === 'idle';
  useEffect(() => {
    if (!ready) return;
    const askOnce = () => {
      if (asked.current || document.visibilityState !== 'visible') return;
      asked.current = true;
      void askWhatToSay();
    };
    askOnce();
    document.addEventListener('visibilitychange', askOnce);
    return () => {
      document.removeEventListener('visibilitychange', askOnce);
    };
  }, [ready]);

  // Not when a bubble arrives: one that comes while the cat is off the page
  // waits until it is back.
  const speaking = !hidden && step.kind !== 'idle';
  const reportUsed = useEffectEvent(() => {
    onUsed?.();
  });
  useEffect(() => {
    if (speaking) reportUsed();
  }, [speaking]);

  const line = stepLine(step);
  return (
    <div ref={hostRef} className={styles.host}>
      {!hidden && (
        <CatBubble
          key={arrivals}
          open={open}
          openLabel={step.kind === 'idle' ? ASK_LABEL : undefined}
          focusRequestRef={focusRequest}
          onOpen={() => {
            if (step.kind === 'idle') {
              ask();
              return;
            }
            setAnnounce(false);
            dispatch({ type: 'open' });
          }}
          onCollapse={() => {
            dispatch({ type: 'collapse' });
          }}
          actions={
            step.kind === 'idle' ||
            (step.kind === 'thinking' && error === null) ? undefined : (
              <GiftActions
                step={step}
                busy={busy}
                failed={error !== null}
                draft={draft}
                onDraft={setDraft}
                onCreatePlan={(date) => {
                  // In the router state: the date may be the partner's
                  // birthday, which must not be in an address (P59).
                  void navigate('/date-plans/new', { state: { date } });
                }}
                onListOccasions={listOccasions}
                onListPlans={listPlans}
                onChoose={choose}
                onNext={(target) => {
                  suggest(target, false);
                }}
                onChangeBudget={(target) => {
                  act({ type: 'budget', target });
                }}
                onBudget={saveBudget}
                onAnswer={answer}
                onClose={() => {
                  act({ type: 'finish' });
                }}
              />
            )
          }
        >
          <p>{line}</p>
          {/* Always in the bubble so an error is announced. */}
          <p role="alert" className={bubbleStyles.error}>
            {error}
          </p>
        </CatBubble>
      )}
      <p aria-live="polite" className={styles.srOnly}>
        {announce && open && !hidden ? line : null}
      </p>
    </div>
  );
}
