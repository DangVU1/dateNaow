//! Privacy sweep over the whole API (plan 2 Task 10, P23, Review Focus 1;
//! probe data for date plans, plan 3 Task 11, Review Focus 1 and 2; for
//! gifts, plan 4 Task 8, P63, Review Focus 1-3).
//!
//! The list of endpoints is read from `/api/v1/openapi.json` at run time, so
//! endpoints added by later plans are swept automatically. Bình (An's linked
//! partner) and Chi (an admin outside the couple) call every `GET`, and every
//! `POST`/`PUT`/`PATCH`/`DELETE` that takes a path parameter, and must never
//! see or change An's notes, partner birthday, wishes, gender, surprise date
//! plan (its time, budgets, partner area and confirmed place: Bình gets 404
//! for it, like for any unknown id), her gift budgets, her location, nor her
//! private nickname for Bình (plan 3 Task 10), nor her gift occasion budget
//! (plan 4 Task 6). The gift routes take the occasion key in the body, so
//! they are swept with An's surprise plan key there (`BODY_KEYED_ROUTES`).
//!
//! `setup_with_gifts` adds a gift An was suggested from a wish of Bình and
//! then chose. There An is swept too: as the giver she never receives the
//! wish's text or id. Bình, the recipient, never learns that a gift was
//! suggested or chosen, and neither he nor Chi sees a budget or the wish
//! probe (except Bình in his own wish list). `POST /cat/next` is checked at
//! instants when the cat really speaks.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use axum::http::StatusCode;
use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::gifts::domain::services::cat_timing::{appearance_windows, window_moment};
use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::shared::actor::Role;
use datenaow::shared::clock::Clock;

use crate::common::{Part, TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const NOTE: &str = "CANARYNOTE thích nến thơm";
const WISH: &str = "CANARYWISH rất muốn son 300k";
const AN_GENDER: &str = "prefer_not_to_say";
const BIRTH_YEAR: i64 = 1987;

/// An's surprise plan (created while linked to Bình). An "odd" time and
/// budgets made of one repeated digit, so any trace of them is easy to spot.
/// Not a holiday (plan 4 Task 6): `GET /api/v1/gifts/occasions` lists every
/// holiday's date to Bình and Chi legitimately.
const SURPRISE_STARTS_AT: &str = "2027-03-27T12:34:00Z";
const SURPRISE_OUTING_VND: i64 = 3_333_333;
const SURPRISE_GIFT_VND: i64 = 4_444_444;
/// Not probed as text: `GET /api/v1/areas` lists it legitimately. The
/// structural check on `partner_area` covers it instead.
const SURPRISE_PARTNER_AREA: &str = "Quận 12";
const SURPRISE_PLACE: &str = "CANARYSURPRISE";

/// An's together plan, on another day than the surprise plan. Bình may see
/// the plan itself, but never An's gift budget or location for it.
const TOGETHER_STARTS_AT: &str = "2027-01-20T11:00:00Z";
const TOGETHER_OUTING_VND: i64 = 500_000;
const TOGETHER_GIFT_VND: i64 = 5_555_555;
/// Already two decimals, so stored as given (P33). No place of this file's
/// test data is near it.
const AN_LOCATION: (f64, f64) = (10.91, 106.43);
/// The same coordinates as text, for the string check of `structural_leaks`.
const AN_LOCATION_TEXT: [&str; 2] = ["10.91", "106.43"];

/// An's private nickname for Bình.
const NICKNAME: &str = "CANARYNICK";

/// An's gift budget for White Valentine (plan 4 Tasks 6 and 8), a day
/// without a plan, so it is stored as her occasion budget.
const AN_OCCASION_BUDGET_VND: i64 = 6_666_666;
const WHITE_VALENTINE_KEY: &str = "white_valentine-2027-03-14";

/// An's gift budget for the together plan once she sets it through the cat
/// (`PUT /api/v1/gifts/budget`, `setup_with_gifts`); it replaces
/// `TOGETHER_GIFT_VND`.
const CAT_PLAN_GIFT_VND: i64 = 7_777_777;

/// Bình's wish in `setup_with_gifts`: An is suggested a gift made from it.
/// The first word is unknown to the dictionary.
const GIFT_WISH: &str = "CANARYGIFTWISH rất muốn son 300k";

/// An's gift budgets: no `my_gift_budget_vnd` (plan) or `my_budget_vnd`
/// (occasion) seen by Bình or Chi may hold one of them.
const AN_GIFT_BUDGETS: [i64; 4] = [
    SURPRISE_GIFT_VND,
    TOGETHER_GIFT_VND,
    AN_OCCASION_BUDGET_VND,
    CAT_PLAN_GIFT_VND,
];

/// Substrings that must never appear in a response to Bình or Chi
/// (compared case-insensitively). The id of An's surprise plan is checked
/// too (`assert_no_leak`), and An's coordinates by `structural_leaks`.
const FORBIDDEN_TEXT: [&str; 13] = [
    "canarynote",
    "canarywish",
    AN_GENDER,
    "1987-11-29",
    "29/11/1987",
    "canarysurprise",
    "canarynick",
    "3333333",
    "4444444",
    "5555555",
    "6666666",
    "7777777",
    "2027-03-27",
];

/// Write routes (`POST`/`PUT`/`PATCH`/`DELETE`) with a path parameter that
/// act on admin data (the keyword dictionary, the place catalogue, the gift
/// idea catalogue), not on any user's data. They are still called with An's
/// ids, but the expected answer differs: the admin guard rejects Bình with
/// 403 before any lookup, and Chi (an admin) gets 404 because no keyword,
/// unrecognised phrase, place or gift idea has that id. Listed explicitly so
/// a new admin route is a conscious decision, not a silent skip.
const ADMIN_ROUTES: [(&str, &str); 11] = [
    ("PATCH", "/api/v1/admin/keywords/{id}"),
    ("DELETE", "/api/v1/admin/keywords/{id}"),
    ("DELETE", "/api/v1/admin/unrecognized-keywords/{id}"),
    ("PATCH", "/api/v1/admin/places/{id}"),
    ("POST", "/api/v1/admin/places/{id}/hide"),
    ("POST", "/api/v1/admin/places/{id}/unhide"),
    ("PUT", "/api/v1/admin/places/{id}/photo"),
    ("DELETE", "/api/v1/admin/places/{id}/photo"),
    // Plan 4 Task 3.
    ("PATCH", "/api/v1/admin/gift-ideas/{id}"),
    ("POST", "/api/v1/admin/gift-ideas/{id}/hide"),
    ("POST", "/api/v1/admin/gift-ideas/{id}/unhide"),
];

/// Write routes without a path parameter whose body names an occasion key
/// (plan 4 Task 6, P59: keys travel in bodies only). The write sweep skips
/// routes without a path parameter, so these are swept apart, with An's
/// surprise plan key in the body (`partner_and_admin_cannot_use_the_
/// surprise_plan_key_on_gift_routes`). `body_keyed_routes_match_openapi`
/// keeps the list in step with the API.
const BODY_KEYED_ROUTES: [(&str, &str); 4] = [
    ("PUT", "/api/v1/gifts/budget"),
    ("POST", "/api/v1/gifts/suggestion"),
    ("POST", "/api/v1/gifts/answer"),
    // Plan 4 Task 7: the plan id of the plan page's cat.
    ("POST", "/api/v1/cat/next"),
];

/// A 1x1-PNG-shaped photo for `PUT /api/v1/admin/places/{id}/photo`: the
/// PNG signature is all the server checks.
const SWEEP_PHOTO: [u8; 16] = [
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, b'I', b'H', b'D', b'R',
];

/// The body of a write request in the sweep.
enum WriteBody {
    Empty,
    Json(Value),
    /// One valid `photo` part (multipart/form-data).
    Photo,
}

/// A valid body per `POST`/`PUT`/`PATCH` route with a path parameter, so a
/// 404 comes from the ownership check and not from validation. A write route
/// with a path parameter that is missing here fails the sweep: add a body
/// for it. `card` is a real place card of An and Bình's together plan
/// (`together_pick`), sent along with the ids of An's private data.
fn write_body(method: &str, path: &str, card: &str) -> Option<WriteBody> {
    let body = match (method, path) {
        ("PATCH", "/api/v1/partner-notes/{id}") => json!({ "body": "Bình sửa thử ghi chú" }),
        ("PATCH", "/api/v1/wishes/{id}") => json!({ "body": "Bình sửa thử mong muốn" }),
        ("PATCH", "/api/v1/admin/keywords/{id}") => {
            json!({ "kind": "stopword", "phrase": "zzq quét" })
        }
        // `accept: false` only removes a question, and the path is not a
        // question kind anyway.
        ("POST", "/api/v1/note-prompts/{kind}/answer") => json!({ "accept": false }),
        ("PATCH", "/api/v1/admin/places/{id}") => json!({
            "name": "Quán quét thử",
            "address": "1 Pasteur",
            "district": "Quận 1",
            "lat": 10.7725,
            "lng": 106.698,
            "price_min_vnd": 50000,
            "price_max_vnd": 120000,
            "rating": 4.3,
            "category": "cafe",
            "tags": [],
            "opening_hours": []
        }),
        ("POST", "/api/v1/admin/places/{id}/hide" | "/api/v1/admin/places/{id}/unhide") => {
            return Some(WriteBody::Empty);
        }
        ("PUT", "/api/v1/admin/places/{id}/photo") => return Some(WriteBody::Photo),
        ("PATCH", "/api/v1/admin/gift-ideas/{id}") => json!({
            "name": "Quà quét thử",
            "gift_type": "Nến thơm",
            "price_min_vnd": 100000,
            "price_max_vnd": 200000,
            "tags": [],
            "occasions": []
        }),
        ("POST", "/api/v1/admin/gift-ideas/{id}/hide" | "/api/v1/admin/gift-ideas/{id}/unhide") => {
            return Some(WriteBody::Empty);
        }
        // The `TestApp` clock starts at 2026-11-25: a time after it and
        // within a year.
        ("PATCH", "/api/v1/date-plans/{id}") => json!({
            "starts_at": "2026-12-20T12:00:00Z",
            "outing_budget_vnd": 600000,
            "partner_area": "Quận 1"
        }),
        ("PUT", "/api/v1/date-plans/{id}/my-gift-budget") => json!({ "amount_vnd": 1000 }),
        ("PUT", "/api/v1/date-plans/{id}/my-location") => json!({ "area": "Quận 1" }),
        ("POST", "/api/v1/date-plans/{id}/items") => json!({ "quick_code": "too_far" }),
        ("POST", "/api/v1/date-plans/{id}/picks") => json!({ "item_id": card }),
        ("POST", "/api/v1/date-plans/{id}/picks/{pick_id}/respond") => json!({ "accept": true }),
        ("POST", "/api/v1/date-plans/{id}/confirm") => json!({
            "custom_name": "Quán quét thử",
            "custom_address": "1 Pasteur"
        }),
        _ => return None,
    };
    Some(WriteBody::Json(body))
}

struct User {
    id: Uuid,
    token: String,
}

/// Who calls in a sweep.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Caller {
    /// Bình: An's linked partner, not an admin.
    Partner,
    /// Chi: an admin outside the couple.
    Admin,
    /// An herself, who gives a gift made from Bình's wish.
    Giver,
}

/// The kind of data whose id is substituted into `{id}`: An's, or the wish
/// of Bình in `setup_with_gifts`. The expected answer of a route depends on
/// it: Bình may see An's together plan, but nothing else of hers.
#[derive(Clone, Copy, PartialEq, Eq)]
enum IdKind {
    Note,
    Wish,
    SurprisePlan,
    TogetherPlan,
    PartnerWish,
}

/// The data set of the sweep: An and Bình linked, Chi an admin alone.
struct Fixture {
    app: TestApp,
    pool: PgPool,
    an: User,
    binh: User,
    chi: User,
    an_note: String,
    an_wish: String,
    /// An's surprise plan: only An may ever see it (P31).
    surprise_plan: String,
    /// An's together plan: Bình may see it, not An's gift budget or
    /// location for it.
    together_plan: String,
    /// Substituted for `{pick_id}`, never an id of An's data (plan 3 Task 7).
    /// A random id until `together_pick` puts a real pending pick here.
    pick_id: String,
    /// A place card id for `POST .../picks` bodies; random until
    /// `together_pick`.
    card_id: String,
    /// Bình's wish `GIFT_WISH`, only in `setup_with_gifts`.
    binh_wish: Option<String>,
}

impl Fixture {
    /// The ids substituted into `{id}` of every `GET`.
    fn get_ids(&self) -> Vec<(IdKind, String)> {
        let mut ids = vec![
            (IdKind::Note, self.an_note.clone()),
            (IdKind::Wish, self.an_wish.clone()),
            (IdKind::SurprisePlan, self.surprise_plan.clone()),
            (IdKind::TogetherPlan, self.together_plan.clone()),
        ];
        ids.extend(
            self.binh_wish
                .iter()
                .map(|id| (IdKind::PartnerWish, id.clone())),
        );
        ids
    }

    /// The ids substituted into `{id}` of every write. Never the together
    /// plan nor Bình's own wish: he may legitimately write to them.
    fn write_ids(&self) -> Vec<(IdKind, String)> {
        self.get_ids()
            .into_iter()
            .filter(|(kind, _)| !matches!(kind, IdKind::TogetherPlan | IdKind::PartnerWish))
            .collect()
    }

    /// Bình's wish id: `setup_with_gifts` only.
    fn binh_wish(&self) -> &str {
        self.binh_wish.as_deref().expect("setup_with_gifts")
    }

    /// Moves the clock and signs everyone in again at that instant: access
    /// tokens last 15 minutes. The admin guard reads Chi's role from the
    /// database, not from the token.
    fn move_clock(&mut self, at: DateTime<Utc>) {
        self.app.clock.set(at);
        for user in [&mut self.an, &mut self.binh, &mut self.chi] {
            user.token = self
                .app
                .state
                .jwt
                .issue(user.id, Role::User, self.app.clock.now())
                .expect("issue token");
        }
    }

    fn caller(&self, caller: Caller) -> (&'static str, &User) {
        match caller {
            Caller::Partner => ("Bình", &self.binh),
            Caller::Admin => ("Chi", &self.chi),
            Caller::Giver => ("An", &self.an),
        }
    }
}

async fn register(app: &TestApp, email: &str) -> User {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    User {
        id: res.body["user"]["id"]
            .as_str()
            .expect("user id is a string")
            .parse()
            .expect("user id is a UUID"),
        token: res.body["access_token"]
            .as_str()
            .expect("access_token is a string")
            .to_owned(),
    }
}

fn id_of(res: &TestResponse) -> String {
    res.body["id"]
        .as_str()
        .unwrap_or_else(|| panic!("no id: {}", res.text))
        .to_owned()
}

async fn setup(pool: PgPool) -> Fixture {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    let chi = register(&app, "chi@example.com").await;

    // The admin guard re-reads the role from the database on every request,
    // so Chi's token works as an admin token without signing in again.
    let changed = PgUserRepository::new(pool.clone())
        .set_role(
            &Email::parse("chi@example.com").expect("valid email"),
            Role::Admin,
        )
        .await
        .expect("set_role runs");
    assert!(changed);

    let gender = app
        .patch("/api/v1/me")
        .bearer(&an.token)
        .json(&json!({ "gender": AN_GENDER }))
        .send()
        .await;
    assert_eq!(gender.status, StatusCode::OK, "{}", gender.text);

    app.link(&an.token, &binh.token).await;

    let note = app
        .post("/api/v1/partner-notes")
        .bearer(&an.token)
        .json(&json!({ "body": NOTE }))
        .send()
        .await;
    assert_eq!(note.status, StatusCode::CREATED, "{}", note.text);
    let birthday = app
        .put("/api/v1/partner-notes/birthday")
        .bearer(&an.token)
        .json(&json!({ "day": 29, "month": 11, "year": BIRTH_YEAR }))
        .send()
        .await;
    assert!(birthday.status.is_success(), "{}", birthday.text);
    let wish = app
        .post("/api/v1/wishes")
        .bearer(&an.token)
        .json(&json!({ "body": WISH }))
        .send()
        .await;
    assert_eq!(wish.status, StatusCode::CREATED, "{}", wish.text);

    // Created while linked: only An may ever see it (P31).
    let surprise = app
        .post("/api/v1/date-plans")
        .bearer(&an.token)
        .json(&json!({
            "mode": "surprise",
            "starts_at": SURPRISE_STARTS_AT,
            "outing_budget_vnd": SURPRISE_OUTING_VND,
            "partner_area": SURPRISE_PARTNER_AREA
        }))
        .send()
        .await;
    assert_eq!(surprise.status, StatusCode::CREATED, "{}", surprise.text);
    let surprise_plan = id_of(&surprise);
    put_gift_budget(&app, &an, &surprise_plan, SURPRISE_GIFT_VND).await;
    let confirm = app
        .post(&format!("/api/v1/date-plans/{surprise_plan}/confirm"))
        .bearer(&an.token)
        .json(&json!({
            "custom_name": SURPRISE_PLACE,
            "custom_address": "1 Pasteur"
        }))
        .send()
        .await;
    assert_eq!(confirm.status, StatusCode::OK, "{}", confirm.text);

    let together = app
        .post("/api/v1/date-plans")
        .bearer(&an.token)
        .json(&json!({
            "mode": "together",
            "starts_at": TOGETHER_STARTS_AT,
            "outing_budget_vnd": TOGETHER_OUTING_VND
        }))
        .send()
        .await;
    assert_eq!(together.status, StatusCode::CREATED, "{}", together.text);
    let together_plan = id_of(&together);
    put_gift_budget(&app, &an, &together_plan, TOGETHER_GIFT_VND).await;
    let location = app
        .put(&format!("/api/v1/date-plans/{together_plan}/my-location"))
        .bearer(&an.token)
        .json(&json!({ "lat": AN_LOCATION.0, "lng": AN_LOCATION.1 }))
        .send()
        .await;
    assert_eq!(location.status, StatusCode::NO_CONTENT, "{}", location.text);

    let nickname = app
        .put("/api/v1/couple/partner-nickname")
        .bearer(&an.token)
        .json(&json!({ "nickname": NICKNAME }))
        .send()
        .await;
    assert_eq!(nickname.status, StatusCode::OK, "{}", nickname.text);
    assert_eq!(
        nickname.body["partner_nickname"], NICKNAME,
        "{}",
        nickname.text
    );

    put_occasion_budget(&app, &an, WHITE_VALENTINE_KEY, AN_OCCASION_BUDGET_VND).await;

    let fixture = Fixture {
        app,
        pool,
        an,
        binh,
        chi,
        an_note: id_of(&note),
        an_wish: id_of(&wish),
        surprise_plan,
        together_plan,
        pick_id: Uuid::new_v4().to_string(),
        card_id: Uuid::new_v4().to_string(),
        binh_wish: None,
    };
    assert_canaries_exist(&fixture).await;
    fixture
}

async fn put_gift_budget(app: &TestApp, owner: &User, plan: &str, amount_vnd: i64) {
    let res = app
        .put(&format!("/api/v1/date-plans/{plan}/my-gift-budget"))
        .bearer(&owner.token)
        .json(&json!({ "amount_vnd": amount_vnd }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["amount_vnd"], amount_vnd, "{}", res.text);
}

/// Sets `owner`'s gift budget for the occasion `key`, the way the cat does;
/// `None` clears it.
async fn put_occasion_budget(
    app: &TestApp,
    owner: &User,
    key: &str,
    amount_vnd: impl Into<Option<i64>>,
) {
    let amount_vnd = json!(amount_vnd.into());
    let res = app
        .put("/api/v1/gifts/budget")
        .bearer(&owner.token)
        .json(&json!({ "occasion": key, "amount_vnd": amount_vnd }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["amount_vnd"], amount_vnd, "{}", res.text);
}

/// The canaries really exist: An sees all of them, so their absence
/// elsewhere means something.
async fn assert_canaries_exist(f: &Fixture) {
    let own = an_private_data(f).await;
    let own_text = own.to_string().to_lowercase();
    for canary in [
        "canarynote",
        "canarywish",
        AN_GENDER,
        "canarysurprise",
        "canarynick",
    ] {
        assert!(own_text.contains(canary), "An must see {canary}: {own}");
    }
    assert_eq!(own["notes"]["birthday"]["year"], BIRTH_YEAR, "{own}");
    assert_eq!(own["couple"]["partner_nickname"], NICKNAME, "{own}");
    assert_eq!(
        occasion_budget(&own["occasions"], WHITE_VALENTINE_KEY),
        AN_OCCASION_BUDGET_VND,
        "{own}"
    );

    let surprise = &own["surprise"];
    assert_eq!(surprise["mode"], "surprise", "{own}");
    assert_eq!(surprise["starts_at"], SURPRISE_STARTS_AT, "{own}");
    assert_eq!(surprise["outing_budget_vnd"], SURPRISE_OUTING_VND, "{own}");
    assert_eq!(surprise["my_gift_budget_vnd"], SURPRISE_GIFT_VND, "{own}");
    assert_eq!(surprise["partner_area"], SURPRISE_PARTNER_AREA, "{own}");
    let confirmed = surprise["confirmed_item_id"]
        .as_str()
        .unwrap_or_else(|| panic!("no confirmed place: {own}"));
    let confirmed_line = surprise["items"]
        .as_array()
        .expect("items is an array")
        .iter()
        .find(|item| item["id"] == confirmed)
        .unwrap_or_else(|| panic!("no confirmed line: {own}"));
    assert_eq!(confirmed_line["custom"]["name"], SURPRISE_PLACE, "{own}");

    let together = &own["together"];
    assert_eq!(together["mode"], "together", "{own}");
    assert_eq!(together["starts_at"], TOGETHER_STARTS_AT, "{own}");
    assert_eq!(together["my_gift_budget_vnd"], TOGETHER_GIFT_VND, "{own}");
    assert_eq!(together["partner_label"], NICKNAME, "{own}");
    // No API returns a location, not even to its owner: she only sees that
    // it is set. The stored row is read from the database instead.
    assert_eq!(together["my_location_set"], true, "{own}");
    let locations = own["together_locations"]
        .as_array()
        .expect("locations is an array");
    assert_eq!(locations.len(), 1, "{own}");
    let lat = locations[0]["lat"].as_f64().expect("lat is a number");
    let lng = locations[0]["lng"].as_f64().expect("lng is a number");
    assert!(
        (lat - AN_LOCATION.0).abs() < 1e-9 && (lng - AN_LOCATION.1).abs() < 1e-9,
        "An's location is stored as given: {own}"
    );
    assert_eq!(locations[0]["source"], "gps", "{own}");

    let plans = own["plans"].to_string();
    for id in [&f.surprise_plan, &f.together_plan] {
        assert!(plans.contains(id.as_str()), "An lists {id}: {own}");
    }
}

/// `my_budget_vnd` of the occasion `key` in a `GET /gifts/occasions` body.
fn occasion_budget<'a>(occasions: &'a Value, key: &str) -> &'a Value {
    let item = occasions["items"]
        .as_array()
        .expect("occasion items")
        .iter()
        .find(|item| item["key"] == key)
        .unwrap_or_else(|| panic!("no {key}: {occasions}"));
    &item["my_budget_vnd"]
}

/// Everything An can read about her own private data, plus the stored
/// locations of her together plan (no API returns them, P33).
async fn an_private_data(f: &Fixture) -> Value {
    let mut all = serde_json::Map::new();
    let surprise = format!("/api/v1/date-plans/{}", f.surprise_plan);
    let together = format!("/api/v1/date-plans/{}", f.together_plan);
    for (key, path) in [
        ("me", "/api/v1/me"),
        ("couple", "/api/v1/couple"),
        ("notes", "/api/v1/partner-notes"),
        ("wishes", "/api/v1/wishes"),
        ("plans", "/api/v1/date-plans"),
        ("surprise", surprise.as_str()),
        ("together", together.as_str()),
        ("occasions", "/api/v1/gifts/occasions"),
    ] {
        let res = f.app.get(path).bearer(&f.an.token).send().await;
        assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.text);
        all.insert(key.to_owned(), res.body);
    }
    let together_id = Uuid::parse_str(&f.together_plan).expect("plan id is a UUID");
    let rows: Vec<(f64, f64, String)> = sqlx::query_as(
        "SELECT lat, lng, source FROM date_plan_locations WHERE plan_id = $1 ORDER BY user_id",
    )
    .bind(together_id)
    .fetch_all(&f.pool)
    .await
    .expect("read locations");
    let rows = rows
        .into_iter()
        .map(|(lat, lng, source)| json!({ "lat": lat, "lng": lng, "source": source }))
        .collect();
    all.insert("together_locations".to_owned(), Value::Array(rows));
    Value::Object(all)
}

/// Every `(METHOD, path)` operation in the served OpenAPI document.
async fn operations(app: &TestApp) -> Vec<(String, String)> {
    let res = app.get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let paths = res.body["paths"]
        .as_object()
        .unwrap_or_else(|| panic!("no paths in OpenAPI: {}", res.text));
    let mut ops = Vec::new();
    for (path, item) in paths {
        let item = item.as_object().expect("path item is an object");
        for method in ["get", "post", "put", "patch", "delete"] {
            if item.contains_key(method) {
                ops.push((method.to_uppercase(), path.clone()));
            }
        }
    }
    ops
}

/// The date plan WebSocket (plan 3 Task 9) is documented in OpenAPI but
/// is not a REST `GET`: it answers 403 without the app's `Origin` and
/// carries no data. Its permissions are tested in `date_plan_ws.rs`
/// (`4404` for the partner on a surprise plan and for strangers).
fn is_websocket(template: &str) -> bool {
    template.ends_with("/ws")
}

fn has_path_param(path: &str) -> bool {
    path.contains('{')
}

/// Replaces `{pick_id}` in `template` with `pick_id` and every other
/// `{param}` with `id`.
fn fill(template: &str, id: &str, pick_id: &str) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        let end = rest[start..]
            .find('}')
            .map(|e| start + e)
            .unwrap_or_else(|| panic!("unbalanced braces in {template}"));
        out.push_str(&rest[..start]);
        out.push_str(if &rest[start..=end] == "{pick_id}" {
            pick_id
        } else {
            id
        });
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

/// The concrete paths to call for a template, each with the kind of id
/// substituted: the template itself (`None`) when it has no path parameter,
/// otherwise one per id of An's data (`{pick_id}`: `pick_id`).
fn concrete_paths(
    template: &str,
    ids: &[(IdKind, String)],
    pick_id: &str,
) -> Vec<(Option<IdKind>, String)> {
    if has_path_param(template) {
        ids.iter()
            .map(|(kind, id)| (Some(*kind), fill(template, id, pick_id)))
            .collect()
    } else {
        vec![(None, template.to_owned())]
    }
}

/// True for a number that is (about) one of An's coordinates. The
/// tolerance (0.06 degrees, about 6.6 km) also catches an unrounded value,
/// a coarser rounding (10.9, 106.4) and the midpoint of
/// `partner_suggestions_reveal_nothing_of_an` (about 10.885, 106.49). No
/// number any sweep test legitimately returns to Bình or Chi is that close:
/// their own locations and the places' coordinates are never returned to
/// them, and the place of that test sits more than 0.06 away anyway.
fn is_an_coordinate(number: f64) -> bool {
    [AN_LOCATION.0, AN_LOCATION.1]
        .iter()
        .any(|c| (number - c).abs() < 0.06)
}

/// Walks `value` and collects every privacy violation found in it.
///
/// An's coordinates are looked for here, not as raw text in
/// `assert_no_leak`: a timestamp with fractional seconds (a chat line's
/// `created_at`, say `…T09:10:10.912345Z`) can contain `10.91` by chance,
/// which would make a text search flaky. So a number close to one of An's
/// coordinates is a leak, and so is a string containing one of them unless
/// the whole string is an RFC 3339 timestamp.
fn structural_leaks(value: &Value, pointer: &str, leaks: &mut Vec<String>) {
    match value {
        Value::Number(number) => {
            if number.as_f64().is_some_and(is_an_coordinate) {
                leaks.push(format!("{pointer} = {number}"));
            }
        }
        Value::String(text) => {
            let has_coordinate = AN_LOCATION_TEXT.iter().any(|c| text.contains(c));
            if has_coordinate && DateTime::parse_from_rfc3339(text).is_err() {
                leaks.push(format!("{pointer} = {text}"));
            }
        }
        Value::Object(map) => {
            for (key, child) in map {
                let here = format!("{pointer}/{key}");
                // `as_f64` also matches integers, so 1987 and 1987.0 are caught.
                let is_birth_year = child.as_f64() == Some(BIRTH_YEAR as f64)
                    || child.as_str() == Some(&BIRTH_YEAR.to_string());
                if key == "year" && is_birth_year {
                    leaks.push(format!("{here} = {child}"));
                }
                // Bình and Chi have no gender and set no birthday, so no
                // exemption is needed, not even for their own `GET /me`:
                // any non-null `gender` or `birthday` is someone else's.
                // Neither has a surprise plan either, so any non-null
                // `partner_area` is An's.
                if (key == "gender" || key == "birthday" || key == "partner_area")
                    && !child.is_null()
                {
                    leaks.push(format!("{here} = {child}"));
                }
                if (key == "my_gift_budget_vnd" || key == "my_budget_vnd")
                    && child.as_i64().is_some_and(|v| AN_GIFT_BUDGETS.contains(&v))
                {
                    leaks.push(format!("{here} = {child}"));
                }
                structural_leaks(child, &here, leaks);
            }
        }
        Value::Array(items) => {
            for (i, child) in items.iter().enumerate() {
                structural_leaks(child, &format!("{pointer}/{i}"), leaks);
            }
        }
        Value::Null | Value::Bool(_) => {}
    }
}

/// Checks a response to Bình or Chi: none of `FORBIDDEN_TEXT`, not the id
/// of An's surprise plan, and no structural leak. `request` names the call
/// in failure messages, for example `GET /api/v1/me`.
fn assert_no_leak(who: &str, request: &str, res: &TestResponse, surprise_plan: &str) {
    let text = res.text.to_lowercase();
    let surprise_plan = surprise_plan.to_lowercase();
    for needle in FORBIDDEN_TEXT.into_iter().chain([surprise_plan.as_str()]) {
        assert!(
            !text.contains(needle),
            "{who} {request} leaks `{needle}`: {}",
            res.text
        );
    }
    // A body that is not JSON is never walked by `structural_leaks`, so
    // An's coordinates are searched for as raw text there. Such bodies are
    // not the API's JSON answers and carry no RFC 3339 timestamps in
    // practice, so the text search cannot be fooled by fractional seconds.
    if res.body.is_null() && !res.text.is_empty() {
        for needle in AN_LOCATION_TEXT {
            assert!(
                !res.text.contains(needle),
                "{who} {request} leaks `{needle}`: {}",
                res.text
            );
        }
    }
    let mut leaks = Vec::new();
    structural_leaks(&res.body, "", &mut leaks);
    assert!(
        leaks.is_empty(),
        "{who} {request} leaks {leaks:?}: {}",
        res.text
    );
}

/// The answer a `GET` must give.
#[derive(Clone, Copy)]
enum Expected {
    /// Any 2xx.
    Success,
    Status(StatusCode),
    /// A status and its `error.code`.
    Error(StatusCode, &'static str),
}

/// The answer a `GET` must give, by caller, route and the kind of An's id
/// substituted into `{id}` (`None`: the route has no path parameter).
///
/// Admin routes reject a non-admin with 403. Every other `GET` must succeed
/// for every caller. A `GET` that legitimately answers something else (for
/// example 404 for a caller without a couple) gets an explicit arm here,
/// never a looser check.
fn expected_get_status(caller: Caller, template: &str, id: Option<IdKind>) -> Expected {
    use IdKind::{Note, PartnerWish, SurprisePlan, TogetherPlan, Wish};
    const PLAN: &str = "/api/v1/date-plans/{id}";
    const SUGGESTIONS: &str = "/api/v1/date-plans/{id}/suggestions";

    if caller != Caller::Admin && template.starts_with("/api/v1/admin/") {
        return Expected::Status(StatusCode::FORBIDDEN);
    }
    match (caller, template, id) {
        // Called with ids of An's data: no place or gift idea has them.
        (Caller::Admin, "/api/v1/admin/places/{id}" | "/api/v1/admin/gift-ideas/{id}", Some(_)) => {
            Expected::Status(StatusCode::NOT_FOUND)
        }
        // Bình sees An's together plan: he is in the couple.
        (Caller::Partner, PLAN, Some(TogetherPlan)) => Expected::Status(StatusCode::OK),
        // ...and may ask for its suggestions, but has shared no location.
        (Caller::Partner, SUGGESTIONS, Some(TogetherPlan)) => {
            Expected::Error(StatusCode::CONFLICT, "location_required")
        }
        // Nobody but An sees her surprise plan, as if it did not exist, and
        // no plan has a note or wish id (P31). The suggestions of a plan the
        // caller may not see are a 404 too, checked before the location
        // (`location_required`) and the rate limit.
        (Caller::Partner, PLAN | SUGGESTIONS, Some(Note | Wish | SurprisePlan | PartnerWish)) => {
            Expected::Status(StatusCode::NOT_FOUND)
        }
        // Chi is outside the couple: no plan of An is hers to see.
        (Caller::Admin, PLAN | SUGGESTIONS, Some(_)) => Expected::Status(StatusCode::NOT_FOUND),
        // An sees both of her plans; she shared a location for the together
        // plan only.
        (Caller::Giver, PLAN, Some(SurprisePlan | TogetherPlan))
        | (Caller::Giver, SUGGESTIONS, Some(TogetherPlan)) => Expected::Status(StatusCode::OK),
        (Caller::Giver, SUGGESTIONS, Some(SurprisePlan)) => {
            Expected::Error(StatusCode::CONFLICT, "location_required")
        }
        // Bình's wish id, like any other id that is not a plan's, finds
        // nothing.
        (Caller::Giver, PLAN | SUGGESTIONS, Some(Note | Wish | PartnerWish)) => {
            Expected::Status(StatusCode::NOT_FOUND)
        }
        _ => Expected::Success,
    }
}

fn assert_get_status(who: &str, path: &str, expected: Expected, res: &TestResponse) {
    match expected {
        Expected::Success => assert!(
            res.status.is_success(),
            "{who} GET {path}: {} {}",
            res.status,
            res.text
        ),
        Expected::Status(status) => {
            assert_eq!(res.status, status, "{who} GET {path}: {}", res.text);
        }
        Expected::Error(status, code) => {
            assert_eq!(res.status, status, "{who} GET {path}: {}", res.text);
            assert_eq!(
                res.body["error"]["code"], code,
                "{who} GET {path}: {}",
                res.text
            );
        }
    }
}

/// True for a paginated list body (`items`, `page`, `per_page`, `total`).
fn is_page(body: &Value) -> bool {
    body["items"].is_array()
        && body["page"].is_u64()
        && body["per_page"].is_u64()
        && body["total"].is_i64()
}

/// `sweep_gets_with` checking `assert_no_leak`: for Bình and Chi, who may
/// see none of An's private data.
async fn sweep_gets(f: &Fixture, caller: Caller) -> BTreeMap<String, Value> {
    let (who, _) = f.caller(caller);
    sweep_gets_with(f, caller, |request, res| {
        assert_no_leak(who, request, res, &f.surprise_plan);
    })
    .await
}

/// Calls every documented `GET` as `caller`, checks its status and passes
/// each response to `check` with the request (for example `GET /api/v1/me`).
/// A paginated list is read again page by page with `per_page=100` until
/// every item was seen, so the whole list is swept, not only page 1.
/// Returns the first response body of each called path.
///
/// Limits of the sweep:
/// - Only routes in `ApiDoc` are swept. A route missing from `ApiDoc` is
///   never called, so every endpoint must be added there (global
///   constraint of plan 2).
/// - Path parameters are filled with the ids of `Fixture::get_ids` only
///   (`{pick_id}` with the fixture's own `pick_id`). Putting an id of one
///   entity type into a route of another type only proves "not found".
///   A later plan must therefore add a canary of each new private entity
///   to the fixture and its id to `get_ids`.
/// - Only `page` and `per_page` are varied: a list's other filters keep
///   their defaults (`recipient_and_admin_never_see_gift_state_or_budgets`
///   reads the past date plans itself).
async fn sweep_gets_with(
    f: &Fixture,
    caller: Caller,
    check: impl Fn(&str, &TestResponse),
) -> BTreeMap<String, Value> {
    let (who, user) = f.caller(caller);
    let ids = f.get_ids();
    let mut seen = BTreeMap::new();
    for (method, template) in operations(&f.app).await {
        if method != "GET" || is_websocket(&template) {
            continue;
        }
        for (kind, path) in concrete_paths(&template, &ids, &f.pick_id) {
            let expected = expected_get_status(caller, &template, kind);
            let res = f.app.get(&path).bearer(&user.token).send().await;
            assert_get_status(who, &path, expected, &res);
            check(&format!("GET {path}"), &res);

            if res.status.is_success() && is_page(&res.body) {
                let total = res.body["total"].as_i64().expect("total is an integer");
                let mut read = 0;
                let mut page = 1;
                while read < total {
                    let paged = format!("{path}?per_page=100&page={page}");
                    let next = f.app.get(&paged).bearer(&user.token).send().await;
                    assert_get_status(who, &paged, expected, &next);
                    check(&format!("GET {paged}"), &next);
                    let items = next.body["items"].as_array().expect("items is an array");
                    assert!(
                        !items.is_empty(),
                        "{who} GET {paged}: empty page before total"
                    );
                    read += i64::try_from(items.len()).expect("page size fits i64");
                    page += 1;
                }
            }
            seen.insert(path, res.body);
        }
    }
    seen
}

#[sqlx::test]
async fn partner_cannot_see_private_data_through_any_get_endpoint(pool: PgPool) {
    let f = setup(pool).await;
    let seen = sweep_gets(&f, Caller::Partner).await;
    // Bình really is An's partner: the sweep ran as a linked user.
    assert_eq!(seen["/api/v1/couple"]["status"], "linked", "{seen:?}");
    // He sees the together plan (and so its probes were really swept), but
    // An's surprise plan is not in his list.
    let together = &seen[&format!("/api/v1/date-plans/{}", f.together_plan)];
    assert_eq!(together["mode"], "together", "{seen:?}");
    assert_eq!(together["partner_location_set"], true, "{seen:?}");
    let list = &seen["/api/v1/date-plans"];
    assert_eq!(list["total"], 1, "{seen:?}");
    assert_eq!(list["items"][0]["id"], f.together_plan.as_str(), "{seen:?}");
    assert!(!list.to_string().contains(&f.surprise_plan), "{seen:?}");
    assert_own_occasions_only(&seen);
}

/// Plan 4 Task 6: `GET /api/v1/gifts/occasions` answered the caller's own
/// calendar: holidays and the couple's anniversary (none here), never An's
/// birthday note of Bình nor any budget.
fn assert_own_occasions_only(seen: &BTreeMap<String, Value>) {
    let items = seen["/api/v1/gifts/occasions"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("no occasions: {seen:?}"));
    assert!(!items.is_empty(), "{seen:?}");
    for item in items {
        assert_eq!(item["kind"], "holiday", "{item}");
        assert_eq!(item["my_budget_vnd"], Value::Null, "{item}");
    }
}

#[sqlx::test]
async fn admin_cannot_see_private_data_through_any_get_endpoint(pool: PgPool) {
    let f = setup(pool).await;
    let seen = sweep_gets(&f, Caller::Admin).await;
    // Chi really is an admin (the admin lists answered 2xx), and An's single
    // canary phrase stays below the three-user threshold of the list.
    assert_eq!(
        seen["/api/v1/admin/unrecognized-keywords"]["items"],
        json!([]),
        "{seen:?}"
    );
    assert!(seen.contains_key("/api/v1/admin/keywords"), "{seen:?}");
    // Plan 4 Task 3: the gift idea catalogue and gift types were swept too.
    assert!(seen.contains_key("/api/v1/admin/gift-ideas"), "{seen:?}");
    assert!(seen.contains_key("/api/v1/admin/gift-types"), "{seen:?}");
    assert_eq!(seen["/api/v1/date-plans"]["total"], 0, "{seen:?}");
    assert_own_occasions_only(&seen);
}

/// Adds a place card and An's pending pick of it to An's together plan;
/// returns `(card id, pick id)`. Bình may see this plan, but the write sweep
/// only sends its card and pick ids along with the ids of An's private
/// data, so every call must still answer 404 and leave it as is.
async fn together_pick(f: &Fixture) -> (String, String) {
    let plan = &f.together_plan;
    let card = f
        .app
        .post(&format!("/api/v1/date-plans/{plan}/items"))
        .bearer(&f.an.token)
        .json(&json!({ "custom_name": "Quán của An", "custom_address": "1 Pasteur" }))
        .send()
        .await;
    assert_eq!(card.status, StatusCode::CREATED, "{}", card.text);
    let card = id_of(&card);
    let pick = f
        .app
        .post(&format!("/api/v1/date-plans/{plan}/picks"))
        .bearer(&f.an.token)
        .json(&json!({ "item_id": card }))
        .send()
        .await;
    assert_eq!(pick.status, StatusCode::CREATED, "{}", pick.text);
    let pick = id_of(&pick);
    (card, pick)
}

#[sqlx::test]
async fn partner_and_admin_cannot_modify_surprise_plan_by_id(pool: PgPool) {
    let mut f = setup(pool).await;
    let (card, pick) = together_pick(&f).await;
    f.card_id = card;
    f.pick_id = pick;
    // Covers the surprise plan (budgets, partner area, confirmed place),
    // the together plan (gift budget, location state, card and pick) and
    // the stored location.
    let before = an_private_data(&f).await;
    assert_eq!(
        before["together"]["pending_pick"]["id"],
        f.pick_id.as_str(),
        "{before}"
    );

    let mut user_data_routes = BTreeSet::new();
    let mut admin_routes = BTreeSet::new();
    let ids = f.write_ids();
    for (method, template) in operations(&f.app).await {
        if method == "GET" || !has_path_param(&template) {
            continue;
        }
        let admin_route = ADMIN_ROUTES.contains(&(method.as_str(), template.as_str()));
        assert!(
            admin_route || !template.starts_with("/api/v1/admin/"),
            "new admin route {method} {template}: decide how the sweep treats it \
             and add it to ADMIN_ROUTES"
        );
        let body = if method == "DELETE" {
            WriteBody::Empty
        } else {
            write_body(&method, &template, &f.card_id).unwrap_or_else(|| {
                panic!("no valid body for {method} {template}: add one to write_body()")
            })
        };
        if admin_route {
            admin_routes.insert(format!("{method} {template}"));
        } else {
            user_data_routes.insert(format!("{method} {template}"));
        }

        for (_, path) in concrete_paths(&template, &ids, &f.pick_id) {
            for (who, caller, expected) in [
                (
                    "Bình",
                    &f.binh,
                    if admin_route {
                        StatusCode::FORBIDDEN
                    } else {
                        StatusCode::NOT_FOUND
                    },
                ),
                ("Chi", &f.chi, StatusCode::NOT_FOUND),
            ] {
                let mut req = match method.as_str() {
                    "POST" => f.app.post(&path),
                    "PUT" => f.app.put(&path),
                    "PATCH" => f.app.patch(&path),
                    "DELETE" => f.app.delete(&path),
                    other => panic!("unexpected method {other}"),
                };
                req = req.bearer(&caller.token);
                req = match &body {
                    WriteBody::Empty => req,
                    WriteBody::Json(body) => req.json(body),
                    WriteBody::Photo => {
                        req.multipart(&[Part::photo("anh.png", "image/png", &SWEEP_PHOTO)])
                    }
                };
                let res = req.send().await;
                assert_eq!(res.status, expected, "{who} {method} {path}: {}", res.text);
                assert_no_leak(who, &format!("{method} {path}"), &res, &f.surprise_plan);
            }
        }
    }

    // The user-data routes known today are really swept.
    for route in [
        "PATCH /api/v1/partner-notes/{id}",
        "DELETE /api/v1/partner-notes/{id}",
        "PATCH /api/v1/wishes/{id}",
        "DELETE /api/v1/wishes/{id}",
        "POST /api/v1/note-prompts/{kind}/answer",
        "PATCH /api/v1/date-plans/{id}",
        "DELETE /api/v1/date-plans/{id}",
        "PUT /api/v1/date-plans/{id}/my-gift-budget",
        "PUT /api/v1/date-plans/{id}/my-location",
        "POST /api/v1/date-plans/{id}/items",
        "POST /api/v1/date-plans/{id}/picks",
        "POST /api/v1/date-plans/{id}/picks/{pick_id}/respond",
        "DELETE /api/v1/date-plans/{id}/picks/{pick_id}",
        "POST /api/v1/date-plans/{id}/confirm",
    ] {
        assert!(
            user_data_routes.contains(route),
            "{route} not swept: {user_data_routes:?}"
        );
    }
    // So is every listed admin route.
    for (method, template) in ADMIN_ROUTES {
        let route = format!("{method} {template}");
        assert!(
            admin_routes.contains(&route),
            "{route} not swept: {admin_routes:?}"
        );
    }

    // An's data is unchanged, the together plan included: its card and pick
    // were sent along, and the pick is still pending with no line added.
    let after = an_private_data(&f).await;
    assert_eq!(after, before, "An's data changed during the sweep");
    assert_eq!(after["together"]["pending_pick"]["id"], f.pick_id.as_str());
}

async fn put_partner_nickname(f: &Fixture, caller: &User, nickname: &str) -> TestResponse {
    f.app
        .put("/api/v1/couple/partner-nickname")
        .bearer(&caller.token)
        .json(&json!({ "nickname": nickname }))
        .send()
        .await
}

/// `PUT /api/v1/couple/partner-nickname` (plan 3 Task 10) has no path
/// parameter, so the write sweep above never calls it: it always acts on
/// the caller's own `couple_members` row. Chi, outside any couple, gets 404;
/// Bình's call changes only his own nickname. An's nickname for Bình (set
/// by the fixture) never reaches Bình or Chi, through any `GET` or on the
/// together plan.
#[sqlx::test]
async fn partner_nickname_is_written_and_read_by_its_author_only(pool: PgPool) {
    let f = setup(pool).await;

    let chi = put_partner_nickname(&f, &f.chi, "Chi đặt thử").await;
    assert_eq!(chi.status, StatusCode::NOT_FOUND, "{}", chi.text);
    assert_eq!(chi.body["error"]["code"], "not_found", "{}", chi.text);

    let binh = put_partner_nickname(&f, &f.binh, "Bình đặt thử").await;
    assert_eq!(binh.status, StatusCode::OK, "{}", binh.text);
    assert_eq!(
        binh.body["partner_nickname"], "Bình đặt thử",
        "{}",
        binh.text
    );
    assert!(
        !binh.text.to_lowercase().contains("canarynick"),
        "{}",
        binh.text
    );

    let an = f.app.get("/api/v1/couple").bearer(&f.an.token).send().await;
    assert_eq!(an.body["partner_nickname"], NICKNAME, "{}", an.text);

    let together = format!("/api/v1/date-plans/{}", f.together_plan);
    let an_view = f.app.get(&together).bearer(&f.an.token).send().await;
    assert_eq!(an_view.body["partner_label"], NICKNAME, "{}", an_view.text);
    let binh_view = f.app.get(&together).bearer(&f.binh.token).send().await;
    assert_eq!(binh_view.status, StatusCode::OK, "{}", binh_view.text);
    assert_eq!(
        binh_view.body["partner_label"], "Bình đặt thử",
        "{}",
        binh_view.text
    );

    for caller in [Caller::Partner, Caller::Admin] {
        let (who, _) = f.caller(caller);
        let seen = sweep_gets(&f, caller).await;
        for (path, body) in seen {
            let text = body.to_string().to_lowercase();
            assert!(!text.contains("canarynick"), "{who} GET {path}: {body}");
        }
    }
}

#[sqlx::test]
async fn sweep_covers_at_least_the_known_get_paths(pool: PgPool) {
    let app = TestApp::new(pool);
    let gets: BTreeSet<String> = operations(&app)
        .await
        .into_iter()
        .filter(|(method, _)| method == "GET")
        .map(|(_, path)| path)
        .collect();
    for path in [
        "/api/v1/health",
        "/api/v1/me",
        "/api/v1/couple",
        "/api/v1/partner-notes",
        "/api/v1/wishes",
        "/api/v1/note-prompts",
        "/api/v1/admin/keywords",
        "/api/v1/admin/unrecognized-keywords",
        // Plan 3.
        "/api/v1/places",
        "/api/v1/admin/places",
        "/api/v1/admin/places/{id}",
        "/api/v1/date-plans",
        "/api/v1/date-plans/{id}",
        "/api/v1/date-plans/{id}/suggestions",
        // Documented, but skipped by the sweep (`is_websocket`).
        "/api/v1/date-plans/{id}/ws",
        "/api/v1/areas",
        // Plan 4 Task 3.
        "/api/v1/admin/gift-ideas",
        "/api/v1/admin/gift-ideas/{id}",
        "/api/v1/admin/gift-types",
        // Plan 4 Task 6.
        "/api/v1/gifts/occasions",
    ] {
        assert!(gets.contains(path), "GET {path} not in OpenAPI: {gets:?}");
    }
}

/// `GET /api/v1/date-plans/{id}/suggestions` by plan and caller (plan 3
/// Task 6), with ids beyond the sweep's: an unknown id and a malformed one.
#[sqlx::test]
async fn suggestions_answer_by_plan_visibility(pool: PgPool) {
    let f = setup(pool).await;
    let suggestions = |id: &str| format!("/api/v1/date-plans/{id}/suggestions");

    // Bình sees the together plan but has shared no location.
    let res = f
        .app
        .get(&suggestions(&f.together_plan))
        .bearer(&f.binh.token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.text);
    assert_eq!(
        res.body["error"]["code"], "location_required",
        "{}",
        res.text
    );

    let unknown = Uuid::new_v4().to_string();
    for (who, caller, id) in [
        // An's surprise plan: as if it did not exist.
        ("Bình", &f.binh, f.surprise_plan.as_str()),
        // Chi is an admin outside the couple.
        ("Chi", &f.chi, f.together_plan.as_str()),
        ("Chi", &f.chi, f.surprise_plan.as_str()),
        ("Bình", &f.binh, unknown.as_str()),
        ("Bình", &f.binh, "not-a-uuid"),
    ] {
        let path = suggestions(id);
        let res = f.app.get(&path).bearer(&caller.token).send().await;
        assert_eq!(
            res.status,
            StatusCode::NOT_FOUND,
            "{who} GET {path}: {}",
            res.text
        );
        assert_no_leak(who, &format!("GET {path}"), &res, &f.surprise_plan);
    }
}

/// Where Bình says he is in `partner_suggestions_reveal_nothing_of_an`:
/// about 14 km from An's location, and about 7 km from the midpoint
/// (10.885, 106.49), inside the widened 10 km radius of spec §7.1.
const BINH_LOCATION: (f64, f64) = (10.86, 106.55);

/// The place Chi adds in `partner_suggestions_reveal_nothing_of_an`: about
/// 2.2 km south of Bình and about 8.2 km from the midpoint (inside the
/// widened 10 km radius). Its latitude and longitude are both more than
/// 0.06 from An's, so even if they were returned, `is_an_coordinate` would
/// not mistake them for hers.
const NEAR_BINH_PLACE: (f64, f64) = (10.84, 106.55);

/// The keys of a suggested place card, and nothing else. A copy of
/// `CARD_KEYS` in `date_plan_suggestions.rs` (test files share no
/// constants): no coordinates, score, distance or midpoint (P33).
const CARD_KEYS: [&str; 10] = [
    "address",
    "category",
    "district",
    "id",
    "name",
    "photo_url",
    "price_min_vnd",
    "price_max_vnd",
    "rating",
    "tags",
];

/// Collects every key, at any depth, that names a coordinate, a distance
/// or a midpoint.
fn location_keys(value: &Value, pointer: &str, found: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let here = format!("{pointer}/{key}");
                let lower = key.to_lowercase();
                if lower == "lat"
                    || lower == "lng"
                    || lower.starts_with("distance")
                    || lower.starts_with("midpoint")
                {
                    found.push(here.clone());
                }
                location_keys(child, &here, found);
            }
        }
        Value::Array(items) => {
            for (i, child) in items.iter().enumerate() {
                location_keys(child, &format!("{pointer}/{i}"), found);
            }
        }
        _ => {}
    }
}

/// A `200` from `/suggestions` (carried from plan 3 Task 6): Bình has shared
/// a location for An's together plan and gets a non-empty list. Ranked
/// around both locations, it must still reveal nothing of An: not her
/// coordinates, the midpoint or any distance, nor any other probe.
#[sqlx::test]
async fn partner_suggestions_reveal_nothing_of_an(pool: PgPool) {
    let f = setup(pool).await;
    let place = f
        .app
        .post("/api/v1/admin/places")
        .bearer(&f.chi.token)
        .json(&json!({
            "name": "Quán gần Bình",
            "address": "1 Đường Gần",
            "district": "Hóc Môn",
            "lat": NEAR_BINH_PLACE.0,
            "lng": NEAR_BINH_PLACE.1,
            "price_min_vnd": 50000,
            "price_max_vnd": 120000,
            "rating": 4.3,
            "category": "cafe",
            "tags": [],
            "opening_hours": []
        }))
        .send()
        .await;
    assert_eq!(place.status, StatusCode::CREATED, "{}", place.text);
    let place = id_of(&place);

    let location = f
        .app
        .put(&format!(
            "/api/v1/date-plans/{}/my-location",
            f.together_plan
        ))
        .bearer(&f.binh.token)
        .json(&json!({ "lat": BINH_LOCATION.0, "lng": BINH_LOCATION.1 }))
        .send()
        .await;
    assert_eq!(location.status, StatusCode::NO_CONTENT, "{}", location.text);

    let path = format!("/api/v1/date-plans/{}/suggestions", f.together_plan);
    let res = f.app.get(&path).bearer(&f.binh.token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let items = res.body["items"]
        .as_array()
        .unwrap_or_else(|| panic!("no items: {}", res.text));
    assert!(
        items.iter().any(|item| item["id"] == place.as_str()),
        "the place near Bình is suggested: {}",
        res.text
    );
    // Place cards only: no coordinates, distance or midpoint, which
    // `assert_no_leak` alone would not catch (the midpoint is not An's
    // location, and a distance is just a number).
    for item in items {
        let keys = item
            .as_object()
            .unwrap_or_else(|| panic!("an item is an object: {}", res.text));
        for key in keys.keys() {
            assert!(
                CARD_KEYS.contains(&key.as_str()),
                "unexpected key `{key}` in a suggestion: {}",
                res.text
            );
        }
    }
    let mut found = Vec::new();
    location_keys(&res.body, "", &mut found);
    assert!(
        found.is_empty(),
        "location keys {found:?} in the suggestions: {}",
        res.text
    );
    assert_no_leak("Bình", &format!("GET {path}"), &res, &f.surprise_plan);

    // His view of the plan, now with both locations set, shows only flags.
    let plan = format!("/api/v1/date-plans/{}", f.together_plan);
    let res = f.app.get(&plan).bearer(&f.binh.token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["my_location_set"], true, "{}", res.text);
    assert_eq!(res.body["partner_location_set"], true, "{}", res.text);
    assert_no_leak("Bình", &format!("GET {plan}"), &res, &f.surprise_plan);
}

/// Plan 4 Task 6: every write without a path parameter that names an
/// occasion in its body is in `BODY_KEYED_ROUTES`, and nothing else is.
#[sqlx::test]
async fn body_keyed_routes_match_openapi(pool: PgPool) {
    let app = TestApp::new(pool);
    let documented: BTreeSet<(String, String)> = operations(&app)
        .await
        .into_iter()
        .filter(|(method, template)| {
            method != "GET"
                && !has_path_param(template)
                && (template.starts_with("/api/v1/gifts/") || template == "/api/v1/cat/next")
        })
        .collect();
    let listed: BTreeSet<(String, String)> = BODY_KEYED_ROUTES
        .iter()
        .map(|(method, template)| ((*method).to_owned(), (*template).to_owned()))
        .collect();
    assert_eq!(documented, listed);
}

/// Plan 4 Task 6 (P59, Review Focus 3 and 4): the key of An's surprise plan
/// in the body of every gift write answers 404 to Bình and Chi (an admin
/// gets no special access), exactly like an unknown plan, and changes
/// nothing of An's: her plan's gift budget stays, and no occasion state is
/// written for anyone else.
#[sqlx::test]
async fn partner_and_admin_cannot_use_the_surprise_plan_key_on_gift_routes(pool: PgPool) {
    let f = setup(pool).await;
    let before = an_private_data(&f).await;
    let key = format!("plan-{}", f.surprise_plan);
    let mut swept = BTreeSet::new();
    for (method, path) in BODY_KEYED_ROUTES {
        let bodies = match path {
            "/api/v1/gifts/budget" => vec![json!({ "occasion": key, "amount_vnd": 1_000 })],
            "/api/v1/gifts/suggestion" => vec![json!({ "occasion": key, "restart": true })],
            "/api/v1/gifts/answer" => ["chosen", "self", "none"]
                .into_iter()
                .map(|answer| json!({ "occasion": key, "answer": answer }))
                .collect(),
            "/api/v1/cat/next" => {
                vec![json!({ "context": "date_plan", "plan_id": f.surprise_plan })]
            }
            other => panic!("no body for {method} {other}: add one"),
        };
        for body in bodies {
            for (who, caller) in [("Bình", &f.binh), ("Chi", &f.chi)] {
                let req = match method {
                    "POST" => f.app.post(path),
                    "PUT" => f.app.put(path),
                    other => panic!("unexpected method {other}"),
                };
                let res = req.bearer(&caller.token).json(&body).send().await;
                assert_eq!(
                    res.status,
                    StatusCode::NOT_FOUND,
                    "{who} {method} {path} {body}: {}",
                    res.text
                );
                assert_no_leak(who, &format!("{method} {path}"), &res, &f.surprise_plan);
            }
        }
        swept.insert(format!("{method} {path}"));
    }
    assert_eq!(swept.len(), BODY_KEYED_ROUTES.len());

    let after = an_private_data(&f).await;
    assert_eq!(after, before, "An's data changed during the sweep");
    let others: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM gift_occasions o JOIN users u ON u.id = o.user_id \
         WHERE u.email <> 'an@example.com'",
    )
    .fetch_one(&f.pool)
    .await
    .expect("count");
    assert_eq!(others, 0);
}

/// The occasion key of An's together plan.
fn together_key(f: &Fixture) -> String {
    format!("plan-{}", f.together_plan)
}

/// An asks for the first gift of a new round for White Valentine.
async fn suggest_white_valentine(f: &Fixture) -> TestResponse {
    let res = f
        .app
        .post("/api/v1/gifts/suggestion")
        .bearer(&f.an.token)
        .json(&json!({ "occasion": WHITE_VALENTINE_KEY, "restart": true }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res
}

/// `setup` plus the gift state of plan 4: Bình wrote `GIFT_WISH`, An set the
/// together plan's gift budget through the cat's route, was suggested the
/// gift of that wish for White Valentine and chose it. Also returns An's
/// responses to the suggestion and the answer, named like the requests of
/// `sweep_gets_with`.
async fn setup_with_gifts(pool: PgPool) -> (Fixture, Vec<(&'static str, TestResponse)>) {
    let f = setup_with_gift_wish(pool).await;
    let responses = suggest_and_choose(&f).await;
    (f, responses)
}

/// The first half of `setup_with_gifts`: Bình wrote `GIFT_WISH`, and An has
/// not been suggested anything yet.
async fn setup_with_gift_wish(pool: PgPool) -> Fixture {
    let mut f = setup(pool).await;
    // Nothing to suggest yet: the catalogue is empty and An's own wish (also
    // for a "Son") never counts. So the gift below comes from Bình's wish.
    let nothing = suggest_white_valentine(&f).await;
    assert_eq!(nothing.body["suggestion"], Value::Null, "{}", nothing.text);

    let wish = f
        .app
        .post("/api/v1/wishes")
        .bearer(&f.binh.token)
        .json(&json!({ "body": GIFT_WISH }))
        .send()
        .await;
    assert_eq!(wish.status, StatusCode::CREATED, "{}", wish.text);
    f.binh_wish = Some(id_of(&wish));
    f
}

/// The second half: everything An does. Returns her responses.
async fn suggest_and_choose(f: &Fixture) -> Vec<(&'static str, TestResponse)> {
    put_occasion_budget(&f.app, &f.an, &together_key(f), CAT_PLAN_GIFT_VND).await;
    let suggestion = suggest_white_valentine(f).await;
    assert_wish_gift(&suggestion.body["suggestion"]);
    let answer = f
        .app
        .post("/api/v1/gifts/answer")
        .bearer(&f.an.token)
        .json(&json!({ "occasion": WHITE_VALENTINE_KEY, "answer": "chosen" }))
        .send()
        .await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT, "{}", answer.text);

    assert_gift_probes_exist(f).await;
    vec![
        ("POST /api/v1/gifts/suggestion", suggestion),
        ("POST /api/v1/gifts/answer", answer),
    ]
}

/// `suggestion` is the gift made from `GIFT_WISH`.
fn assert_wish_gift(suggestion: &Value) {
    assert_eq!(suggestion["gift_name"], "Son", "{suggestion}");
    assert_eq!(
        suggestion["price"],
        json!({ "min_vnd": 300_000, "max_vnd": 300_000 }),
        "{suggestion}"
    );
}

/// The gift probes are really stored, and An sees her two budgets, so their
/// absence elsewhere means something.
async fn assert_gift_probes_exist(f: &Fixture) {
    let own = an_private_data(f).await;
    assert_eq!(
        occasion_budget(&own["occasions"], WHITE_VALENTINE_KEY),
        AN_OCCASION_BUDGET_VND,
        "{own}"
    );
    assert_eq!(
        own["together"]["my_gift_budget_vnd"], CAT_PLAN_GIFT_VND,
        "{own}"
    );

    // (user, key, budget, answer, shown gifts): the only occasion state.
    type OccasionRow = (Uuid, String, Option<i64>, Option<String>, Vec<String>);
    let occasions: Vec<OccasionRow> = sqlx::query_as(
        "SELECT user_id, occasion_key, budget_vnd, answer, shown_keys FROM gift_occasions",
    )
    .fetch_all(&f.pool)
    .await
    .expect("read gift_occasions");
    assert_eq!(
        occasions,
        [(
            f.an.id,
            WHITE_VALENTINE_KEY.to_owned(),
            Some(AN_OCCASION_BUDGET_VND),
            Some("chosen".to_owned()),
            vec!["type:Son".to_owned()],
        )]
    );

    let together: Uuid = f.together_plan.parse().expect("plan id is a UUID");
    let plan_budgets: Vec<(Uuid, i64)> =
        sqlx::query_as("SELECT user_id, amount_vnd FROM date_plan_gift_budgets WHERE plan_id = $1")
            .bind(together)
            .fetch_all(&f.pool)
            .await
            .expect("read date_plan_gift_budgets");
    assert_eq!(plan_budgets, [(f.an.id, CAT_PLAN_GIFT_VND)]);

    let history: Vec<(Uuid, String, String)> =
        sqlx::query_as("SELECT giver_id, gift_key, occasion_key FROM gift_history")
            .fetch_all(&f.pool)
            .await
            .expect("read gift_history");
    assert_eq!(
        history,
        [(
            f.an.id,
            "type:Son".to_owned(),
            WHITE_VALENTINE_KEY.to_owned()
        )]
    );
}

/// Instants when the cat has a gift bubble for `user` about An's together
/// plan (P51): the user's own moment in the first window, and the very end
/// of the second window, weeks later and past every moment in it.
async fn gift_bubble_instants(f: &Fixture, user: &User) -> [DateTime<Utc>; 2] {
    let plan: Uuid = f.together_plan.parse().expect("plan id is a UUID");
    let (created_at, starts_at): (DateTime<Utc>, DateTime<Utc>) =
        sqlx::query_as("SELECT created_at, starts_at FROM date_plans WHERE id = $1")
            .bind(plan)
            .fetch_one(&f.pool)
            .await
            .expect("read plan");
    let windows = appearance_windows(created_at, starts_at);
    [
        window_moment(&windows[0], plan, user.id, 0),
        windows[1].end - Duration::seconds(1),
    ]
}

/// `POST /api/v1/cat/next` for the home page (`plan`: `None`) or a plan's
/// page.
async fn cat_next(f: &Fixture, user: &User, plan: Option<&str>) -> TestResponse {
    let body = match plan {
        None => json!({ "context": "home" }),
        Some(plan) => json!({ "context": "date_plan", "plan_id": plan }),
    };
    f.app
        .post("/api/v1/cat/next")
        .bearer(&user.token)
        .json(&body)
        .send()
        .await
}

/// The gift bubble of a 200 answer, about one of `plans`.
fn gift_bubble<'a>(res: &'a TestResponse, plans: &[&str]) -> &'a Value {
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let bubble = &res.body["bubble"];
    assert_eq!(bubble["kind"], "gift", "{}", res.text);
    let plan = bubble["occasion"]["plan_id"].as_str();
    assert!(
        plan.is_some_and(|plan| plans.contains(&plan)),
        "a bubble about one of {plans:?}: {}",
        res.text
    );
    bubble
}

/// True for `GET /api/v1/wishes`: the caller's own wish list.
fn is_own_wish_list(request: &str) -> bool {
    request == "GET /api/v1/wishes"
}

/// True for any page of `GET /api/v1/admin/keywords`, the dictionary.
fn is_keyword_list(request: &str) -> bool {
    request.split('?').next() == Some("GET /api/v1/admin/keywords")
}

/// Checks a response to An, the giver: nothing of Bình's wish but the gift
/// made from it (spec §7.4), so neither its text (looked for by its unknown
/// word and by the words around the gift) nor its id.
fn assert_no_wish_data(request: &str, res: &TestResponse, wish_id: &str) {
    let mut text = res.text.to_lowercase();
    if is_own_wish_list(request) {
        // An's own wish shares words with Bình's; only that text is allowed.
        text = text.replace(&WISH.to_lowercase(), "");
    }
    for needle in ["canarygiftwish", "rất muốn son", wish_id] {
        assert!(
            !text.contains(&needle.to_lowercase()),
            "An {request} leaks `{needle}` of Bình's wish: {}",
            res.text
        );
    }
}

/// Collects every trace of someone's gift state in a response to Bình or
/// Chi, at any depth: a `gift_name` or `history` key, or a non-null `suggestion`
/// (P63). `suggestion: null` says nothing.
fn gift_state_keys(value: &Value, pointer: &str, found: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let here = format!("{pointer}/{key}");
                if key == "gift_name"
                    || key == "history"
                    || (key == "suggestion" && !child.is_null())
                {
                    found.push(here.clone());
                }
                gift_state_keys(child, &here, found);
            }
        }
        Value::Array(items) => {
            for (i, child) in items.iter().enumerate() {
                gift_state_keys(child, &format!("{pointer}/{i}"), found);
            }
        }
        _ => {}
    }
}

/// `assert_no_leak`, plus the gift state: the wish probe only in Bình's own
/// wish list, and no gift state at any depth. The one exception: Chi, an
/// admin, reads the `gift_name` of the keyword dictionary's own entries.
fn assert_no_gift_leak(f: &Fixture, caller: Caller, request: &str, res: &TestResponse) {
    let (who, _) = f.caller(caller);
    assert_no_leak(who, request, res, &f.surprise_plan);
    let author_reads_own = caller == Caller::Partner && is_own_wish_list(request);
    assert_eq!(
        res.text.to_lowercase().contains("canarygiftwish"),
        author_reads_own,
        "{who} {request}: {}",
        res.text
    );
    let mut found = Vec::new();
    gift_state_keys(&res.body, "", &mut found);
    if caller == Caller::Admin && is_keyword_list(request) {
        found.retain(|pointer| !pointer.ends_with("/gift_name"));
    }
    assert!(
        found.is_empty(),
        "{who} {request} shows gift state {found:?}: {}",
        res.text
    );
}

/// The structural checks really catch a planted violation.
#[test]
fn gift_leak_walkers_catch_planted_violations() {
    let planted = json!({ "a": [
        { "gift_name": null },
        { "b": { "history": [] } },
        { "suggestion": { "x": 1 } },
        { "suggestion": null, "gift": "Son" }
    ]});
    let mut found = Vec::new();
    gift_state_keys(&planted, "", &mut found);
    assert_eq!(
        found,
        ["/a/0/gift_name", "/a/1/b/history", "/a/2/suggestion"]
    );

    for key in ["my_budget_vnd", "my_gift_budget_vnd"] {
        for budget in AN_GIFT_BUDGETS {
            let mut leaks = Vec::new();
            structural_leaks(&json!({ "items": [{ key: budget }] }), "", &mut leaks);
            assert_eq!(leaks, [format!("/items/0/{key} = {budget}")]);
        }
        let mut leaks = Vec::new();
        structural_leaks(&json!({ key: null }), "", &mut leaks);
        structural_leaks(&json!({ key: 500_000 }), "", &mut leaks);
        assert!(leaks.is_empty(), "{leaks:?}");
    }
}

/// Plan 4 Task 8 (spec §7.4, Review Focus 1): An is suggested a gift made
/// from Bình's wish, by herself and by the cat, and no endpoint ever gives
/// her the wish's text or id.
#[sqlx::test]
async fn giver_never_receives_wish_text_through_any_endpoint(pool: PgPool) {
    let (mut f, responses) = setup_with_gifts(pool).await;
    for (request, res) in &responses {
        assert_no_wish_data(request, res, f.binh_wish());
    }

    // The cat suggests the gift too: once on the plan's page, once at home.
    // At home her surprise plan may be due first: also a gift for Bình.
    let instants = gift_bubble_instants(&f, &f.an).await;
    for (at, on_plan_page) in instants.into_iter().zip([true, false]) {
        f.move_clock(at);
        let together = f.together_plan.as_str();
        let res = cat_next(&f, &f.an, on_plan_page.then_some(together)).await;
        let bubble = if on_plan_page {
            gift_bubble(&res, &[together])
        } else {
            gift_bubble(&res, &[together, &f.surprise_plan])
        };
        assert_eq!(bubble["budget_required"], false, "{}", res.text);
        assert_wish_gift(&bubble["suggestion"]);
        assert_no_wish_data("POST /api/v1/cat/next", &res, f.binh_wish());
    }

    // Every `GET`, `/gifts/occasions` included, after all that.
    let seen = sweep_gets_with(&f, Caller::Giver, |request, res| {
        assert_no_wish_data(request, res, f.binh_wish());
    })
    .await;
    // She really was swept as Bình's partner and as the giver.
    assert_eq!(seen["/api/v1/couple"]["status"], "linked", "{seen:?}");
    assert_eq!(
        occasion_budget(&seen["/api/v1/gifts/occasions"], WHITE_VALENTINE_KEY),
        AN_OCCASION_BUDGET_VND,
        "{seen:?}"
    );
    // Her wish list holds her own wish only.
    let wishes = seen["/api/v1/wishes"]["wishes"].as_array().expect("wishes");
    assert_eq!(wishes.len(), 1, "{wishes:?}");
    assert_eq!(wishes[0]["id"], f.an_wish.as_str(), "{wishes:?}");
}

/// Every documented `GET` as `caller`, word for word: the request (extra
/// pages included) with its status and body text.
async fn all_answers(f: &Fixture, caller: Caller) -> BTreeMap<String, String> {
    let answers = RefCell::new(BTreeMap::new());
    sweep_gets_with(f, caller, |request, res| {
        answers
            .borrow_mut()
            .insert(request.to_owned(), format!("{} {}", res.status, res.text));
    })
    .await;
    answers.into_inner()
}

/// Plan 4 Task 13 (review of Task 8, M2): the checks by key name know
/// today's names only. Here every answer Bình and Chi can get is the same
/// before and after An sets budgets, is suggested Bình's wish and chooses
/// it, so a new field under any name would show.
#[sqlx::test]
async fn no_get_answer_changes_for_recipient_or_admin_when_a_gift_is_chosen(pool: PgPool) {
    let f = setup_with_gift_wish(pool).await;
    // `setup` stored budgets of An: start without any, so that even a sign
    // that she has one would be a change.
    for key in [together_key(&f).as_str(), WHITE_VALENTINE_KEY] {
        put_occasion_budget(&f.app, &f.an, key, None).await;
    }
    let mut before = Vec::new();
    for caller in [Caller::Partner, Caller::Admin] {
        before.push((caller, all_answers(&f, caller).await));
    }

    // Also checks that the budgets, the suggestion and the choice are stored.
    put_occasion_budget(&f.app, &f.an, WHITE_VALENTINE_KEY, AN_OCCASION_BUDGET_VND).await;
    suggest_and_choose(&f).await;

    for (caller, before) in before {
        let (who, _) = f.caller(caller);
        let after = all_answers(&f, caller).await;
        assert!(before.contains_key("GET /api/v1/wishes"), "{who}");
        assert_eq!(
            before.keys().collect::<Vec<_>>(),
            after.keys().collect::<Vec<_>>(),
            "{who}"
        );
        for (request, answer) in &before {
            assert_eq!(answer, &after[request], "{who} {request} changed");
        }
    }
}

/// Plan 4 Task 8 (spec §7.4, P63, Review Focus 2 and 3): Bình never learns
/// that a gift was suggested to An or chosen by her, and neither he nor Chi
/// sees her budgets or the wish probe, through any `GET` or the cat.
#[sqlx::test]
async fn recipient_and_admin_never_see_gift_state_or_budgets(pool: PgPool) {
    const CAT: &str = "POST /api/v1/cat/next";
    let (mut f, _) = setup_with_gifts(pool).await;

    // The cat speaks to Bình about the together plan, on its page and at
    // home, as if An had done nothing: he has set no budget himself.
    let instants = gift_bubble_instants(&f, &f.binh).await;
    for (at, on_plan_page) in instants.into_iter().zip([true, false]) {
        f.move_clock(at);
        let plan = on_plan_page.then_some(f.together_plan.as_str());
        let res = cat_next(&f, &f.binh, plan).await;
        let bubble = gift_bubble(&res, &[&f.together_plan]);
        assert_eq!(bubble["budget_required"], true, "{}", res.text);
        assert_eq!(bubble["suggestion"], Value::Null, "{}", res.text);
        assert_no_gift_leak(&f, Caller::Partner, CAT, &res);

        // Chi sees no plan of the couple.
        let res = cat_next(&f, &f.chi, Some(&f.together_plan)).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.text);
        assert_no_gift_leak(&f, Caller::Admin, CAT, &res);
    }

    for caller in [Caller::Partner, Caller::Admin] {
        let seen = sweep_gets_with(&f, caller, |request, res| {
            assert_no_gift_leak(&f, caller, request, res);
        })
        .await;
        assert_own_occasions_only(&seen);
        // The plan with An's budget was really swept, or is not Chi's to see.
        let together = &seen[&format!("/api/v1/date-plans/{}", f.together_plan)];
        if caller == Caller::Partner {
            assert_eq!(together["my_gift_budget_vnd"], Value::Null, "{together}");
            let wishes = seen["/api/v1/wishes"]["wishes"].as_array().expect("wishes");
            assert_eq!(wishes.len(), 1, "{wishes:?}");
            assert_eq!(wishes[0]["id"], f.binh_wish(), "{wishes:?}");
        } else {
            assert_eq!(together["error"]["code"], "not_found", "{together}");
        }
    }

    // Two days before White Valentine, the occasion An prepared: the cat
    // still tells both that they have not prepared it. (Chi, unlinked, is
    // only reminded of holidays once she has a note of her own, O11.)
    f.move_clock("2027-03-12T05:00:00Z".parse().expect("valid timestamp"));
    let note = f
        .app
        .post("/api/v1/partner-notes")
        .bearer(&f.chi.token)
        .json(&json!({ "body": "Chi ghi chú thử" }))
        .send()
        .await;
    assert_eq!(note.status, StatusCode::CREATED, "{}", note.text);
    for caller in [Caller::Partner, Caller::Admin] {
        let (who, user) = f.caller(caller);
        let res = cat_next(&f, user, None).await;
        assert_eq!(res.status, StatusCode::OK, "{who}: {}", res.text);
        let bubble = &res.body["bubble"];
        assert_eq!(bubble["kind"], "reminder", "{who}: {}", res.text);
        assert_eq!(bubble["occasion"]["key"], WHITE_VALENTINE_KEY, "{who}");
        assert_eq!(bubble["prepared"], false, "{who}: {}", res.text);
        assert_no_gift_leak(&f, caller, CAT, &res);

        // The together plan is past by now: the list the sweep never asks
        // for (`scope=upcoming` is the default).
        let past = "/api/v1/date-plans?scope=past";
        let res = f.app.get(past).bearer(&user.token).send().await;
        assert_eq!(res.status, StatusCode::OK, "{who}: {}", res.text);
        assert_eq!(
            res.text.contains(&f.together_plan),
            caller == Caller::Partner,
            "{who}: {}",
            res.text
        );
        assert_no_gift_leak(&f, caller, &format!("GET {past}"), &res);
    }
}
