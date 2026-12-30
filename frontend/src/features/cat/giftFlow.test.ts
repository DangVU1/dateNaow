import {
  gift,
  giftBubble,
  occasionItem,
  PLAN_KEY,
  planRow,
  reminder,
  VALENTINE,
  VALENTINE_KEY,
} from '../../test/cat';
import {
  casualTarget,
  giftFlow,
  IDLE,
  itemTarget,
  occasionTarget,
  planTarget,
  type GiftAction,
  type GiftFlow,
} from './giftFlow';

const target = occasionTarget(VALENTINE);
const suggestion = gift();

function run(actions: GiftAction[], from: GiftFlow = IDLE): GiftFlow {
  return actions.reduce(giftFlow, from);
}

const suggesting = run([
  { type: 'think', target },
  { type: 'suggestion', target, suggestion, restart: true },
]);

test('reducer: every transition of the gift flow', () => {
  expect(IDLE).toEqual({ step: { kind: 'idle' }, open: false });

  // Asked by the user, on the home page.
  let flow = run([{ type: 'askKind' }]);
  expect(flow).toEqual({ step: { kind: 'askKind' }, open: true });
  const items = [occasionItem()];
  expect(run([{ type: 'occasions', items }], flow)).toEqual({
    step: { kind: 'pickOccasion', items },
    open: true,
  });
  const plans = [planRow()];
  expect(run([{ type: 'plans', plans }], flow)).toEqual({
    step: { kind: 'pickPlan', plans },
    open: true,
  });

  // An occasion is chosen: the server decides what comes next.
  flow = run([{ type: 'think', target }]);
  expect(flow).toEqual({ step: { kind: 'thinking', target }, open: true });
  expect(run([{ type: 'budget', target }], flow)).toEqual({
    step: { kind: 'askBudget', target },
    open: true,
  });
  expect(
    run([{ type: 'suggestion', target, suggestion, restart: true }], flow),
  ).toEqual({ step: { kind: 'suggest', target, suggestion }, open: true });
  expect(
    run(
      [{ type: 'suggestion', target, suggestion: null, restart: true }],
      flow,
    ),
  ).toEqual({ step: { kind: 'none', target }, open: true });
  expect(run([{ type: 'gone', what: 'plan' }], flow)).toEqual({
    step: { kind: 'notice', what: 'plan' },
    open: true,
  });

  // "Gợi ý khác" until there is nothing left, then another budget.
  const other = gift({ gift_name: 'Son' });
  expect(
    run(
      [{ type: 'suggestion', target, suggestion: other, restart: false }],
      suggesting,
    ).step,
  ).toEqual({ kind: 'suggest', target, suggestion: other });
  flow = run(
    [{ type: 'suggestion', target, suggestion: null, restart: false }],
    suggesting,
  );
  expect(flow.step).toEqual({ kind: 'exhausted', target });
  expect(run([{ type: 'budget', target }], flow).step).toEqual({
    kind: 'askBudget',
    target,
  });

  // An answer ends the flow.
  expect(run([{ type: 'finish' }], suggesting)).toEqual(IDLE);
});

test('a bubble of the cat opens at its own step', () => {
  const bubble = reminder();
  expect(run([{ type: 'bubble', bubble, target }])).toEqual({
    step: { kind: 'reminder', bubble, target },
    open: true,
  });
  expect(run([{ type: 'bubble', bubble: giftBubble(), target }]).step).toEqual({
    kind: 'suggest',
    target,
    suggestion,
  });
  expect(
    run([
      {
        type: 'bubble',
        bubble: giftBubble({ budget_required: true, suggestion: null }),
        target,
      },
    ]).step,
  ).toEqual({ kind: 'askBudget', target });
  expect(
    run([{ type: 'bubble', bubble: giftBubble({ suggestion: null }), target }])
      .step,
  ).toEqual({ kind: 'none', target });
});

test('a late bubble never replaces a flow, open or collapsed', () => {
  const late: GiftAction = { type: 'bubble', bubble: reminder(), target };
  expect(run([late], suggesting)).toBe(suggesting);
  const collapsed = run([{ type: 'collapse' }], suggesting);
  expect(run([late], collapsed)).toBe(collapsed);
});

test('collapsing keeps the step, except for a notice', () => {
  const collapsed = run([{ type: 'collapse' }], suggesting);
  expect(collapsed).toEqual({ ...suggesting, open: false });
  expect(run([{ type: 'open' }], collapsed)).toEqual(suggesting);
  // An answer that arrives while collapsed does not open the bubble.
  expect(run([{ type: 'budget', target }], collapsed).open).toBe(false);

  expect(
    run([
      { type: 'think', target },
      { type: 'gone', what: 'occasion' },
      { type: 'collapse' },
    ]),
  ).toEqual(IDLE);
  // Nothing to open.
  expect(run([{ type: 'open' }])).toEqual(IDLE);
});

test('targets carry the key, the name and the known budget', () => {
  expect(target).toEqual({
    key: VALENTINE_KEY,
    label: 'Valentine',
    planId: null,
    budgetVnd: null,
  });
  expect(itemTarget(occasionItem({ my_budget_vnd: 500_000 }))).toEqual({
    ...target,
    budgetVnd: 500_000,
  });
  expect(
    planTarget({
      id: 'plan-1',
      starts_at: '2026-12-26T12:30:00Z',
      my_gift_budget_vnd: 200_000,
    }),
  ).toEqual({
    key: PLAN_KEY,
    label: 'buổi hẹn tối thứ 7',
    planId: 'plan-1',
    budgetVnd: 200_000,
  });
  // 23:30 on 6 December in London is already 7 December in Vietnam.
  expect(casualTarget(new Date('2026-12-06T23:30:00Z'))).toEqual({
    key: 'casual-2026-12-07',
    label: 'date thường',
    planId: null,
    budgetVnd: null,
  });
});
