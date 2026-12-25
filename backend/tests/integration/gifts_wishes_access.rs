//! Plan 4 Task 4: what gift suggestions may read from other modules, with
//! the permission checks in the use cases (Review Focus 1 and 4). Wishes
//! are read only by the linked giver and never quoted; plans only as the
//! reader may see them (never the partner's surprise plan) and with the
//! reader's own gift budget only; partner facts only from the reader's own
//! notes.

use axum::http::StatusCode;
use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::date_plans::domain::{
    Budget, DatePlanRepository, GiftPlan, Mode, NewDatePlan, Phase,
};
use datenaow::modules::date_plans::infrastructure::PgDatePlanRepository;
use datenaow::modules::partner_notes::application::get_partner_facts::PartnerFacts;
use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::modules::wishes::application::get_wishes_for_giver::{
    AnalyzedWish, GetWishesForGiverQuery,
};
use datenaow::shared::actor::Role;

use datenaow::shared::clock::Clock;

use crate::common::TestApp;

const PASSWORD: &str = "correct horse battery";
const CANARY_WISH: &str = "CANARYGIFTWISH rất muốn nến thơm 300k";

/// A signed-in user: access token and id.
struct User {
    token: String,
    id: Uuid,
}

async fn register(app: &TestApp, email: &str) -> User {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    User {
        token: res.body["access_token"]
            .as_str()
            .expect("access_token")
            .to_owned(),
        id: res.body["user"]["id"]
            .as_str()
            .expect("user id")
            .parse()
            .expect("uuid"),
    }
}

async fn post(app: &TestApp, user: &User, path: &str, body: serde_json::Value) -> Uuid {
    let res = app.post(path).bearer(&user.token).json(&body).send().await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").parse().expect("uuid")
}

async fn wishes_for(app: &TestApp, giver: &User) -> Vec<AnalyzedWish> {
    app.state
        .wishes
        .for_giver
        .execute(GetWishesForGiverQuery { giver_id: giver.id })
        .await
        .expect("read wishes")
}

fn assert_not_quoted(wishes: &[AnalyzedWish]) {
    let debug = format!("{wishes:?}").to_lowercase();
    assert!(!debug.contains("canarygiftwish"), "{debug}");
    assert!(!debug.contains("rất muốn nến thơm 300k"), "{debug}");
}

#[sqlx::test]
async fn after_unlinking_the_former_partner_reads_no_wishes(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    let chi = register(&app, "chi@example.com").await;
    let admin = register(&app, "admin@example.com").await;
    let promoted = PgUserRepository::new(pool.clone())
        .set_role(
            &Email::parse("admin@example.com").expect("email"),
            Role::Admin,
        )
        .await
        .expect("set_role runs");
    assert!(promoted);

    app.link(&an.token, &binh.token).await;
    let canary = post(
        &app,
        &binh,
        "/api/v1/wishes",
        json!({ "body": CANARY_WISH }),
    )
    .await;
    // A wish with no known gift takes no part in suggestions.
    post(
        &app,
        &binh,
        "/api/v1/wishes",
        json!({ "body": "một chuyến đi xa" }),
    )
    .await;
    let chi_wish = post(
        &app,
        &chi,
        "/api/v1/wishes",
        json!({ "body": "rất muốn nến thơm" }),
    )
    .await;

    // The giver reads the partner's analysed wish, never its text.
    let read = wishes_for(&app, &an).await;
    assert_eq!(read.iter().map(|w| w.wish_id).collect::<Vec<_>>(), [canary]);
    assert_eq!(read[0].analysis.items[0].gift_name, "Nến thơm");
    assert_eq!(read[0].analysis.price_vnd, Some(300_000));
    assert_not_quoted(&read);

    // The owner reads the giver's wishes (none), never their own; a
    // stranger and an admin read nothing.
    for who in [&binh, &chi, &admin] {
        let read = wishes_for(&app, who).await;
        assert!(read.is_empty(), "{read:?}");
    }

    let res = app.delete("/api/v1/couple").bearer(&an.token).send().await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);

    // The former partner, and the owner, read nothing after unlinking,
    // while the wish itself is still there: the link check is what stops it.
    for who in [&an, &binh] {
        let read = wishes_for(&app, who).await;
        assert!(read.is_empty(), "{read:?}");
    }
    let res = app.get("/api/v1/wishes").bearer(&binh.token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert!(res.text.contains("CANARYGIFTWISH"), "{}", res.text);

    // Bình relinks with Chi: each reads only the new partner's wishes, and
    // the former giver still reads nothing.
    app.link(&binh.token, &chi.token).await;
    let read = wishes_for(&app, &chi).await;
    assert_eq!(read.iter().map(|w| w.wish_id).collect::<Vec<_>>(), [canary]);
    assert_not_quoted(&read);
    let read = wishes_for(&app, &binh).await;
    assert_eq!(
        read.iter().map(|w| w.wish_id).collect::<Vec<_>>(),
        [chi_wish]
    );
    for who in [&an, &admin] {
        let read = wishes_for(&app, who).await;
        assert!(read.is_empty(), "{read:?}");
    }
}

// ------------------------------------------------------------- gift plans

/// "Now" of the plan tests: 2026-12-10T12:00:00Z.
fn now() -> DateTime<Utc> {
    "2026-12-10T12:00:00Z".parse().expect("valid timestamp")
}

const BINH_TOGETHER_BUDGET: i64 = 4_444_444;
const BINH_SURPRISE_BUDGET: i64 = 1_111_111;

async fn insert_user(pool: &PgPool, email: &str) -> Uuid {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO users (email, password_hash) VALUES ($1, 'x') RETURNING id",
    )
    .bind(email)
    .fetch_one(pool)
    .await
    .expect("insert user")
}

/// Links `a` and `b` directly in the tables, like a redeem does.
async fn insert_couple(pool: &PgPool, a: Uuid, b: Uuid) -> Uuid {
    let couple =
        sqlx::query_scalar::<_, Uuid>("INSERT INTO couples (linked_at) VALUES ($1) RETURNING id")
            .bind(now() - Duration::days(30))
            .fetch_one(pool)
            .await
            .expect("insert couple");
    for member in [a, b] {
        sqlx::query("INSERT INTO couple_members (couple_id, user_id) VALUES ($1, $2)")
            .bind(couple)
            .bind(member)
            .execute(pool)
            .await
            .expect("insert member");
    }
    couple
}

fn gift(vnd: i64) -> Budget {
    Budget::gift(vnd).expect("valid gift budget")
}

async fn create_plan(
    repo: &PgDatePlanRepository,
    creator: Uuid,
    mode: Mode,
    starts_in: Duration,
    budget: Option<i64>,
) -> Uuid {
    create_plan_at(repo, now(), creator, mode, starts_in, budget).await
}

/// Like `create_plan`, created at `at`.
async fn create_plan_at(
    repo: &PgDatePlanRepository,
    at: DateTime<Utc>,
    creator: Uuid,
    mode: Mode,
    starts_in: Duration,
    budget: Option<i64>,
) -> Uuid {
    repo.create(
        &NewDatePlan {
            creator_id: creator,
            mode,
            starts_at: at + starts_in,
            outing_budget: Budget::outing(500_000).expect("valid outing budget"),
            partner_area: None,
            gift_budget: budget.map(gift),
        },
        at,
    )
    .await
    .expect("create plan")
    .id
}

fn ids(plans: &[GiftPlan]) -> Vec<Uuid> {
    plans.iter().map(|plan| plan.plan_id).collect()
}

fn budgets(plans: &[GiftPlan]) -> Vec<Option<i64>> {
    plans.iter().map(|plan| plan.my_gift_budget_vnd).collect()
}

#[sqlx::test]
async fn gift_plans_never_include_partners_surprise_plan_or_partners_budget(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgDatePlanRepository::new(pool.clone());
    let an = insert_user(&pool, "an@example.com").await;
    let binh = insert_user(&pool, "binh@example.com").await;
    let chi = insert_user(&pool, "chi@example.com").await;
    let couple = insert_couple(&pool, an, binh).await;

    let together = create_plan(&repo, an, Mode::Together, Duration::days(2), Some(300_000)).await;
    repo.set_gift_budget(together, binh, Some(gift(BINH_TOGETHER_BUDGET)), now())
        .await
        .expect("Bình's budget");
    let binh_surprise = create_plan(
        &repo,
        binh,
        Mode::Surprise,
        Duration::days(1),
        Some(BINH_SURPRISE_BUDGET),
    )
    .await;
    let an_surprise =
        create_plan(&repo, an, Mode::Surprise, Duration::days(3), Some(200_000)).await;
    let past = create_plan(&repo, an, Mode::Together, Duration::days(2), Some(100_000)).await;
    sqlx::query("UPDATE date_plans SET starts_at = $2 WHERE id = $1")
        .bind(past)
        .bind(now() - Duration::hours(1))
        .execute(&pool)
        .await
        .expect("move plan into the past");
    let cancelled = create_plan(&repo, binh, Mode::Together, Duration::days(4), None).await;
    repo.cancel(cancelled, an, now()).await.expect("cancel");
    let chi_plan = create_plan(&repo, chi, Mode::Surprise, Duration::days(5), None).await;

    let list = &app.state.date_plans.list_gift_plans;
    let an_plans = list.execute(an, now()).await.expect("list");
    assert_eq!(ids(&an_plans), [together, an_surprise], "soonest first");
    assert_eq!(budgets(&an_plans), [Some(300_000), Some(200_000)]);
    assert_eq!(an_plans[0].mode, Mode::Together);
    assert_eq!(an_plans[0].couple_id, Some(couple));
    assert_eq!(an_plans[0].starts_at, now() + Duration::days(2));
    assert_eq!(an_plans[0].created_at, now());
    for plan in &an_plans {
        assert!(
            ![Some(BINH_TOGETHER_BUDGET), Some(BINH_SURPRISE_BUDGET)]
                .contains(&plan.my_gift_budget_vnd),
            "{plan:?}"
        );
    }

    let binh_plans = list.execute(binh, now()).await.expect("list");
    assert_eq!(ids(&binh_plans), [binh_surprise, together]);
    assert_eq!(
        budgets(&binh_plans),
        [Some(BINH_SURPRISE_BUDGET), Some(BINH_TOGETHER_BUDGET)]
    );
    let chi_plans = list.execute(chi, now()).await.expect("list");
    assert_eq!(ids(&chi_plans), [chi_plan]);
    assert_eq!(budgets(&chi_plans), [None]);

    let get = &app.state.date_plans.get_gift_plan;
    // The partner's surprise plan answers exactly like an unknown id.
    assert_eq!(
        get.execute(binh_surprise, an, now()).await.expect("get"),
        None
    );
    assert_eq!(
        get.execute(Uuid::from_u128(0xDEAD), an, now())
            .await
            .expect("get"),
        None
    );
    for plan in [together, an_surprise, binh_surprise, past, cancelled] {
        assert_eq!(get.execute(plan, chi, now()).await.expect("get"), None);
    }

    let (plan, phase) = get
        .execute(together, an, now())
        .await
        .expect("get")
        .expect("visible");
    assert_eq!(phase, Phase::Upcoming);
    assert_eq!(plan.my_gift_budget_vnd, Some(300_000));
    let (plan, _) = get
        .execute(together, binh, now())
        .await
        .expect("get")
        .expect("visible");
    assert_eq!(plan.my_gift_budget_vnd, Some(BINH_TOGETHER_BUDGET));
    let (plan, phase) = get
        .execute(past, an, now())
        .await
        .expect("get")
        .expect("history stays visible");
    assert_eq!(phase, Phase::Past);
    assert_eq!(plan.my_gift_budget_vnd, Some(100_000));
    let (plan, phase) = get
        .execute(cancelled, an, now())
        .await
        .expect("get")
        .expect("history stays visible");
    assert_eq!(phase, Phase::Cancelled);
    assert_eq!(plan.my_gift_budget_vnd, None);
}

#[sqlx::test]
async fn gift_plans_follow_unlinking_and_relinking(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgDatePlanRepository::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    let chi = register(&app, "chi@example.com").await;
    let admin = register(&app, "admin@example.com").await;
    sqlx::query("UPDATE users SET role = 'admin' WHERE id = $1")
        .bind(admin.id)
        .execute(&pool)
        .await
        .expect("make admin");
    let at = app.clock.now();

    app.link(&an.token, &binh.token).await;
    let old_together =
        create_plan_at(&repo, at, an.id, Mode::Together, Duration::days(3), None).await;
    let linked_surprise = create_plan_at(
        &repo,
        at,
        an.id,
        Mode::Surprise,
        Duration::days(4),
        Some(200_000),
    )
    .await;
    let res = app.delete("/api/v1/couple").bearer(&an.token).send().await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);

    // Planned while single: no couple, still the creator's.
    let single_surprise = create_plan_at(
        &repo,
        at,
        an.id,
        Mode::Surprise,
        Duration::days(5),
        Some(300_000),
    )
    .await;
    app.link(&binh.token, &chi.token).await;
    let new_together =
        create_plan_at(&repo, at, chi.id, Mode::Together, Duration::days(6), None).await;

    let list = &app.state.date_plans.list_gift_plans;
    let listed = |user: &User| list.execute(user.id, at);
    assert_eq!(ids(&listed(&an).await.expect("list")), [single_surprise]);
    assert_eq!(ids(&listed(&binh).await.expect("list")), [new_together]);
    assert_eq!(ids(&listed(&chi).await.expect("list")), [new_together]);
    assert!(listed(&admin).await.expect("list").is_empty());

    let get = &app.state.date_plans.get_gift_plan;
    // The old couple's plans were cancelled by the unlink and stay history
    // for both former members only.
    for (plan, user) in [
        (old_together, &an),
        (old_together, &binh),
        (linked_surprise, &an),
    ] {
        let (_, phase) = get
            .execute(plan, user.id, at)
            .await
            .expect("get")
            .expect("history stays visible");
        assert_eq!(phase, Phase::Cancelled);
    }
    for (plan, user) in [
        (old_together, &chi),
        (old_together, &admin),
        (linked_surprise, &binh),
        (single_surprise, &binh),
        (single_surprise, &admin),
        (new_together, &an),
        (new_together, &admin),
    ] {
        assert_eq!(get.execute(plan, user.id, at).await.expect("get"), None);
    }
    let (plan, phase) = get
        .execute(single_surprise, an.id, at)
        .await
        .expect("get")
        .expect("visible");
    assert_eq!(phase, Phase::Upcoming);
    assert_eq!(plan.couple_id, None);
    assert_eq!(plan.my_gift_budget_vnd, Some(300_000));
}

// ---------------------------------------------------------- partner facts

#[sqlx::test]
async fn partner_facts_are_read_from_the_givers_own_notes(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    let chi = register(&app, "chi@example.com").await;
    app.link(&an.token, &binh.token).await;

    // Bình writes about An: none of it is An's.
    post(
        &app,
        &binh,
        "/api/v1/partner-notes",
        json!({ "body": "An thích nến thơm" }),
    )
    .await;
    let set = |user: &User, day: u32, month: u32| {
        app.put("/api/v1/partner-notes/birthday")
            .bearer(&user.token)
            .json(&json!({ "day": day, "month": month }))
            .send()
    };
    let res = set(&binh, 29, 11).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);

    let facts = &app.state.partner_notes.get_facts;
    let none = PartnerFacts {
        birthday: None,
        has_notes: false,
    };
    assert_eq!(facts.execute(an.id).await.expect("facts"), none);
    assert_eq!(facts.execute(chi.id).await.expect("facts"), none);
    assert_eq!(
        facts.execute(binh.id).await.expect("facts"),
        PartnerFacts {
            birthday: Some((29, 11)),
            has_notes: true,
        }
    );

    post(
        &app,
        &an,
        "/api/v1/partner-notes",
        json!({ "body": "Bình thích đồ ngọt" }),
    )
    .await;
    let res = set(&an, 8, 3).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(
        facts.execute(an.id).await.expect("facts"),
        PartnerFacts {
            birthday: Some((8, 3)),
            has_notes: true,
        }
    );
    assert_eq!(facts.execute(chi.id).await.expect("facts"), none);
}
