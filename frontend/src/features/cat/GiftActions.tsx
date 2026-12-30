import type { ReactNode } from 'react';
import type {
  DatePlanSummaryDto,
  GiftAnswer,
  GiftOccasionItemDto,
} from '../../shared/api/types';
import { parseShortVnd } from '../../shared/money';
import { Button } from '../../shared/ui/Button';
import { TextField } from '../../shared/ui/TextField';
import { planDateTime, planTitle } from '../date-plans/format';
import { MAX_BUDGET_VND } from '../date-plans/planForm';
import { occasionRow } from './catLines';
import {
  casualTarget,
  itemTarget,
  planTarget,
  type GiftStep,
  type GiftTarget,
} from './giftFlow';
import styles from './GiftCat.module.css';

const SUGGEST = 'Gợi ý quà';
const NO_PLAN = 'Không gắn với buổi hẹn nào';
const BUDGET_LABEL = 'Số khác';
const BUDGET_NOTE = 'Chỉ mình bạn thấy';
const BUDGET_ERROR = 'Bạn nhập từ 0 đến 100tr, ví dụ 500k hoặc 1,5tr nhé.';

const QUICK_BUDGETS: readonly { label: string; vnd: number }[] = [
  { label: '200k', vnd: 200_000 },
  { label: '500k', vnd: 500_000 },
  { label: '1tr', vnd: 1_000_000 },
];

/** The budget box; kept by the caller so collapsing does not lose it. */
export interface BudgetDraft {
  text: string;
  error?: string;
}

export interface GiftActionsProps {
  step: GiftStep;
  /** A request is running: presses do nothing. */
  busy: boolean;
  /** The last request failed. */
  failed: boolean;
  draft: BudgetDraft;
  onDraft: (draft: BudgetDraft) => void;
  /** `date`: the day of the occasion, `YYYY-MM-DD`. */
  onCreatePlan: (date: string | null) => void;
  onListOccasions: () => void;
  onListPlans: () => void;
  /** An occasion is chosen. */
  onChoose: (target: GiftTarget) => void;
  /** "Gợi ý khác": the next gift of this round. */
  onNext: (target: GiftTarget) => void;
  onChangeBudget: (target: GiftTarget) => void;
  onBudget: (target: GiftTarget, vnd: number) => void;
  onAnswer: (target: GiftTarget, answer: GiftAnswer) => void;
  onClose: () => void;
}

/** The buttons under what the cat says, for each step (P50, P52, P53). */
export function GiftActions(props: GiftActionsProps) {
  const { step, busy } = props;

  switch (step.kind) {
    case 'idle':
      return null;
    case 'reminder': {
      const { bubble, target } = step;
      const choose = () => {
        props.onChoose(target);
      };
      if (bubble.prepared) {
        return (
          <>
            <Choice primary busy={busy} onPress={choose}>
              {SUGGEST}
            </Choice>
            <Choice
              busy={busy}
              onPress={() => {
                props.onAnswer(target, 'ready');
              }}
            >
              Sẵn sàng rồi
            </Choice>
          </>
        );
      }
      return (
        <>
          <Choice
            primary
            busy={busy}
            onPress={() => {
              props.onCreatePlan(bubble.occasion.date);
            }}
          >
            Tạo buổi hẹn
          </Choice>
          <Choice busy={busy} onPress={choose}>
            {SUGGEST}
          </Choice>
          <Choice
            busy={busy}
            onPress={() => {
              props.onAnswer(target, 'dismiss');
            }}
          >
            Không
          </Choice>
        </>
      );
    }
    case 'askKind':
      return (
        <>
          <Choice busy={busy} onPress={props.onListOccasions}>
            Dịp lễ
          </Choice>
          <Choice busy={busy} onPress={props.onListPlans}>
            Date thường
          </Choice>
        </>
      );
    case 'pickOccasion':
      return <OccasionRows {...props} items={step.items} />;
    case 'pickPlan':
      return <PlanRows {...props} plans={step.plans} />;
    case 'thinking':
      if (!props.failed) return null;
      return (
        <Choice
          primary
          busy={busy}
          onPress={() => {
            // This button goes away, so focus must move.
            props.onChoose(step.target);
          }}
        >
          Thử lại
        </Choice>
      );
    case 'askBudget':
      return <BudgetForm {...props} target={step.target} />;
    case 'suggest':
      return (
        <>
          <Choice
            primary
            busy={busy}
            onPress={() => {
              props.onAnswer(step.target, 'chosen');
            }}
          >
            Chốt món này
          </Choice>
          <Choice
            busy={busy}
            onPress={() => {
              props.onNext(step.target);
            }}
          >
            Gợi ý khác
          </Choice>
          <GiveUp {...props} target={step.target} />
        </>
      );
    case 'exhausted':
    case 'none':
      return (
        <>
          <Choice
            primary
            busy={busy}
            onPress={() => {
              props.onChangeBudget(step.target);
            }}
          >
            Đổi ngân sách
          </Choice>
          <GiveUp {...props} target={step.target} />
        </>
      );
    case 'notice':
      return (
        <Choice busy={busy} onPress={props.onClose}>
          Đóng
        </Choice>
      );
  }
}

/** Never `disabled` while sending: that would drop keyboard focus. */
function Choice({
  primary = false,
  row = false,
  busy,
  onPress,
  children,
}: {
  primary?: boolean;
  /** A row of a list: its text starts on the left. */
  row?: boolean;
  busy: boolean;
  onPress: () => void;
  children: ReactNode;
}) {
  return (
    <Button
      variant={primary ? 'primary' : 'secondary'}
      className={row ? `${styles.button} ${styles.row}` : styles.button}
      aria-disabled={busy}
      onClick={() => {
        if (!busy) onPress();
      }}
    >
      {children}
    </Button>
  );
}

function OccasionRows({
  items,
  busy,
  onChoose,
}: GiftActionsProps & { items: GiftOccasionItemDto[] }) {
  return (
    <div className={styles.list}>
      {items.map((item) => (
        <Choice
          key={item.key}
          row
          busy={busy}
          onPress={() => {
            onChoose(itemTarget(item));
          }}
        >
          {occasionRow(item)}
        </Choice>
      ))}
    </div>
  );
}

function PlanRows({
  plans,
  busy,
  onChoose,
}: GiftActionsProps & { plans: DatePlanSummaryDto[] }) {
  return (
    <div className={styles.list}>
      {plans.map((plan) => (
        <Choice
          key={plan.id}
          row
          busy={busy}
          onPress={() => {
            onChoose(planTarget(plan));
          }}
        >
          {`${planTitle(plan.starts_at)} · ${planDateTime(plan.starts_at)}`}
        </Choice>
      ))}
      <Choice
        row
        busy={busy}
        onPress={() => {
          onChoose(casualTarget());
        }}
      >
        {NO_PLAN}
      </Choice>
    </div>
  );
}

function GiveUp({
  target,
  busy,
  onAnswer,
}: GiftActionsProps & { target: GiftTarget }) {
  return (
    <>
      <Choice
        busy={busy}
        onPress={() => {
          onAnswer(target, 'self');
        }}
      >
        Mình tự lo quà rồi
      </Choice>
      <Choice
        busy={busy}
        onPress={() => {
          onAnswer(target, 'none');
        }}
      >
        Không tặng quà lần này
      </Choice>
    </>
  );
}

/** The usual amounts, sent at once, or one typed in ("500k", "1,5tr"). */
function BudgetForm({
  target,
  busy,
  draft,
  onDraft,
  onBudget,
}: GiftActionsProps & { target: GiftTarget }) {
  return (
    <form
      className={styles.budget}
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        if (busy) return;
        const parsed = parseShortVnd(draft.text);
        if (
          !parsed.ok ||
          parsed.value === null ||
          parsed.value > MAX_BUDGET_VND
        ) {
          onDraft({ ...draft, error: BUDGET_ERROR });
          event.currentTarget.querySelector('input')?.focus();
          return;
        }
        onBudget(target, parsed.value);
      }}
    >
      <div className={styles.quick}>
        {QUICK_BUDGETS.map(({ label, vnd }) => (
          <Choice
            key={vnd}
            busy={busy}
            onPress={() => {
              onBudget(target, vnd);
            }}
          >
            {label}
          </Choice>
        ))}
      </div>
      <TextField
        label={BUDGET_LABEL}
        autoComplete="off"
        enterKeyHint="send"
        readOnly={busy}
        value={draft.text}
        error={draft.error}
        onChange={(event) => {
          onDraft({ text: event.target.value });
        }}
      />
      <p className={styles.note}>{BUDGET_NOTE}</p>
      <Button type="submit" className={styles.button} aria-disabled={busy}>
        Gửi
      </Button>
    </form>
  );
}
