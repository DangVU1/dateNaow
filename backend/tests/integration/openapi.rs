use std::collections::BTreeSet;

use axum::http::StatusCode;
use serde_json::json;
use sqlx::PgPool;

use crate::common::TestApp;

#[sqlx::test(migrations = false)]
async fn openapi_json_is_served(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.body["openapi"].is_string(), "body: {}", res.text);
    assert!(res.body["paths"]["/api/v1/health"].is_object());
    assert!(res.body["paths"]["/api/v1/health"]["get"].is_object());
}

#[sqlx::test(migrations = false)]
async fn openapi_documents_password_reset(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    for path in [
        "/api/v1/auth/password-reset/request",
        "/api/v1/auth/password-reset/confirm",
    ] {
        assert!(
            res.body["paths"][path]["post"].is_object(),
            "{path} missing"
        );
    }
    for schema in ["PasswordResetRequest", "PasswordResetConfirmRequest"] {
        assert!(
            res.body["components"]["schemas"][schema].is_object(),
            "{schema} missing"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn openapi_lists_all_plan_1_paths(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK);
    for (path, method) in [
        ("/api/v1/health", "get"),
        ("/api/v1/auth/register", "post"),
        ("/api/v1/auth/login", "post"),
        ("/api/v1/auth/refresh", "post"),
        ("/api/v1/auth/logout", "post"),
        ("/api/v1/auth/password-reset/request", "post"),
        ("/api/v1/auth/password-reset/confirm", "post"),
        ("/api/v1/me", "get"),
        ("/api/v1/me", "patch"),
    ] {
        assert!(
            res.body["paths"][path][method].is_object(),
            "missing {method} {path}"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn openapi_documents_the_sign_up_limit(pool: PgPool) {
    // #17: sign-up answers 429 past 10 attempts per IP in an hour.
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    let responses = &res.body["paths"]["/api/v1/auth/register"]["post"]["responses"];
    for status in ["201", "409", "422", "429"] {
        assert!(
            responses[status].is_object(),
            "missing {status}: {}",
            res.text
        );
    }
}

#[sqlx::test(migrations = false)]
async fn openapi_documents_admin_keyword_types(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    let kinds = serde_json::json!([
        "gift",
        "context",
        "intensity",
        "negation",
        "stopword",
        "alias"
    ]);
    let schemas = &res.body["components"]["schemas"];
    assert_eq!(schemas["KeywordKind"]["enum"], kinds, "{}", res.text);
    for schema in ["KeywordResponse", "KeywordRequest"] {
        assert_eq!(
            schemas[schema]["properties"]["kind"]["$ref"], "#/components/schemas/KeywordKind",
            "{schema}"
        );
    }

    for path in [
        "/api/v1/admin/keywords",
        "/api/v1/admin/unrecognized-keywords",
    ] {
        let params = res.body["paths"][path]["get"]["parameters"]
            .as_array()
            .unwrap_or_else(|| panic!("{path} has no parameters"));
        let param = |name: &str| {
            params
                .iter()
                .find(|p| p["name"] == name)
                .unwrap_or_else(|| panic!("{path}: no `{name}` parameter"))
        };
        assert_eq!(param("page")["schema"]["type"], "integer", "{path}");
        assert_eq!(param("page")["schema"]["minimum"], 1, "{path}");
        assert_eq!(param("per_page")["schema"]["type"], "integer", "{path}");
        assert_eq!(param("per_page")["schema"]["maximum"], 100, "{path}");
        if path == "/api/v1/admin/keywords" {
            let kind = &param("kind")["schema"];
            let refers = kind["$ref"] == "#/components/schemas/KeywordKind"
                || kind["oneOf"].as_array().is_some_and(|alts| {
                    alts.iter()
                        .any(|a| a["$ref"] == "#/components/schemas/KeywordKind")
                });
            assert!(refers, "kind param: {kind}");
        }
    }
}

#[sqlx::test(migrations = false)]
async fn openapi_lists_every_plan_2_path(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK);
    for (path, method) in [
        ("/api/v1/partner-notes", "get"),
        ("/api/v1/partner-notes", "post"),
        ("/api/v1/partner-notes/{id}", "patch"),
        ("/api/v1/partner-notes/{id}", "delete"),
        ("/api/v1/partner-notes/birthday", "put"),
        ("/api/v1/partner-notes/birthday", "delete"),
        ("/api/v1/wishes", "get"),
        ("/api/v1/wishes", "post"),
        ("/api/v1/wishes/{id}", "patch"),
        ("/api/v1/wishes/{id}", "delete"),
        ("/api/v1/couple", "get"),
        ("/api/v1/couple", "patch"),
        ("/api/v1/couple", "delete"),
        ("/api/v1/couple/invites", "post"),
        ("/api/v1/couple/redeem", "post"),
        ("/api/v1/note-prompts", "get"),
        ("/api/v1/note-prompts/{kind}/answer", "post"),
        ("/api/v1/admin/keywords", "get"),
        ("/api/v1/admin/keywords", "post"),
        ("/api/v1/admin/keywords/{id}", "patch"),
        ("/api/v1/admin/keywords/{id}", "delete"),
        ("/api/v1/admin/unrecognized-keywords", "get"),
        ("/api/v1/admin/unrecognized-keywords/{id}", "delete"),
    ] {
        assert!(
            res.body["paths"][path][method].is_object(),
            "missing {method} {path}"
        );
    }
}

/// Every plan 3 route, as mounted by `places::presentation::routes`,
/// `date_plans::presentation::routes` and `couples::presentation::routes`
/// and listed in `shared::openapi::ApiDoc`.
#[sqlx::test(migrations = false)]
async fn openapi_lists_every_plan_3_path(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK);
    for (path, method) in [
        ("/api/v1/places", "get"),
        ("/api/v1/admin/places", "get"),
        ("/api/v1/admin/places", "post"),
        ("/api/v1/admin/places/{id}", "get"),
        ("/api/v1/admin/places/{id}", "patch"),
        ("/api/v1/admin/places/{id}/hide", "post"),
        ("/api/v1/admin/places/{id}/unhide", "post"),
        ("/api/v1/admin/places/{id}/photo", "put"),
        ("/api/v1/admin/places/{id}/photo", "delete"),
        ("/api/v1/areas", "get"),
        ("/api/v1/date-plans", "get"),
        ("/api/v1/date-plans", "post"),
        ("/api/v1/date-plans/{id}", "get"),
        ("/api/v1/date-plans/{id}", "patch"),
        ("/api/v1/date-plans/{id}", "delete"),
        ("/api/v1/date-plans/{id}/my-gift-budget", "put"),
        ("/api/v1/date-plans/{id}/my-location", "put"),
        ("/api/v1/date-plans/{id}/suggestions", "get"),
        ("/api/v1/date-plans/{id}/items", "post"),
        ("/api/v1/date-plans/{id}/picks", "post"),
        ("/api/v1/date-plans/{id}/picks/{pick_id}/respond", "post"),
        ("/api/v1/date-plans/{id}/picks/{pick_id}", "delete"),
        ("/api/v1/date-plans/{id}/confirm", "post"),
        ("/api/v1/date-plans/{id}/ws", "get"),
        ("/api/v1/couple/partner-nickname", "put"),
    ] {
        assert!(
            res.body["paths"][path][method].is_object(),
            "missing {method} {path}"
        );
    }
}

/// The gift idea admin routes of plan 4 Task 3, as mounted by
/// `gifts::presentation::admin_routes` and listed in `ApiDoc`.
#[sqlx::test(migrations = false)]
async fn openapi_lists_every_gift_idea_admin_path(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK);
    for (path, method) in [
        ("/api/v1/admin/gift-ideas", "get"),
        ("/api/v1/admin/gift-ideas", "post"),
        ("/api/v1/admin/gift-ideas/{id}", "get"),
        ("/api/v1/admin/gift-ideas/{id}", "patch"),
        ("/api/v1/admin/gift-ideas/{id}/hide", "post"),
        ("/api/v1/admin/gift-ideas/{id}/unhide", "post"),
        ("/api/v1/admin/gift-types", "get"),
    ] {
        assert!(
            res.body["paths"][path][method].is_object(),
            "missing {method} {path}"
        );
    }
    // The list documents its query parameters.
    let params = res.body["paths"]["/api/v1/admin/gift-ideas"]["get"]["parameters"]
        .as_array()
        .expect("gift idea list has parameters");
    for name in ["q", "hidden", "page", "per_page"] {
        assert!(
            params.iter().any(|p| p["name"] == name),
            "no `{name}` parameter: {params:?}"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn openapi_describes_the_date_plan_socket(pool: PgPool) {
    // Plan 3 Task 9: OpenAPI cannot describe WebSocket messages, so the
    // path documents the protocol and its close codes in words.
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    let socket = &res.body["paths"]["/api/v1/date-plans/{id}/ws"]["get"];
    let description = socket["description"]
        .as_str()
        .unwrap_or_else(|| panic!("no socket description: {}", res.text));
    for needle in [
        "Origin",
        "auth",
        "ready",
        "changed",
        "cancelled",
        "4408",
        "4401",
        "4404",
        "4410",
        "1008",
    ] {
        assert!(
            description.contains(needle),
            "{needle} missing: {description}"
        );
    }
    for status in ["101", "400", "403"] {
        assert!(socket["responses"][status].is_object(), "missing {status}");
    }
}

/// DECISIONS #47: list rows document `cancel_reason` exactly like the plan
/// detail does (always present, nullable).
#[sqlx::test(migrations = false)]
async fn openapi_plan_summary_has_cancel_reason_like_the_detail(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK);
    let schemas = &res.body["components"]["schemas"];
    let summary = &schemas["PlanSummaryResponse"];
    let detail = &schemas["PlanDetailResponse"];
    let property = &summary["properties"]["cancel_reason"];
    assert!(property.is_object(), "summary: {summary}");
    assert_eq!(property["type"], json!(["string", "null"]), "{property}");
    assert_eq!(
        property["type"],
        detail["properties"]["cancel_reason"]["type"]
    );
    let required = summary["required"]
        .as_array()
        .unwrap_or_else(|| panic!("no required list: {summary}"));
    assert!(
        required.iter().any(|name| name == "cancel_reason"),
        "summary: {summary}"
    );
}

/// The gift suggestion routes of plan 4 Task 6, as mounted by
/// `gifts::presentation::routes` and listed in `ApiDoc`. Occasion keys are
/// never path or query parameters (P59).
#[sqlx::test(migrations = false)]
async fn openapi_lists_every_gift_suggestion_path(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK);
    for (path, method) in [
        ("/api/v1/gifts/occasions", "get"),
        ("/api/v1/gifts/budget", "put"),
        ("/api/v1/gifts/suggestion", "post"),
        ("/api/v1/gifts/answer", "post"),
    ] {
        let operation = &res.body["paths"][path][method];
        assert!(operation.is_object(), "missing {method} {path}");
        assert!(
            operation["parameters"].as_array().is_none_or(Vec::is_empty),
            "{method} {path} has parameters: {operation}"
        );
    }
    let suggestion = &res.body["components"]["schemas"]["GiftSuggestion"];
    let mut fields: Vec<&str> = suggestion["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("no GiftSuggestion schema: {}", res.text))
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(fields, ["gift_name", "price", "reason"]);
}

/// `POST /api/v1/cat/next` of plan 4 Task 7: no path or query parameter,
/// and the bubble's occasion has exactly its five fields.
#[sqlx::test(migrations = false)]
async fn openapi_documents_cat_next(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK);
    let operation = &res.body["paths"]["/api/v1/cat/next"]["post"];
    assert!(operation.is_object(), "missing post /api/v1/cat/next");
    assert!(
        operation["parameters"].as_array().is_none_or(Vec::is_empty),
        "cat/next has parameters: {operation}"
    );
    let occasion = &res.body["components"]["schemas"]["CatOccasion"];
    let mut fields: Vec<&str> = occasion["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("no CatOccasion schema: {}", res.text))
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(fields, ["date", "holiday", "key", "kind", "plan_id"]);
    for schema in ["CatNextRequest", "CatNextResponse", "CatBubble"] {
        assert!(
            res.body["components"]["schemas"][schema].is_object(),
            "no {schema} schema"
        );
    }
}

/// Every plan 4 route, as mounted by `gifts::presentation::routes` and
/// `gifts::presentation::admin_routes`, and nothing else under the same
/// prefixes: a new documented gift or cat route must be added here. (A route
/// mounted but missing from `ApiDoc` is not seen by this test.)
#[sqlx::test(migrations = false)]
async fn openapi_lists_every_plan_4_path(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK);
    let expected: BTreeSet<(&str, &str)> = [
        ("/api/v1/admin/gift-ideas", "get"),
        ("/api/v1/admin/gift-ideas", "post"),
        ("/api/v1/admin/gift-ideas/{id}", "get"),
        ("/api/v1/admin/gift-ideas/{id}", "patch"),
        ("/api/v1/admin/gift-ideas/{id}/hide", "post"),
        ("/api/v1/admin/gift-ideas/{id}/unhide", "post"),
        ("/api/v1/admin/gift-types", "get"),
        ("/api/v1/gifts/occasions", "get"),
        ("/api/v1/gifts/budget", "put"),
        ("/api/v1/gifts/suggestion", "post"),
        ("/api/v1/gifts/answer", "post"),
        ("/api/v1/cat/next", "post"),
    ]
    .into_iter()
    .collect();

    let mut documented = BTreeSet::new();
    for (path, item) in res.body["paths"].as_object().expect("paths") {
        if !["/api/v1/gifts/", "/api/v1/cat/", "/api/v1/admin/gift-"]
            .iter()
            .any(|prefix| path.starts_with(prefix))
        {
            continue;
        }
        for method in [
            "get", "put", "post", "delete", "options", "head", "patch", "trace",
        ] {
            if item[method].is_object() {
                documented.insert((path.as_str(), method));
            }
        }
    }
    assert_eq!(documented, expected);
}
