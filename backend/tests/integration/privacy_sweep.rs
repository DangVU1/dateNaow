//! Privacy sweep over the whole API (plan 2 Task 10, P23, Review Focus 1).
//!
//! The list of endpoints is read from `/api/v1/openapi.json` at run time, so
//! endpoints added by later plans are swept automatically. Bình (An's linked
//! partner) and Chi (an admin outside the couple) call every `GET`, and every
//! `POST`/`PUT`/`PATCH`/`DELETE` that takes a path parameter, and must never
//! see or change An's notes, partner birthday, wishes, gender or surprise
//! date plan (plan 3 Task 5: Bình gets 404 for it, like for any unknown id),
//! nor An's private nickname for Bình (plan 3 Task 10).

use std::collections::{BTreeMap, BTreeSet};

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::shared::actor::Role;

use crate::common::{Part, TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const NOTE: &str = "CANARYNOTE thích nến thơm";
const WISH: &str = "CANARYWISH rất muốn son 300k";
const AN_GENDER: &str = "prefer_not_to_say";
const BIRTH_YEAR: i64 = 1987;

/// Substrings that must never appear in a response to Bình or Chi
/// (compared case-insensitively).
const FORBIDDEN_TEXT: [&str; 5] = [
    "canarynote",
    "canarywish",
    AN_GENDER,
    "1987-11-29",
    "29/11/1987",
];

/// Write routes (`POST`/`PUT`/`PATCH`/`DELETE`) with a path parameter that
/// act on admin data (the keyword dictionary, the place catalogue), not on
/// any user's data. They are still called with An's ids, but the expected
/// answer differs: the admin guard rejects Bình with 403 before any lookup,
/// and Chi (an admin) gets 404 because no keyword, unrecognised phrase or
/// place has that id. Listed explicitly so a new admin route is a conscious
/// decision, not a silent skip.
const ADMIN_ROUTES: [(&str, &str); 8] = [
    ("PATCH", "/api/v1/admin/keywords/{id}"),
    ("DELETE", "/api/v1/admin/keywords/{id}"),
    ("DELETE", "/api/v1/admin/unrecognized-keywords/{id}"),
    ("PATCH", "/api/v1/admin/places/{id}"),
    ("POST", "/api/v1/admin/places/{id}/hide"),
    ("POST", "/api/v1/admin/places/{id}/unhide"),
    ("PUT", "/api/v1/admin/places/{id}/photo"),
    ("DELETE", "/api/v1/admin/places/{id}/photo"),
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
    token: String,
}

/// The data set of the sweep: An and Bình linked, Chi an admin alone.
struct Fixture {
    app: TestApp,
    an: User,
    binh: User,
    chi: User,
    /// An's note id, wish id and surprise plan id, substituted into every
    /// path parameter.
    an_ids: Vec<String>,
    /// The id of An's surprise date plan (also in `an_ids`).
    an_plan: String,
    /// Substituted for `{pick_id}`, never an id of `an_ids` (plan 3 Task 7).
    /// A random id until `together_pick` puts a real pending pick here.
    pick_id: String,
    /// A place card id for `POST .../picks` bodies; random until
    /// `together_pick`.
    card_id: String,
}

async fn register(app: &TestApp, email: &str) -> User {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    User {
        token: res.body["access_token"]
            .as_str()
            .expect("access_token is a string")
            .to_owned(),
    }
}

async fn setup(pool: PgPool) -> Fixture {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    let chi = register(&app, "chi@example.com").await;

    // The admin guard re-reads the role from the database on every request,
    // so Chi's token works as an admin token without signing in again.
    let changed = PgUserRepository::new(pool)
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
    let plan = app
        .post("/api/v1/date-plans")
        .bearer(&an.token)
        .json(&json!({
            "mode": "surprise",
            "starts_at": "2026-12-14T12:00:00Z",
            "outing_budget_vnd": 500000,
            "partner_area": "Gò Vấp"
        }))
        .send()
        .await;
    assert_eq!(plan.status, StatusCode::CREATED, "{}", plan.text);

    let id = |res: &TestResponse| {
        res.body["id"]
            .as_str()
            .unwrap_or_else(|| panic!("no id: {}", res.text))
            .to_owned()
    };
    let an_plan = id(&plan);
    let an_ids = vec![id(&note), id(&wish), an_plan.clone()];

    let fixture = Fixture {
        app,
        an,
        binh,
        chi,
        an_ids,
        an_plan,
        pick_id: uuid::Uuid::new_v4().to_string(),
        card_id: uuid::Uuid::new_v4().to_string(),
    };
    // The canaries really exist: An sees all of them, so their absence
    // elsewhere means something.
    let own = an_private_data(&fixture).await;
    let own_text = own.to_string().to_lowercase();
    for canary in ["canarynote", "canarywish", AN_GENDER] {
        assert!(own_text.contains(canary), "An must see {canary}: {own}");
    }
    assert_eq!(own["notes"]["birthday"]["year"], BIRTH_YEAR, "{own}");
    assert_eq!(own["plan"]["partner_area"], "Gò Vấp", "{own}");
    fixture
}

/// Everything An can read about her own private data.
async fn an_private_data(f: &Fixture) -> Value {
    let mut all = serde_json::Map::new();
    for (key, path) in [
        ("me", "/api/v1/me"),
        ("notes", "/api/v1/partner-notes"),
        ("wishes", "/api/v1/wishes"),
    ] {
        let res = f.app.get(path).bearer(&f.an.token).send().await;
        assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.text);
        all.insert(key.to_owned(), res.body);
    }
    let path = format!("/api/v1/date-plans/{}", f.an_plan);
    let res = f.app.get(&path).bearer(&f.an.token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.text);
    all.insert("plan".to_owned(), res.body);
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

/// The concrete paths to call for a template: itself when it has no path
/// parameter, otherwise one per id of An's data (`{pick_id}`: `pick_id`).
fn concrete_paths(template: &str, ids: &[String], pick_id: &str) -> Vec<String> {
    if has_path_param(template) {
        ids.iter().map(|id| fill(template, id, pick_id)).collect()
    } else {
        vec![template.to_owned()]
    }
}

/// Walks `value` and collects every privacy violation found in it.
fn structural_leaks(value: &Value, pointer: &str, leaks: &mut Vec<String>) {
    match value {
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
                if (key == "gender" || key == "birthday") && !child.is_null() {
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
        _ => {}
    }
}

fn assert_no_leak(who: &str, path: &str, res: &TestResponse) {
    let text = res.text.to_lowercase();
    for needle in FORBIDDEN_TEXT {
        assert!(
            !text.contains(needle),
            "{who} GET {path} leaks `{needle}`: {}",
            res.text
        );
    }
    let mut leaks = Vec::new();
    structural_leaks(&res.body, "", &mut leaks);
    assert!(
        leaks.is_empty(),
        "{who} GET {path} leaks {leaks:?}: {}",
        res.text
    );
}

/// The status a `GET` must answer: `None` means any 2xx.
///
/// Admin routes reject a non-admin with 403. Every other `GET` must succeed
/// for both callers. A `GET` that legitimately answers something else (for
/// example 404 for a caller without a couple) gets an explicit arm here,
/// never a looser check.
fn expected_get_status(caller_is_admin: bool, template: &str) -> Option<StatusCode> {
    if !caller_is_admin && template.starts_with("/api/v1/admin/") {
        return Some(StatusCode::FORBIDDEN);
    }
    // Called with An's note and wish ids: no place has them.
    if caller_is_admin && template == "/api/v1/admin/places/{id}" {
        return Some(StatusCode::NOT_FOUND);
    }
    // Called with An's note, wish and surprise plan ids: nobody but An
    // sees her surprise plan, and no plan has the other ids (P31). The
    // suggestions of a plan the caller may not see are a 404 too, checked
    // before the location (`location_required`) and the rate limit; see
    // `suggestions_answer_by_plan_visibility` for a together plan.
    if template == "/api/v1/date-plans/{id}" || template == "/api/v1/date-plans/{id}/suggestions" {
        return Some(StatusCode::NOT_FOUND);
    }
    None
}

fn assert_get_status(who: &str, path: &str, expected: Option<StatusCode>, res: &TestResponse) {
    match expected {
        Some(status) => assert_eq!(res.status, status, "{who} GET {path}: {}", res.text),
        None => assert!(
            res.status.is_success(),
            "{who} GET {path}: {} {}",
            res.status,
            res.text
        ),
    }
}

/// True for a paginated list body (`items`, `page`, `per_page`, `total`).
fn is_page(body: &Value) -> bool {
    body["items"].is_array()
        && body["page"].is_u64()
        && body["per_page"].is_u64()
        && body["total"].is_i64()
}

/// Calls every documented `GET` as `caller` and checks each response.
/// A paginated list is read again page by page with `per_page=100` until
/// every item was seen, so the whole list is swept, not only page 1.
/// Returns the first response body of each called path.
///
/// Limits of the sweep:
/// - Only routes in `ApiDoc` are swept. A route missing from `ApiDoc` is
///   never called, so every endpoint must be added there (global
///   constraint of plan 2).
/// - Path parameters are filled with `an_ids` only (`{pick_id}` with the
///   fixture's own `pick_id`). Putting an id of one
///   entity type into a route of another type only proves "not found".
///   Plans 3 and 4 must therefore add a canary of each new private entity
///   to the fixture and its id to `an_ids`.
async fn sweep_gets(
    f: &Fixture,
    who: &str,
    caller: &User,
    caller_is_admin: bool,
) -> BTreeMap<String, Value> {
    let mut seen = BTreeMap::new();
    for (method, template) in operations(&f.app).await {
        if method != "GET" || is_websocket(&template) {
            continue;
        }
        let expected = expected_get_status(caller_is_admin, &template);
        for path in concrete_paths(&template, &f.an_ids, &f.pick_id) {
            let res = f.app.get(&path).bearer(&caller.token).send().await;
            assert_get_status(who, &path, expected, &res);
            assert_no_leak(who, &path, &res);

            if res.status.is_success() && is_page(&res.body) {
                let total = res.body["total"].as_i64().expect("total is an integer");
                let mut read = 0;
                let mut page = 1;
                while read < total {
                    let paged = format!("{path}?per_page=100&page={page}");
                    let next = f.app.get(&paged).bearer(&caller.token).send().await;
                    assert_get_status(who, &paged, expected, &next);
                    assert_no_leak(who, &paged, &next);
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
    let seen = sweep_gets(&f, "Bình", &f.binh, false).await;
    // Bình really is An's partner: the sweep ran as a linked user.
    assert_eq!(seen["/api/v1/couple"]["status"], "linked", "{seen:?}");
    // An's surprise plan is not in Bình's list.
    assert_eq!(seen["/api/v1/date-plans"]["total"], 0, "{seen:?}");
    assert!(
        !seen["/api/v1/date-plans"].to_string().contains(&f.an_plan),
        "{seen:?}"
    );
}

#[sqlx::test]
async fn admin_cannot_see_private_data_through_any_get_endpoint(pool: PgPool) {
    let f = setup(pool).await;
    let seen = sweep_gets(&f, "Chi", &f.chi, true).await;
    // Chi really is an admin (the admin lists answered 2xx), and An's single
    // canary phrase stays below the three-user threshold of the list.
    assert_eq!(
        seen["/api/v1/admin/unrecognized-keywords"]["items"],
        json!([]),
        "{seen:?}"
    );
    assert!(seen.contains_key("/api/v1/admin/keywords"), "{seen:?}");
}

/// A together plan of An with a place card and An's pending pick of it;
/// returns `(plan id, card id, pick id)`. Bình may see this plan, but the
/// sweep only sends its card and pick ids along with the ids of An's
/// private data, so every call must still answer 404 and leave it as is.
async fn together_pick(f: &Fixture) -> (String, String, String) {
    let plan = f
        .app
        .post("/api/v1/date-plans")
        .bearer(&f.an.token)
        .json(&json!({
            "mode": "together",
            "starts_at": "2026-12-14T12:00:00Z",
            "outing_budget_vnd": 500000
        }))
        .send()
        .await;
    assert_eq!(plan.status, StatusCode::CREATED, "{}", plan.text);
    let plan = plan.body["id"].as_str().expect("id").to_owned();
    let card = f
        .app
        .post(&format!("/api/v1/date-plans/{plan}/items"))
        .bearer(&f.an.token)
        .json(&json!({ "custom_name": "Quán của An", "custom_address": "1 Pasteur" }))
        .send()
        .await;
    assert_eq!(card.status, StatusCode::CREATED, "{}", card.text);
    let card = card.body["id"].as_str().expect("id").to_owned();
    let pick = f
        .app
        .post(&format!("/api/v1/date-plans/{plan}/picks"))
        .bearer(&f.an.token)
        .json(&json!({ "item_id": card }))
        .send()
        .await;
    assert_eq!(pick.status, StatusCode::CREATED, "{}", pick.text);
    let pick = pick.body["id"].as_str().expect("id").to_owned();
    (plan, card, pick)
}

#[sqlx::test]
async fn partner_and_admin_cannot_modify_private_data_by_id(pool: PgPool) {
    let mut f = setup(pool).await;
    let (together, card, pick) = together_pick(&f).await;
    f.card_id = card;
    f.pick_id = pick;
    let before = an_private_data(&f).await;
    let together_path = format!("/api/v1/date-plans/{together}");
    let together_before = f.app.get(&together_path).bearer(&f.an.token).send().await;
    assert_eq!(
        together_before.status,
        StatusCode::OK,
        "{}",
        together_before.text
    );

    let mut user_data_routes = BTreeSet::new();
    let mut admin_routes = BTreeSet::new();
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

        for path in concrete_paths(&template, &f.an_ids, &f.pick_id) {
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

    assert_eq!(
        an_private_data(&f).await,
        before,
        "An's data changed during the sweep"
    );
    // The together plan's card and pick were sent along, and are untouched:
    // the pick is still pending and no line was added.
    let together_after = f.app.get(&together_path).bearer(&f.an.token).send().await;
    assert_eq!(
        together_after.body, together_before.body,
        "the together plan changed during the sweep"
    );
    assert_eq!(
        together_after.body["pending_pick"]["id"],
        f.pick_id.as_str()
    );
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
/// Bình's call changes only his own nickname. An's nickname for Bình never
/// reaches Bình or Chi, through any `GET` or on the together plan.
#[sqlx::test]
async fn partner_nickname_is_written_and_read_by_its_author_only(pool: PgPool) {
    let f = setup(pool).await;
    let set = put_partner_nickname(&f, &f.an, "CANARYNICK").await;
    assert_eq!(set.status, StatusCode::OK, "{}", set.text);
    assert_eq!(set.body["partner_nickname"], "CANARYNICK", "{}", set.text);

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
    assert_eq!(an.body["partner_nickname"], "CANARYNICK", "{}", an.text);

    let (together, _, _) = together_pick(&f).await;
    let together = format!("/api/v1/date-plans/{together}");
    let an_view = f.app.get(&together).bearer(&f.an.token).send().await;
    assert_eq!(
        an_view.body["partner_label"], "CANARYNICK",
        "{}",
        an_view.text
    );
    let binh_view = f.app.get(&together).bearer(&f.binh.token).send().await;
    assert_eq!(binh_view.status, StatusCode::OK, "{}", binh_view.text);
    assert_eq!(
        binh_view.body["partner_label"], "Bình đặt thử",
        "{}",
        binh_view.text
    );

    for (who, caller, admin) in [("Bình", &f.binh, false), ("Chi", &f.chi, true)] {
        let seen = sweep_gets(&f, who, caller, admin).await;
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
        "/api/v1/places",
        "/api/v1/admin/places",
        "/api/v1/admin/places/{id}",
        "/api/v1/date-plans",
        "/api/v1/date-plans/{id}",
        "/api/v1/date-plans/{id}/suggestions",
        "/api/v1/areas",
    ] {
        assert!(gets.contains(path), "GET {path} not in OpenAPI: {gets:?}");
    }
}

/// `GET /api/v1/date-plans/{id}/suggestions` by plan and caller (plan 3
/// Task 6). The sweep above only fills in ids of An's private data, so it
/// sees 404s; here Bình also asks about a together plan he may see.
#[sqlx::test]
async fn suggestions_answer_by_plan_visibility(pool: PgPool) {
    let f = setup(pool).await;
    let together = f
        .app
        .post("/api/v1/date-plans")
        .bearer(&f.an.token)
        .json(&json!({
            "mode": "together",
            "starts_at": "2026-12-14T12:00:00Z",
            "outing_budget_vnd": 500000
        }))
        .send()
        .await;
    assert_eq!(together.status, StatusCode::CREATED, "{}", together.text);
    let together = together.body["id"].as_str().expect("id").to_owned();
    let suggestions = |id: &str| format!("/api/v1/date-plans/{id}/suggestions");

    // Bình sees the together plan but has shared no location.
    let res = f
        .app
        .get(&suggestions(&together))
        .bearer(&f.binh.token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.text);
    assert_eq!(
        res.body["error"]["code"], "location_required",
        "{}",
        res.text
    );

    let unknown = uuid::Uuid::new_v4().to_string();
    for (who, caller, id) in [
        // An's surprise plan: as if it did not exist.
        ("Bình", &f.binh, f.an_plan.as_str()),
        // Chi is an admin outside the couple.
        ("Chi", &f.chi, together.as_str()),
        ("Chi", &f.chi, f.an_plan.as_str()),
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
        assert_no_leak(who, &path, &res);
    }
}
