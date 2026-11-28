//! The stored keyword dictionary (seed, repository, in-memory store) and the
//! privacy-preserving list of unrecognised phrases (P15, P19, P20).

use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::text_analysis::domain::{
    KeywordFilter, KeywordKind, KeywordRepoError, KeywordRepository, NewKeyword, Phrase,
    UnrecognizedRecord, UnrecognizedRepository, WishAnalysis,
};
use datenaow::modules::text_analysis::infrastructure::{
    PgKeywordRepository, PgUnrecognizedRepository,
};
use datenaow::shared::pagination::Page;
use datenaow::state::TextAnalysisService;

use crate::common::TestApp;

/// Rows seeded by `20261126000002_create_keywords.sql` (Appendix A), per kind.
const SEED_COUNTS: [(&str, i64); 6] = [
    ("gift", 26),
    ("context", 20),
    ("intensity", 9),
    ("negation", 13),
    ("stopword", 50),
    ("alias", 15),
];

fn text_analysis(pool: PgPool) -> TextAnalysisService {
    TestApp::new(pool).state.text_analysis.clone()
}

fn gift(phrase: &str, name: &str, tags: &[&str]) -> NewKeyword {
    let tags: Vec<String> = tags.iter().map(|t| (*t).to_owned()).collect();
    NewKeyword::validate(KeywordKind::Gift, phrase, Some(name), &tags, None).expect("valid gift")
}

fn names(analysis: &WishAnalysis) -> Vec<&str> {
    analysis
        .items
        .iter()
        .map(|item| item.gift_name.as_str())
        .collect()
}

fn first_page() -> Page {
    Page::new(None, None).expect("default page")
}

async fn unrecognized_phrases(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar::<_, String>("SELECT phrase FROM unrecognized_keywords ORDER BY phrase")
        .fetch_all(pool)
        .await
        .expect("read unrecognized phrases")
}

async fn user_count(pool: &PgPool, phrase: &str) -> i64 {
    sqlx::query_scalar::<_, i64>(
        "SELECT count(u.user_key) FROM unrecognized_keywords k
         LEFT JOIN unrecognized_keyword_users u ON u.keyword_id = k.id
         WHERE k.phrase = $1",
    )
    .bind(phrase)
    .fetch_one(pool)
    .await
    .expect("count users of phrase")
}

async fn user_keys(pool: &PgPool, phrase: &str) -> Vec<Vec<u8>> {
    sqlx::query_scalar::<_, Vec<u8>>(
        "SELECT u.user_key FROM unrecognized_keyword_users u
         JOIN unrecognized_keywords k ON k.id = u.keyword_id
         WHERE k.phrase = $1",
    )
    .bind(phrase)
    .fetch_all(pool)
    .await
    .expect("read user keys")
}

#[sqlx::test]
async fn seed_has_the_appendix_a_entries(pool: PgPool) {
    for (kind, expected) in SEED_COUNTS {
        let count = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM keywords WHERE kind = $1")
            .bind(kind)
            .fetch_one(&pool)
            .await
            .expect("count keywords");
        assert_eq!(count, expected, "{kind}");
    }
}

#[sqlx::test]
async fn seed_rows_are_valid_and_stored_normalised(pool: PgPool) {
    let rows = sqlx::query_as::<_, (String, String, Option<String>, Vec<String>, Option<String>)>(
        "SELECT kind, phrase, gift_name, tags, replacement FROM keywords",
    )
    .fetch_all(&pool)
    .await
    .expect("read keywords");
    assert_eq!(rows.len(), 133);

    for (kind, phrase, gift_name, tags, replacement) in rows {
        let parsed_kind: KeywordKind = kind.parse().expect("known kind");
        let keyword = NewKeyword::validate(
            parsed_kind,
            &phrase,
            gift_name.as_deref(),
            &tags,
            replacement.as_deref(),
        )
        .unwrap_or_else(|errors| panic!("{kind} {phrase:?} is invalid: {errors:?}"));
        // Stored exactly in the form the analyser matches.
        assert_eq!(keyword.phrase.as_str(), phrase, "phrase {phrase:?}");
        assert_eq!(keyword.gift_name, gift_name, "gift_name of {phrase:?}");
        assert_eq!(keyword.tags, tags, "tags of {phrase:?}");
        assert_eq!(
            keyword.replacement.as_ref().map(Phrase::as_str),
            replacement.as_deref(),
            "replacement of {phrase:?}"
        );
    }

    let loaded = PgKeywordRepository::new(pool)
        .load_all()
        .await
        .expect("load_all");
    assert_eq!(loaded.len(), 133);
}

#[sqlx::test]
async fn seed_dictionary_is_loaded_and_analyses_spec_example(pool: PgPool) {
    let analysis = text_analysis(pool);

    let a = analysis
        .analyze_wish("Dạo này mệt quá, rất muốn có hộp nến thơm tầm 300k")
        .await
        .expect("analyse");

    assert_eq!(names(&a), ["Nến thơm"]);
    assert_eq!(a.price_vnd, Some(300_000));
    assert!(a.very_wanted);
    assert!(a.context_tags.contains("thư giãn"));
}

#[sqlx::test]
async fn seed_reads_negations_teencode_and_intensity(pool: PgPool) {
    let analysis = text_analysis(pool);

    // DECISIONS #24: none of these is a wish.
    for text in [
        "ko can son",
        "không thèm son",
        "đừng mua hoa",
        "chả cần son",
    ] {
        let a = analysis.analyze_wish(text).await.expect("analyse");
        assert!(a.items.is_empty(), "{text}: {:?}", names(&a));
    }

    let a = analysis.analyze_wish("mun lam son").await.expect("analyse");
    assert_eq!(names(&a), ["Son"]);
    assert!(a.very_wanted);
}

#[sqlx::test]
async fn note_analysis_uses_the_seed(pool: PgPool) {
    let analysis = text_analysis(pool);

    let n = analysis
        .analyze_note("ghét nến thơm, mê đồ ngọt")
        .await
        .expect("analyse");

    assert!(n.disliked_tags.contains("mùi hương"));
    assert!(n.liked_tags.contains("đồ ngọt"));
}

#[sqlx::test]
async fn create_keyword_with_same_kind_and_phrase_returns_exists(pool: PgPool) {
    let repo = PgKeywordRepository::new(pool);

    let err = repo
        .create(gift(" SON ", "Son", &["làm đẹp"]))
        .await
        .expect_err("son is seeded");
    assert!(matches!(err, KeywordRepoError::Exists), "{err:?}");

    // Same phrase, other kind: allowed.
    let context = NewKeyword::validate(
        KeywordKind::Context,
        "son",
        None,
        &["làm đẹp".to_owned()],
        None,
    )
    .expect("valid context");
    let created = repo.create(context).await.expect("create context");
    assert_eq!(created.kind, KeywordKind::Context);
    assert_eq!(created.phrase.as_str(), "son");
}

#[sqlx::test]
async fn update_and_delete_keyword(pool: PgPool) {
    let repo = PgKeywordRepository::new(pool);
    let created = repo
        .create(gift("nến sáp ong", "Nến sáp ong", &["thư giãn"]))
        .await
        .expect("create");

    let updated = repo
        .update(created.id, gift("nến sáp", "Nến sáp", &["mùi hương"]))
        .await
        .expect("update");
    assert_eq!(updated.id, created.id);
    assert_eq!(updated.phrase.as_str(), "nến sáp");
    assert_eq!(updated.tags, ["mùi hương"]);

    let err = repo
        .update(created.id, gift("son", "Son", &[]))
        .await
        .expect_err("son is seeded");
    assert!(matches!(err, KeywordRepoError::Exists), "{err:?}");
    let err = repo
        .update(Uuid::nil(), gift("nến sáp", "Nến sáp", &[]))
        .await
        .expect_err("unknown id");
    assert!(matches!(err, KeywordRepoError::NotFound), "{err:?}");

    assert!(repo.delete(created.id).await.expect("delete"));
    assert!(!repo.delete(created.id).await.expect("delete again"));
}

#[sqlx::test]
async fn list_filters_by_kind_and_prefix_and_paginates(pool: PgPool) {
    let repo = PgKeywordRepository::new(pool);

    let filter = KeywordFilter {
        kind: Some(KeywordKind::Gift),
        prefix: Some("son".to_owned()),
    };
    let (items, total) = repo.list(&filter, first_page()).await.expect("list");
    assert_eq!(total, 2);
    let phrases: Vec<&str> = items.iter().map(|k| k.phrase.as_str()).collect();
    assert_eq!(phrases, ["son", "son môi"]);

    // `%` and `_` are plain characters, not LIKE wildcards.
    let filter = KeywordFilter {
        kind: None,
        prefix: Some("%".to_owned()),
    };
    let (items, total) = repo.list(&filter, first_page()).await.expect("list");
    assert_eq!((items.len(), total), (0, 0));

    let filter = KeywordFilter {
        kind: Some(KeywordKind::Stopword),
        prefix: None,
    };
    let page_two = Page::new(Some(2), Some(20)).expect("page 2");
    let (items, total) = repo.list(&filter, page_two).await.expect("list");
    assert_eq!(total, 50);
    assert_eq!(items.len(), 20);
    let page_three = Page::new(Some(3), Some(20)).expect("page 3");
    let (items, _) = repo.list(&filter, page_three).await.expect("list");
    assert_eq!(items.len(), 10);
}

#[sqlx::test]
async fn creating_keyword_removes_matching_unrecognized_entry(pool: PgPool) {
    let analysis = text_analysis(pool.clone());
    analysis
        .record_unrecognized(Uuid::from_u128(1), "muốn nến sáp ong")
        .await;
    assert_eq!(unrecognized_phrases(&pool).await, ["nến sáp ong"]);

    PgKeywordRepository::new(pool.clone())
        .create(gift("nến sáp ong", "Nến sáp ong", &["thư giãn"]))
        .await
        .expect("create");

    assert!(unrecognized_phrases(&pool).await.is_empty());
}

#[sqlx::test]
async fn invalidate_makes_next_snapshot_see_new_keyword(pool: PgPool) {
    let analysis = text_analysis(pool.clone());
    let before = analysis.analyze_wish("muốn nến sáp ong").await.expect("a");
    assert!(before.items.is_empty());

    PgKeywordRepository::new(pool)
        .create(gift("nến sáp ong", "Nến sáp ong", &["thư giãn"]))
        .await
        .expect("create");
    // Still the cached dictionary until it is invalidated.
    let cached = analysis.analyze_wish("muốn nến sáp ong").await.expect("a");
    assert!(cached.items.is_empty());

    analysis.dictionary().invalidate();

    let after = analysis.analyze_wish("muốn nến sáp ong").await.expect("a");
    assert_eq!(names(&after), ["Nến sáp ong"]);
}

#[sqlx::test]
async fn record_counts_distinct_users_not_saves(pool: PgPool) {
    let analysis = text_analysis(pool.clone());
    let an = Uuid::from_u128(1);
    for _ in 0..5 {
        analysis.record_unrecognized(an, "muốn nến sáp ong").await;
    }
    assert_eq!(user_count(&pool, "nến sáp ong").await, 1);

    analysis
        .record_unrecognized(Uuid::from_u128(2), "Muốn NẾN SÁP ONG!")
        .await;
    analysis
        .record_unrecognized(Uuid::from_u128(3), "mun nến sáp ong")
        .await;
    assert_eq!(user_count(&pool, "nến sáp ong").await, 3);

    let (entries, total) = PgUnrecognizedRepository::new(pool)
        .list_visible(first_page())
        .await
        .expect("list visible");
    assert_eq!(total, 1);
    assert_eq!(entries[0].phrase, "nến sáp ong");
    assert_eq!(entries[0].user_count, 3);
}

#[sqlx::test]
async fn list_visible_hides_phrases_below_three_users(pool: PgPool) {
    let analysis = text_analysis(pool.clone());
    for user in 1..=3 {
        analysis
            .record_unrecognized(Uuid::from_u128(user), "muốn nến sáp ong")
            .await;
    }
    for user in 1..=4 {
        analysis
            .record_unrecognized(Uuid::from_u128(user), "thích len lông cừu")
            .await;
    }
    analysis
        .record_unrecognized(Uuid::from_u128(9), "mình bị trầm cảm")
        .await;
    analysis
        .record_unrecognized(Uuid::from_u128(9), "muốn gối ôm")
        .await;
    analysis
        .record_unrecognized(Uuid::from_u128(8), "muốn gối ôm")
        .await;

    let repo = PgUnrecognizedRepository::new(pool);
    let (entries, total) = repo.list_visible(first_page()).await.expect("list visible");

    let listed: Vec<(&str, i64)> = entries
        .iter()
        .map(|e| (e.phrase.as_str(), e.user_count))
        .collect();
    // Most users first.
    assert_eq!(listed, [("len lông cừu", 4), ("nến sáp ong", 3)]);
    assert_eq!(total, 2);

    let id = entries[1].id;
    assert!(repo.delete(id).await.expect("delete"));
    assert!(!repo.delete(id).await.expect("delete again"));
    let (_, total) = repo.list_visible(first_page()).await.expect("list visible");
    assert_eq!(total, 1);
}

#[sqlx::test]
async fn user_key_differs_per_phrase_for_same_user(pool: PgPool) {
    let analysis = text_analysis(pool.clone());
    let an = Uuid::from_u128(1);
    analysis.record_unrecognized(an, "muốn nến sáp ong").await;
    analysis.record_unrecognized(an, "muốn gối ôm").await;
    analysis
        .record_unrecognized(Uuid::from_u128(2), "muốn gối ôm")
        .await;

    let first = user_keys(&pool, "nến sáp ong").await;
    let second = user_keys(&pool, "gối ôm").await;
    assert_eq!(first.len(), 1);
    assert_eq!(second.len(), 2);
    assert!(!second.contains(&first[0]));
}

#[sqlx::test]
async fn tables_never_store_user_id_or_sentence(pool: PgPool) {
    let analysis = text_analysis(pool.clone());
    let user_id = Uuid::from_u128(0x0193_5c4e_7a1b_7c3d_9e8f_1a2b_3c4d_5e6f);
    let sentence = "CANARY muốn nến sáp ong, mình bị đau dạ dày mãn tính lắm";
    analysis.record_unrecognized(user_id, sentence).await;

    let phrases = unrecognized_phrases(&pool).await;
    assert_eq!(phrases, ["canary", "nến sáp ong"]);

    // Every column of both tables, as text.
    let dump: Vec<String> = sqlx::query_scalar(
        "SELECT concat_ws('|', k.id::text, k.phrase, k.created_at::text,
                          u.keyword_id::text, encode(u.user_key, 'hex'))
         FROM unrecognized_keywords k
         LEFT JOIN unrecognized_keyword_users u ON u.keyword_id = k.id",
    )
    .fetch_all(&pool)
    .await
    .expect("dump tables");
    let hyphenated = user_id.to_string();
    let simple = user_id.simple().to_string();
    for row in &dump {
        assert!(!row.contains(&hyphenated), "{row}");
        assert!(!row.contains(&simple), "{row}");
        assert!(!row.contains("đau dạ dày"), "{row}");
        assert!(!row.to_lowercase().contains("canary muốn"), "{row}");
    }
    let raw_matches = sqlx::query_scalar::<_, i64>(
        "SELECT count(*) FROM unrecognized_keyword_users WHERE position($1 IN user_key) > 0",
    )
    .bind(user_id.as_bytes().as_slice())
    .fetch_one(&pool)
    .await
    .expect("search raw user id");
    assert_eq!(raw_matches, 0);
}

#[sqlx::test]
async fn phrases_of_one_text_cannot_be_grouped_by_id_or_time(pool: PgPool) {
    // A uuidv7 id or a precise timestamp would show which phrases were
    // written together, i.e. come from one sentence (P15, I1).
    let analysis = text_analysis(pool.clone());
    analysis
        .record_unrecognized(Uuid::from_u128(1), "CANARY muốn nến sáp ong")
        .await;
    let phrases = unrecognized_phrases(&pool).await;
    assert_eq!(phrases, ["canary", "nến sáp ong"]);

    let rows = sqlx::query_as::<_, (String, i32, bool)>(
        "SELECT phrase,
                uuid_extract_version(id)::int4,
                created_at = date_trunc('day', created_at, 'UTC')
         FROM unrecognized_keywords",
    )
    .fetch_all(&pool)
    .await
    .expect("read ids and timestamps");
    assert_eq!(rows.len(), phrases.len());
    for (phrase, version, at_midnight_utc) in rows {
        assert_eq!(version, 4, "id of {phrase:?} must be random (v4)");
        assert!(
            at_midnight_utc,
            "created_at of {phrase:?} must be day precision"
        );
    }
}

#[sqlx::test]
async fn record_prunes_phrases_below_threshold_older_than_90_days(pool: PgPool) {
    let analysis = text_analysis(pool.clone());
    analysis
        .record_unrecognized(Uuid::from_u128(9), "mình bị trầm cảm")
        .await;
    for user in 1..=3 {
        analysis
            .record_unrecognized(Uuid::from_u128(user), "muốn nến sáp ong")
            .await;
    }
    analysis
        .record_unrecognized(Uuid::from_u128(8), "muốn gối ôm")
        .await;
    // "trầm cảm" and "nến sáp ong" are 91 days old, "gối ôm" 89 days.
    sqlx::query(
        "UPDATE unrecognized_keywords SET created_at = now() - interval '91 days'
         WHERE phrase IN ('trầm cảm', 'nến sáp ong')",
    )
    .execute(&pool)
    .await
    .expect("age phrases");
    sqlx::query(
        "UPDATE unrecognized_keywords SET created_at = now() - interval '89 days'
         WHERE phrase = 'gối ôm'",
    )
    .execute(&pool)
    .await
    .expect("age phrase");

    analysis
        .record_unrecognized(Uuid::from_u128(7), "thích len lông cừu")
        .await;

    assert_eq!(
        unrecognized_phrases(&pool).await,
        ["gối ôm", "len lông cừu", "nến sáp ong"]
    );
    // Deleting a phrase also deletes its user rows.
    let orphans = sqlx::query_scalar::<_, i64>(
        "SELECT count(*) FROM unrecognized_keyword_users u
         WHERE NOT EXISTS (SELECT 1 FROM unrecognized_keywords k WHERE k.id = u.keyword_id)",
    )
    .fetch_one(&pool)
    .await
    .expect("count orphans");
    assert_eq!(orphans, 0);
}

#[sqlx::test]
async fn invalid_stored_keyword_is_skipped_on_load(pool: PgPool) {
    // Passes the table CHECKs but not the domain rules (digits in a phrase).
    sqlx::query("INSERT INTO keywords (kind, phrase) VALUES ('stopword', 'iphone 15')")
        .execute(&pool)
        .await
        .expect("insert invalid row");

    let loaded = PgKeywordRepository::new(pool.clone())
        .load_all()
        .await
        .expect("load_all still works");
    assert_eq!(loaded.len(), 133);
    assert!(loaded.iter().all(|k| k.phrase.as_str() != "iphone 15"));

    let a = text_analysis(pool)
        .analyze_wish("muốn son 300k")
        .await
        .expect("analysis still works");
    assert_eq!(names(&a), ["Son"]);
}

#[sqlx::test]
async fn updating_keyword_removes_matching_unrecognized_entry(pool: PgPool) {
    let analysis = text_analysis(pool.clone());
    analysis
        .record_unrecognized(Uuid::from_u128(1), "muốn gối ôm")
        .await;
    let repo = PgKeywordRepository::new(pool.clone());
    let created = repo
        .create(gift("nến sáp ong", "Nến sáp ong", &[]))
        .await
        .expect("create");
    assert_eq!(unrecognized_phrases(&pool).await, ["gối ôm"]);

    repo.update(created.id, gift("gối ôm", "Gối ôm", &["dễ thương"]))
        .await
        .expect("update");

    assert!(unrecognized_phrases(&pool).await.is_empty());
}

#[sqlx::test]
async fn creating_accented_keyword_also_removes_its_unaccented_entry(pool: PgPool) {
    // The dictionary matches an accented keyword from unaccented input too,
    // so "goi om" is recognised once "gối ôm" exists (M1).
    let unrecognized = PgUnrecognizedRepository::new(pool.clone());
    let records: Vec<UnrecognizedRecord> = ["gối ôm", "goi om", "len lông cừu", "len long cuu"]
        .into_iter()
        .flat_map(|phrase| {
            (1..=3u8).map(move |user| UnrecognizedRecord {
                phrase: phrase.to_owned(),
                user_key: [user; 32],
            })
        })
        .collect();
    unrecognized.record(&records).await.expect("record");
    for phrase in ["gối ôm", "goi om", "len lông cừu", "len long cuu"] {
        assert_eq!(user_count(&pool, phrase).await, 3, "{phrase}");
    }

    let repo = PgKeywordRepository::new(pool.clone());
    repo.create(gift("gối ôm", "Gối ôm", &["dễ thương"]))
        .await
        .expect("create accented");
    assert_eq!(
        unrecognized_phrases(&pool).await,
        ["len long cuu", "len lông cừu"]
    );

    // An unaccented keyword does not match accented input, so the accented
    // variant stays in the list.
    repo.create(gift("len long cuu", "Len lông cừu", &["dễ thương"]))
        .await
        .expect("create unaccented");
    assert_eq!(unrecognized_phrases(&pool).await, ["len lông cừu"]);
}

#[sqlx::test]
async fn record_accepts_a_phrase_repeated_in_one_batch(pool: PgPool) {
    let repo = PgUnrecognizedRepository::new(pool.clone());
    let record = |user: u8| UnrecognizedRecord {
        phrase: "gối ôm".to_owned(),
        user_key: [user; 32],
    };

    repo.record(&[record(1), record(1), record(2)])
        .await
        .expect("record");

    assert_eq!(unrecognized_phrases(&pool).await, ["gối ôm"]);
    assert_eq!(user_count(&pool, "gối ôm").await, 2);
}

#[sqlx::test]
async fn concurrent_records_of_a_new_phrase_keep_one_row(pool: PgPool) {
    let analysis = text_analysis(pool.clone());
    // Load the dictionary first so both calls go straight to storage.
    analysis.analyze_wish("son").await.expect("warm");

    tokio::join!(
        analysis.record_unrecognized(Uuid::from_u128(1), "muốn gối ôm"),
        analysis.record_unrecognized(Uuid::from_u128(2), "muốn gối ôm"),
    );

    assert_eq!(unrecognized_phrases(&pool).await, ["gối ôm"]);
    assert_eq!(user_count(&pool, "gối ôm").await, 2);
}

#[sqlx::test]
async fn prune_deletes_old_phrase_with_two_users(pool: PgPool) {
    let analysis = text_analysis(pool.clone());
    for user in 1..=2 {
        analysis
            .record_unrecognized(Uuid::from_u128(user), "muốn gối ôm")
            .await;
    }
    sqlx::query("UPDATE unrecognized_keywords SET created_at = now() - interval '91 days'")
        .execute(&pool)
        .await
        .expect("age phrase");

    analysis
        .record_unrecognized(Uuid::from_u128(3), "muốn nến sáp ong")
        .await;

    assert_eq!(unrecognized_phrases(&pool).await, ["nến sáp ong"]);
}
