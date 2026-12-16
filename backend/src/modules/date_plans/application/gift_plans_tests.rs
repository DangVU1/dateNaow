//! Unit tests of the gift reads of date plans (plan 4 Task 4) on the
//! in-memory fake: only plans the reader may see (P31: never the partner's
//! surprise plan), only the reader's own gift budget (P32).

use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::modules::date_plans::application::get_gift_plan::GetGiftPlanHandler;
use crate::modules::date_plans::application::list_gift_plans::ListGiftPlansHandler;
use crate::modules::date_plans::application::test_support::{AN, BINH, CHI, FakeDatePlans, t0};
use crate::modules::date_plans::domain::{
    Budget, DatePlanRepository, GiftPlan, Mode, NewDatePlan, Phase,
};

/// The partner's budgets, which must never reach the other person.
const BINH_TOGETHER_BUDGET: i64 = 4_444_444;
const BINH_SURPRISE_BUDGET: i64 = 1_111_111;

fn gift(vnd: i64) -> Budget {
    Budget::gift(vnd).expect("valid gift budget")
}

async fn create(
    repo: &Arc<FakeDatePlans>,
    creator: Uuid,
    mode: Mode,
    starts_in: Duration,
    budget: Option<i64>,
) -> Uuid {
    repo.create(
        &NewDatePlan {
            creator_id: creator,
            mode,
            starts_at: t0() + starts_in,
            outing_budget: Budget::outing(500_000).expect("valid outing budget"),
            partner_area: None,
            gift_budget: budget.map(gift),
        },
        t0(),
    )
    .await
    .expect("create plan")
    .id
}

/// Plans of An (linked with Bình) and of the stranger Chi.
struct Plans {
    repo: Arc<FakeDatePlans>,
    couple: Uuid,
    /// An's together plan in 2 days; An's budget 300k, Bình's 4 444 444.
    together: Uuid,
    /// An's surprise plan tomorrow; An's budget 200k.
    an_surprise: Uuid,
    /// Bình's surprise plan in 3 days; Bình's budget 1 111 111.
    binh_surprise: Uuid,
    /// An's together plan that started an hour ago; An's budget 100k.
    past: Uuid,
    /// An's together plan in 4 days, cancelled.
    cancelled: Uuid,
    /// Chi's surprise plan in 5 days.
    chi_surprise: Uuid,
}

async fn plans() -> Plans {
    let repo = FakeDatePlans::new();
    let couple = repo.link(AN, BINH);
    let together = create(&repo, AN, Mode::Together, Duration::days(2), Some(300_000)).await;
    repo.set_gift_budget(together, BINH, Some(gift(BINH_TOGETHER_BUDGET)), t0())
        .await
        .expect("Bình's budget");
    let an_surprise = create(&repo, AN, Mode::Surprise, Duration::days(1), Some(200_000)).await;
    let binh_surprise = create(
        &repo,
        BINH,
        Mode::Surprise,
        Duration::days(3),
        Some(BINH_SURPRISE_BUDGET),
    )
    .await;
    let past = create(&repo, AN, Mode::Together, Duration::days(2), Some(100_000)).await;
    repo.set_start(past, t0() - Duration::hours(1));
    let cancelled = create(&repo, AN, Mode::Together, Duration::days(4), None).await;
    repo.cancel(cancelled, BINH, t0()).await.expect("cancel");
    let chi_surprise = create(&repo, CHI, Mode::Surprise, Duration::days(5), None).await;
    Plans {
        repo,
        couple,
        together,
        an_surprise,
        binh_surprise,
        past,
        cancelled,
        chi_surprise,
    }
}

fn ids(plans: &[GiftPlan]) -> Vec<Uuid> {
    plans.iter().map(|plan| plan.plan_id).collect()
}

fn budgets(plans: &[GiftPlan]) -> Vec<Option<i64>> {
    plans.iter().map(|plan| plan.my_gift_budget_vnd).collect()
}

#[tokio::test]
async fn gift_plans_include_only_visible_upcoming_plans_with_my_budget() {
    let p = plans().await;
    let list = ListGiftPlansHandler::new(p.repo.clone());

    let an = list.execute(AN, t0()).await.expect("list");
    assert_eq!(ids(&an), [p.an_surprise, p.together], "soonest first");
    assert_eq!(budgets(&an), [Some(200_000), Some(300_000)]);
    let together = &an[1];
    assert_eq!(together.mode, Mode::Together);
    assert_eq!(together.couple_id, Some(p.couple));
    assert_eq!(together.starts_at, t0() + Duration::days(2));
    assert_eq!(together.created_at, t0());
    assert_eq!(an[0].mode, Mode::Surprise);
    assert_eq!(an[0].couple_id, Some(p.couple), "created while linked");

    let binh = list.execute(BINH, t0()).await.expect("list");
    assert_eq!(ids(&binh), [p.together, p.binh_surprise]);
    assert_eq!(
        budgets(&binh),
        [Some(BINH_TOGETHER_BUDGET), Some(BINH_SURPRISE_BUDGET)],
        "Bình's own budgets"
    );

    let chi = list.execute(CHI, t0()).await.expect("list");
    assert_eq!(ids(&chi), [p.chi_surprise]);
    assert_eq!(budgets(&chi), [None]);

    // A plan leaves the list once it starts.
    let later = list
        .execute(AN, t0() + Duration::days(1))
        .await
        .expect("list");
    assert_eq!(ids(&later), [p.together]);
}

#[tokio::test]
async fn gift_plan_is_none_when_hidden_and_keeps_history_with_its_phase() {
    let p = plans().await;
    let get = GetGiftPlanHandler::new(p.repo.clone());
    let read =
        |plan_id: Uuid, user_id: Uuid, now: DateTime<Utc>| get.execute(plan_id, user_id, now);

    // The partner's surprise plan answers exactly like an unknown id.
    assert_eq!(read(p.binh_surprise, AN, t0()).await.expect("get"), None);
    assert_eq!(
        read(Uuid::from_u128(0xDEAD), AN, t0()).await.expect("get"),
        None
    );
    // A stranger sees nothing of the couple.
    for plan in [p.together, p.an_surprise, p.binh_surprise, p.past] {
        assert_eq!(read(plan, CHI, t0()).await.expect("get"), None);
    }

    let (together, phase) = read(p.together, AN, t0())
        .await
        .expect("get")
        .expect("visible");
    assert_eq!(phase, Phase::Upcoming);
    assert_eq!(together.my_gift_budget_vnd, Some(300_000));
    let (together, _) = read(p.together, BINH, t0())
        .await
        .expect("get")
        .expect("visible to the partner");
    assert_eq!(together.my_gift_budget_vnd, Some(BINH_TOGETHER_BUDGET));

    // History stays readable, with its phase, for the caller's 409.
    let (past, phase) = read(p.past, AN, t0()).await.expect("get").expect("visible");
    assert_eq!(phase, Phase::Past);
    assert_eq!(past.my_gift_budget_vnd, Some(100_000));
    let (_, phase) = read(p.cancelled, BINH, t0())
        .await
        .expect("get")
        .expect("visible");
    assert_eq!(phase, Phase::Cancelled);
    let (_, phase) = read(p.together, AN, t0() + Duration::days(2))
        .await
        .expect("get")
        .expect("visible");
    assert_eq!(phase, Phase::Past, "past from its start time on");
}
