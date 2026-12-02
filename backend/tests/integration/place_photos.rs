//! Place photos (plan 3 Task 3, P39, P43, DECISIONS #36): admins upload one
//! JPEG/PNG/WebP photo per place, recognised by its first bytes, stored under
//! a random name in `UPLOAD_DIR/places` and served from `/media/places`.
//!
//! Each `TestApp` gets its own upload directory under the system temp dir
//! (`test_config`), removed when the app is dropped.

use std::path::PathBuf;

use axum::http::{StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::shared::actor::Role;

use crate::common::{Part, TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const PLACES: &str = "/api/v1/admin/places";
const MAX_PHOTO_BYTES: usize = 2 * 1024 * 1024;

/// A 1×1 transparent PNG: the widely used 67-byte example (signature, IHDR,
/// one IDAT, IEND). The server only checks the 8-byte signature.
const TINY_PNG: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

/// JPEG-shaped bytes written by hand: SOI, a JFIF APP0 segment, EOI. No
/// image data, so it does not decode; the server only checks `FF D8 FF`.
const TINY_JPG: [u8; 22] = [
    0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0x01, 0x00, 0x00, 0x01,
    0x00, 0x01, 0x00, 0x00, 0xFF, 0xD9,
];

/// WebP-shaped bytes written by hand: a RIFF header with the `WEBP` form
/// type and a 1×1 `VP8L` chunk header. Not checked to decode; the server
/// only checks `RIFF....WEBP`.
const TINY_WEBP: [u8; 34] = [
    b'R', b'I', b'F', b'F', 0x1A, 0x00, 0x00, 0x00, b'W', b'E', b'B', b'P', b'V', b'P', b'8', b'L',
    0x0D, 0x00, 0x00, 0x00, 0x2F, 0x00, 0x00, 0x00, 0x10, 0x07, 0x10, 0x11, 0x11, 0x88, 0x88, 0xFE,
    0x07, 0x00,
];

struct User {
    token: String,
}

async fn user(app: &TestApp, email: &str) -> User {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    User {
        token: res.body["access_token"]
            .as_str()
            .expect("access_token")
            .to_owned(),
    }
}

/// Registers `email` and makes it an admin (the guard reads the role from
/// the database, so the token issued as `user` works).
async fn admin(app: &TestApp, pool: &PgPool, email: &str) -> User {
    let admin = user(app, email).await;
    let changed = PgUserRepository::new(pool.clone())
        .set_role(&Email::parse(email).expect("valid email"), Role::Admin)
        .await
        .expect("set_role runs");
    assert!(changed, "user {email} exists");
    admin
}

fn place_body(name: &str) -> Value {
    json!({
        "name": name,
        "address": "12 Lê Lợi, Bến Nghé",
        "district": "Quận 1",
        "lat": 10.7725,
        "lng": 106.698,
        "price_min_vnd": 50000,
        "price_max_vnd": 120000,
        "rating": 4.3,
        "category": "cafe",
        "tags": [],
        "opening_hours": []
    })
}

/// Creates a place and returns its id.
async fn place(app: &TestApp, token: &str) -> String {
    let res = app
        .post(PLACES)
        .bearer(token)
        .json(&place_body("Cà phê Mây"))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

/// An admin and one of their places.
async fn setup(pool: &PgPool) -> (TestApp, User, String) {
    let app = TestApp::new(pool.clone());
    let admin = admin(&app, pool, "admin@example.com").await;
    let id = place(&app, &admin.token).await;
    (app, admin, id)
}

fn photo_path(id: &str) -> String {
    format!("{PLACES}/{id}/photo")
}

async fn upload(app: &TestApp, token: &str, id: &str, parts: &[Part<'_>]) -> TestResponse {
    app.put(&photo_path(id))
        .bearer(token)
        .multipart(parts)
        .send()
        .await
}

async fn upload_png(app: &TestApp, token: &str, id: &str) -> TestResponse {
    upload(
        app,
        token,
        id,
        &[Part::photo("anh.png", "image/png", &TINY_PNG)],
    )
    .await
}

async fn get_place(app: &TestApp, token: &str, id: &str) -> TestResponse {
    let res = app
        .get(&format!("{PLACES}/{id}"))
        .bearer(token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res
}

fn places_dir(app: &TestApp) -> PathBuf {
    app.state.config.upload_dir.join("places")
}

/// Names of every file in `UPLOAD_DIR/places`, sorted; empty when the
/// directory does not exist yet.
fn stored_files(app: &TestApp) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(places_dir(app)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .map(|entry| {
            entry
                .expect("read dir entry")
                .file_name()
                .into_string()
                .expect("UTF-8 file name")
        })
        .collect();
    names.sort();
    names
}

/// The file name inside a `photo_url`, checked to be `{uuid}.{ext}`.
fn file_of(url: &Value, ext: &str) -> String {
    let url = url
        .as_str()
        .unwrap_or_else(|| panic!("photo_url is not a string: {url}"));
    let name = url
        .strip_prefix("/media/places/")
        .unwrap_or_else(|| panic!("unexpected photo_url {url}"));
    let stem = name
        .strip_suffix(&format!(".{ext}"))
        .unwrap_or_else(|| panic!("{url} does not end with .{ext}"));
    Uuid::parse_str(stem).unwrap_or_else(|_| panic!("{url}: name is not a UUID"));
    name.to_owned()
}

fn assert_error(res: &TestResponse, status: StatusCode, code: &str) {
    assert_eq!(res.status, status, "{}", res.text);
    assert_eq!(res.body["error"]["code"], code, "{}", res.text);
    assert_eq!(
        res.headers
            .get(header::CACHE_CONTROL)
            .expect("cache-control"),
        "no-store"
    );
}

fn assert_photo_error(res: &TestResponse, code: &str) {
    assert_error(res, StatusCode::UNPROCESSABLE_ENTITY, "validation_error");
    assert_eq!(res.body["error"]["fields"], json!({ "photo": [code] }));
}

/// A PNG of exactly `len` bytes: the signature, then zeros.
fn png_of_len(len: usize) -> Vec<u8> {
    let mut bytes = vec![0_u8; len];
    bytes[..8].copy_from_slice(&TINY_PNG[..8]);
    bytes
}

#[sqlx::test]
async fn admin_uploads_png_and_it_is_served_with_nosniff_and_cache_headers(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;

    let res = upload_png(&app, &admin.token, &id).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(
        res.headers
            .get(header::CACHE_CONTROL)
            .expect("cache-control"),
        "no-store"
    );
    assert_eq!(res.body["id"], id.as_str());
    let name = file_of(&res.body["photo_url"], "png");
    // The upload's own name is never kept.
    assert!(!res.text.contains("anh.png"), "{}", res.text);
    assert_eq!(stored_files(&app), vec![name.clone()]);
    assert_eq!(
        get_place(&app, &admin.token, &id).await.body["photo_url"],
        res.body["photo_url"]
    );

    // Served without signing in, byte for byte.
    let media = app.get(&format!("/media/places/{name}")).send().await;
    assert_eq!(media.status, StatusCode::OK);
    assert_eq!(media.bytes, TINY_PNG);
    assert_eq!(
        media
            .headers
            .get(header::CONTENT_TYPE)
            .expect("content-type"),
        "image/png"
    );
    assert_eq!(
        media
            .headers
            .get(header::X_CONTENT_TYPE_OPTIONS)
            .expect("nosniff"),
        "nosniff"
    );
    assert_eq!(
        media.headers.get(header::CACHE_CONTROL).expect("cache"),
        "public, max-age=31536000, immutable"
    );

    // A missing file is a plain 404, with the same headers.
    let missing = app
        .get(&format!("/media/places/{}.png", Uuid::new_v4()))
        .send()
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn jpeg_and_webp_are_stored_with_their_extension(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;

    for (bytes, ext, mime) in [
        (&TINY_JPG[..], "jpg", "image/jpeg"),
        (&TINY_WEBP[..], "webp", "image/webp"),
    ] {
        // The part's own name and type are ignored: only the bytes count.
        let res = upload(
            &app,
            &admin.token,
            &id,
            &[Part::photo("anh.bin", "application/octet-stream", bytes)],
        )
        .await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.text);
        let name = file_of(&res.body["photo_url"], ext);
        let media = app.get(&format!("/media/places/{name}")).send().await;
        assert_eq!(media.status, StatusCode::OK);
        assert_eq!(media.bytes, bytes);
        assert_eq!(
            media
                .headers
                .get(header::CONTENT_TYPE)
                .expect("content-type"),
            mime
        );
    }
}

#[sqlx::test]
async fn upload_of_exactly_2_mib_is_accepted(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;
    let photo = png_of_len(MAX_PHOTO_BYTES);

    let res = upload(
        &app,
        &admin.token,
        &id,
        &[Part::photo("lon.png", "image/png", &photo)],
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let name = file_of(&res.body["photo_url"], "png");
    let stored = std::fs::read(places_dir(&app).join(&name)).expect("stored file");
    assert_eq!(stored.len(), MAX_PHOTO_BYTES);
    assert!(stored == photo, "stored bytes differ from the upload");
}

#[sqlx::test]
async fn upload_of_2_mib_plus_one_byte_is_413_with_json_error(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;
    let photo = png_of_len(MAX_PHOTO_BYTES + 1);

    // Under the route's body limit, so the handler's own count rejects it.
    let res = upload(
        &app,
        &admin.token,
        &id,
        &[Part::photo("lon.png", "image/png", &photo)],
    )
    .await;
    assert_error(&res, StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large");
    assert!(stored_files(&app).is_empty(), "{:?}", stored_files(&app));
    assert_eq!(
        get_place(&app, &admin.token, &id).await.body["photo_url"],
        Value::Null
    );
}

#[sqlx::test]
async fn upload_over_2_mib_is_413(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;
    // Over both the 2 MiB photo limit and the route's body limit; whichever
    // fires first, the answer is a JSON 413 (the route limit alone is pinned
    // by `body_over_the_route_limit_with_an_allowed_photo_is_413_json`).
    let photo = png_of_len(3 * 1024 * 1024);

    let res = upload(
        &app,
        &admin.token,
        &id,
        &[Part::photo("lon.png", "image/png", &photo)],
    )
    .await;
    assert_error(&res, StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large");
    assert!(stored_files(&app).is_empty(), "{:?}", stored_files(&app));
}

#[sqlx::test]
async fn global_64_kib_limit_still_applies_to_other_routes(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;
    let big = place_body(&"a".repeat(70 * 1024));

    let res = app
        .post(PLACES)
        .bearer(&admin.token)
        .json(&big)
        .send()
        .await;
    assert_error(&res, StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large");
    let res = app
        .patch(&format!("{PLACES}/{id}"))
        .bearer(&admin.token)
        .json(&big)
        .send()
        .await;
    assert_error(&res, StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large");
}

#[sqlx::test]
async fn html_renamed_to_jpg_is_rejected(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;

    for (filename, bytes) in [
        (
            "quan-ngon.php.jpg",
            &b"<!DOCTYPE html><html><script>x</script></html>"[..],
        ),
        ("anh.gif", &b"GIF89a\x01\x00\x01\x00\x00\x00\x00;"[..]),
        (
            "anh.svg",
            &b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"[..],
        ),
        ("rong.png", &b""[..]),
    ] {
        let res = upload(
            &app,
            &admin.token,
            &id,
            &[Part::photo(filename, "image/jpeg", bytes)],
        )
        .await;
        assert_photo_error(&res, "unsupported_type");
    }
    assert!(stored_files(&app).is_empty(), "{:?}", stored_files(&app));
}

#[sqlx::test]
async fn missing_or_extra_parts_are_rejected(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;

    // No part at all.
    let res = upload(&app, &admin.token, &id, &[]).await;
    assert_photo_error(&res, "required");

    // A part under another name.
    let other = Part {
        name: "file",
        filename: Some("anh.png"),
        content_type: "image/png",
        data: &TINY_PNG,
    };
    let res = upload(&app, &admin.token, &id, &[other]).await;
    assert_error(&res, StatusCode::BAD_REQUEST, "invalid_multipart");

    // Two photos.
    let photo = || Part::photo("anh.png", "image/png", &TINY_PNG);
    let res = upload(&app, &admin.token, &id, &[photo(), photo()]).await;
    assert_error(&res, StatusCode::BAD_REQUEST, "invalid_multipart");

    // Not multipart at all.
    let res = app
        .put(&photo_path(&id))
        .bearer(&admin.token)
        .json(&json!({ "photo": "x" }))
        .send()
        .await;
    assert_error(&res, StatusCode::BAD_REQUEST, "invalid_multipart");

    assert!(stored_files(&app).is_empty(), "{:?}", stored_files(&app));
    assert_eq!(
        get_place(&app, &admin.token, &id).await.body["photo_url"],
        Value::Null
    );
}

#[sqlx::test]
async fn upload_to_unknown_place_is_404_and_leaves_no_file(pool: PgPool) {
    let (app, admin, _) = setup(&pool).await;

    for id in [Uuid::new_v4().to_string(), "not-a-uuid".to_owned()] {
        let res = upload_png(&app, &admin.token, &id).await;
        assert_error(&res, StatusCode::NOT_FOUND, "not_found");
        let res = app
            .delete(&photo_path(&id))
            .bearer(&admin.token)
            .send()
            .await;
        assert_error(&res, StatusCode::NOT_FOUND, "not_found");
    }
    assert!(stored_files(&app).is_empty(), "{:?}", stored_files(&app));
}

#[sqlx::test]
async fn concurrent_uploads_leave_exactly_the_winning_file(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;
    let first = upload_png(&app, &admin.token, &id).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.text);

    // A few rounds, so the two uploads really overlap at least once.
    for _ in 0..3 {
        let png = [Part::photo("a.png", "image/png", &TINY_PNG)];
        let jpg = [Part::photo("b.jpg", "image/jpeg", &TINY_JPG)];
        let (a, b) = tokio::join!(
            upload(&app, &admin.token, &id, &png),
            upload(&app, &admin.token, &id, &jpg),
        );
        assert_eq!(a.status, StatusCode::OK, "{}", a.text);
        assert_eq!(b.status, StatusCode::OK, "{}", b.text);
        let a = file_of(&a.body["photo_url"], "png");
        let b = file_of(&b.body["photo_url"], "jpg");

        let url = get_place(&app, &admin.token, &id).await.body["photo_url"].clone();
        let winner = url
            .as_str()
            .and_then(|url| url.strip_prefix("/media/places/"))
            .expect("place has a photo")
            .to_owned();
        assert!(
            winner == a || winner == b,
            "{winner} is neither {a} nor {b}"
        );
        // Exactly the file the database points at: the loser's file and
        // every earlier photo are gone, and no temporary file is left.
        assert_eq!(stored_files(&app), vec![winner.clone()]);
        let media = app.get(&format!("/media/places/{winner}")).send().await;
        assert_eq!(media.status, StatusCode::OK);
    }
}

#[sqlx::test]
async fn replacing_photo_deletes_old_file(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;
    let old = upload_png(&app, &admin.token, &id).await;
    let old = file_of(&old.body["photo_url"], "png");

    let new = upload(
        &app,
        &admin.token,
        &id,
        &[Part::photo("moi.jpg", "image/jpeg", &TINY_JPG)],
    )
    .await;
    assert_eq!(new.status, StatusCode::OK, "{}", new.text);
    let new = file_of(&new.body["photo_url"], "jpg");
    assert_ne!(old, new);

    assert_eq!(stored_files(&app), vec![new.clone()]);
    let gone = app.get(&format!("/media/places/{old}")).send().await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    let served = app.get(&format!("/media/places/{new}")).send().await;
    assert_eq!(served.status, StatusCode::OK);
}

#[sqlx::test]
async fn delete_photo_removes_file_and_url(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;
    let uploaded = upload_png(&app, &admin.token, &id).await;
    let name = file_of(&uploaded.body["photo_url"], "png");

    let res = app
        .delete(&photo_path(&id))
        .bearer(&admin.token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(
        res.headers
            .get(header::CACHE_CONTROL)
            .expect("cache-control"),
        "no-store"
    );
    assert_eq!(res.body["id"], id.as_str());
    assert_eq!(res.body["photo_url"], Value::Null);
    assert_eq!(res.body["name"], "Cà phê Mây");
    assert!(stored_files(&app).is_empty(), "{:?}", stored_files(&app));
    assert_eq!(
        get_place(&app, &admin.token, &id).await.body["photo_url"],
        Value::Null
    );
    let gone = app.get(&format!("/media/places/{name}")).send().await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);

    // Deleting again changes nothing.
    let again = app
        .delete(&photo_path(&id))
        .bearer(&admin.token)
        .send()
        .await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text);
    assert_eq!(again.body["photo_url"], Value::Null);
}

#[sqlx::test]
async fn non_admin_cannot_upload(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;
    let binh = user(&app, "binh@example.com").await;

    // 403 before the body is read: even an oversized body gets 403, not 413.
    let big = png_of_len(3 * 1024 * 1024);
    let res = upload(
        &app,
        &binh.token,
        &id,
        &[Part::photo("anh.png", "image/png", &big)],
    )
    .await;
    assert_error(&res, StatusCode::FORBIDDEN, "forbidden");
    let res = upload_png(&app, &binh.token, &id).await;
    assert_error(&res, StatusCode::FORBIDDEN, "forbidden");
    let res = app
        .delete(&photo_path(&id))
        .bearer(&binh.token)
        .send()
        .await;
    assert_error(&res, StatusCode::FORBIDDEN, "forbidden");

    // Without a token: 401.
    let res = app
        .put(&photo_path(&id))
        .multipart(&[Part::photo("anh.png", "image/png", &TINY_PNG)])
        .send()
        .await;
    assert_error(&res, StatusCode::UNAUTHORIZED, "unauthorized");
    let res = app.delete(&photo_path(&id)).send().await;
    assert_error(&res, StatusCode::UNAUTHORIZED, "unauthorized");

    assert!(stored_files(&app).is_empty(), "{:?}", stored_files(&app));
    assert_eq!(
        get_place(&app, &admin.token, &id).await.body["photo_url"],
        Value::Null
    );
}

#[sqlx::test]
async fn media_rejects_path_traversal(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;
    // A real photo, so `places/` exists, and a file next to it that must
    // stay unreachable.
    let res = upload_png(&app, &admin.token, &id).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let secret = app.state.config.upload_dir.join("secret.txt");
    std::fs::write(&secret, b"CANARYSECRET").expect("write secret");

    for path in [
        "/media/places/..%2Fsecret.txt",
        "/media/places/..%2F..%2Fetc%2Fpasswd",
        "/media/places/%2e%2e/secret.txt",
        "/media/places/%2e%2e%2fsecret.txt",
        "/media/places/..%5Csecret.txt",
        "/media/places/../secret.txt",
        "/media/places/",
        "/media/places",
    ] {
        let res = app.get(path).send().await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{path}: {}", res.text);
        assert!(!res.text.contains("CANARYSECRET"), "{path} leaks the file");
    }
}

/// Review: the route's own body limit (2 MiB + 16 KiB), not the handler's
/// byte count, rejects this body: the photo part is exactly 2 MiB (allowed),
/// but a 64 KiB preamble before the first boundary pushes the whole body
/// past the limit. Axum's multipart error must still be a JSON 413.
#[sqlx::test]
async fn body_over_the_route_limit_with_an_allowed_photo_is_413_json(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;
    let photo = png_of_len(MAX_PHOTO_BYTES);
    let (content_type, parts) =
        crate::common::multipart_body(&[Part::photo("anh.png", "image/png", &photo)]);
    let mut body = vec![b'x'; 64 * 1024];
    body.extend_from_slice(b"\r\n");
    body.extend_from_slice(&parts);

    let res = app
        .put(&photo_path(&id))
        .bearer(&admin.token)
        .header(header::CONTENT_TYPE.as_str(), &content_type)
        .body(body)
        .send()
        .await;
    assert_error(&res, StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large");
    assert!(stored_files(&app).is_empty(), "{:?}", stored_files(&app));
}

/// Review: a rejected upload leaves the current photo and its file alone.
#[sqlx::test]
async fn rejected_upload_keeps_the_existing_photo(pool: PgPool) {
    let (app, admin, id) = setup(&pool).await;
    let res = upload_png(&app, &admin.token, &id).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let url = res.body["photo_url"].clone();
    let name = file_of(&url, "png");

    let res = upload(
        &app,
        &admin.token,
        &id,
        &[Part::photo("x.jpg", "image/jpeg", b"<html></html>")],
    )
    .await;
    assert_photo_error(&res, "unsupported_type");

    let too_big = png_of_len(MAX_PHOTO_BYTES + 1);
    let res = upload(
        &app,
        &admin.token,
        &id,
        &[Part::photo("lon.png", "image/png", &too_big)],
    )
    .await;
    assert_error(&res, StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large");

    assert_eq!(
        get_place(&app, &admin.token, &id).await.body["photo_url"],
        url
    );
    assert_eq!(stored_files(&app), [name.as_str()]);
    let res = app.get(&format!("/media/places/{name}")).send().await;
    assert_eq!(res.status, StatusCode::OK);
}
