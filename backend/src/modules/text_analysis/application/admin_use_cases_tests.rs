//! Unit tests of the six admin use cases (plan 2 Task 9) on recording fakes:
//! the admin check runs before anything else, input is validated before
//! storage, and every successful keyword edit invalidates the dictionary.

use std::sync::Arc;

use uuid::Uuid;

use crate::modules::text_analysis::application::TextAnalysisError;
use crate::modules::text_analysis::application::create_keyword::{
    CreateKeywordCommand, CreateKeywordHandler, KeywordInput,
};
use crate::modules::text_analysis::application::delete_keyword::{
    DeleteKeywordCommand, DeleteKeywordHandler,
};
use crate::modules::text_analysis::application::dismiss_unrecognized::{
    DismissUnrecognizedCommand, DismissUnrecognizedHandler,
};
use crate::modules::text_analysis::application::list_gift_names::{
    ListGiftNamesHandler, ListGiftNamesQuery,
};
use crate::modules::text_analysis::application::list_keywords::{
    ListKeywordsHandler, ListKeywordsQuery,
};
use crate::modules::text_analysis::application::list_unrecognized::{
    ListUnrecognizedHandler, ListUnrecognizedQuery,
};
use crate::modules::text_analysis::application::services::DictionaryStore;
use crate::modules::text_analysis::application::test_support::{
    FakeKeywords, RecordingKeywords, RecordingUnrecognized,
};
use crate::modules::text_analysis::application::update_keyword::{
    UpdateKeywordCommand, UpdateKeywordHandler,
};
use crate::modules::text_analysis::domain::{KeywordKind, KeywordRepoError, NewKeyword};
use crate::shared::actor::{Actor, Role};

type Keywords = Arc<RecordingKeywords>;
type Dictionary = Arc<DictionaryStore<Keywords>>;

fn actor(role: Role) -> Actor {
    Actor {
        user_id: Uuid::from_u128(5),
        role,
    }
}

fn input(kind: &str, phrase: &str) -> KeywordInput {
    KeywordInput {
        kind: kind.to_owned(),
        phrase: phrase.to_owned(),
        gift_name: None,
        tags: Vec::new(),
        replacement: None,
    }
}

fn list_query(actor: Actor) -> ListKeywordsQuery {
    ListKeywordsQuery {
        actor,
        kind: None,
        q: None,
        page: None,
        per_page: None,
    }
}

/// A dictionary over `keywords`, already loaded once.
async fn loaded_dictionary(keywords: &Keywords) -> Dictionary {
    let dictionary = Arc::new(DictionaryStore::new(keywords.clone()));
    dictionary.snapshot().await.expect("load");
    dictionary
}

/// How many times the dictionary was loaded from the repository.
fn loads(keywords: &Keywords) -> usize {
    keywords
        .calls()
        .iter()
        .filter(|call| **call == "load_all")
        .count()
}

/// Was the dictionary invalidated since it was last loaded? Loads it again
/// if so.
async fn reloads(keywords: &Keywords, dictionary: &Dictionary) -> bool {
    let before = loads(keywords);
    dictionary.snapshot().await.expect("snapshot");
    loads(keywords) > before
}

fn assert_forbidden<T: std::fmt::Debug>(result: Result<T, TextAnalysisError>, label: &str) {
    match result {
        Err(TextAnalysisError::Forbidden) => {}
        other => panic!("{label}: expected Forbidden, got {other:?}"),
    }
}

#[tokio::test]
async fn every_admin_use_case_rejects_non_admin_actor() {
    let keywords = RecordingKeywords::new();
    keywords.delete_finds(true);
    let phrases = RecordingUnrecognized::new();
    phrases.delete_finds(true);
    let dictionary = loaded_dictionary(&keywords).await;
    let user = actor(Role::User);
    let id = Uuid::from_u128(9);

    assert_forbidden(
        ListKeywordsHandler::new(keywords.clone())
            .execute(list_query(user))
            .await,
        "list_keywords",
    );
    assert_forbidden(
        CreateKeywordHandler::new(keywords.clone(), dictionary.clone())
            .execute(CreateKeywordCommand {
                actor: user,
                input: input("stopword", "zzq"),
            })
            .await,
        "create_keyword",
    );
    assert_forbidden(
        UpdateKeywordHandler::new(keywords.clone(), dictionary.clone())
            .execute(UpdateKeywordCommand {
                actor: user,
                id,
                input: input("stopword", "zzq"),
            })
            .await,
        "update_keyword",
    );
    assert_forbidden(
        DeleteKeywordHandler::new(keywords.clone(), dictionary.clone())
            .execute(DeleteKeywordCommand { actor: user, id })
            .await,
        "delete_keyword",
    );
    assert_forbidden(
        ListUnrecognizedHandler::new(phrases.clone())
            .execute(ListUnrecognizedQuery {
                actor: user,
                page: None,
                per_page: None,
            })
            .await,
        "list_unrecognized",
    );
    assert_forbidden(
        DismissUnrecognizedHandler::new(phrases.clone())
            .execute(DismissUnrecognizedCommand { actor: user, id })
            .await,
        "dismiss_unrecognized",
    );

    // No repository method ran except the initial dictionary load.
    assert_eq!(keywords.calls(), ["load_all"]);
    assert!(phrases.calls().is_empty());
    // Nothing invalidated the dictionary.
    assert!(!reloads(&keywords, &dictionary).await);

    // Invalid input from a non-admin is still Forbidden, not Validation.
    assert_forbidden(
        CreateKeywordHandler::new(keywords.clone(), dictionary.clone())
            .execute(CreateKeywordCommand {
                actor: user,
                input: input("robot", ""),
            })
            .await,
        "create_keyword with invalid input",
    );
    assert_forbidden(
        ListKeywordsHandler::new(keywords.clone())
            .execute(ListKeywordsQuery {
                page: Some("abc".to_owned()),
                ..list_query(user)
            })
            .await,
        "list_keywords with invalid page",
    );
}

#[tokio::test]
async fn create_validates_before_storing_and_invalidates_after() {
    let keywords = RecordingKeywords::new();
    let dictionary = loaded_dictionary(&keywords).await;
    let handler = CreateKeywordHandler::new(keywords.clone(), dictionary.clone());
    let admin = actor(Role::Admin);

    let error = handler
        .execute(CreateKeywordCommand {
            actor: admin,
            input: input("gift", "nến sáp ong"),
        })
        .await
        .expect_err("gift without name");
    let TextAnalysisError::Validation(fields) = error else {
        panic!("expected Validation, got {error:?}");
    };
    assert_eq!(fields["gift_name"], ["required"]);

    for (kind, code) in [("robot", "invalid_choice"), ("  ", "required")] {
        let error = handler
            .execute(CreateKeywordCommand {
                actor: admin,
                input: input(kind, "zzq"),
            })
            .await
            .expect_err("bad kind");
        let TextAnalysisError::Validation(fields) = error else {
            panic!("expected Validation, got {error:?}");
        };
        assert_eq!(fields["kind"], [code]);
    }
    assert_eq!(keywords.calls(), ["load_all"], "nothing stored");
    assert!(!reloads(&keywords, &dictionary).await);

    let keyword = handler
        .execute(CreateKeywordCommand {
            actor: admin,
            input: KeywordInput {
                gift_name: Some(" Nến sáp ong ".to_owned()),
                tags: vec!["Thư  giãn".to_owned()],
                ..input("gift", " Nến Sáp ONG ")
            },
        })
        .await
        .expect("create");
    assert_eq!(keyword.kind, KeywordKind::Gift);
    assert_eq!(keyword.phrase.as_str(), "nến sáp ong");
    assert_eq!(keyword.gift_name.as_deref(), Some("Nến sáp ong"));
    assert_eq!(keyword.tags, ["thư giãn"]);
    assert!(reloads(&keywords, &dictionary).await, "invalidated");
}

#[tokio::test]
async fn failed_writes_do_not_invalidate() {
    let keywords = RecordingKeywords::new();
    let dictionary = loaded_dictionary(&keywords).await;
    let admin = actor(Role::Admin);
    let id = Uuid::from_u128(9);

    keywords.fail_next(KeywordRepoError::Exists);
    let error = CreateKeywordHandler::new(keywords.clone(), dictionary.clone())
        .execute(CreateKeywordCommand {
            actor: admin,
            input: input("stopword", "zzq"),
        })
        .await
        .expect_err("duplicate");
    assert!(
        matches!(error, TextAnalysisError::KeywordExists),
        "{error:?}"
    );

    let update = UpdateKeywordHandler::new(keywords.clone(), dictionary.clone());
    keywords.fail_next(KeywordRepoError::NotFound);
    let error = update
        .execute(UpdateKeywordCommand {
            actor: admin,
            id,
            input: input("stopword", "zzq"),
        })
        .await
        .expect_err("missing");
    assert!(matches!(error, TextAnalysisError::NotFound), "{error:?}");
    keywords.fail_next(KeywordRepoError::Exists);
    let error = update
        .execute(UpdateKeywordCommand {
            actor: admin,
            id,
            input: input("stopword", "zzq"),
        })
        .await
        .expect_err("duplicate");
    assert!(
        matches!(error, TextAnalysisError::KeywordExists),
        "{error:?}"
    );

    keywords.delete_finds(false);
    let delete = DeleteKeywordHandler::new(keywords.clone(), dictionary.clone());
    let error = delete
        .execute(DeleteKeywordCommand { actor: admin, id })
        .await
        .expect_err("missing");
    assert!(matches!(error, TextAnalysisError::NotFound), "{error:?}");

    // Validation, conflict and not-found failures: nothing was written.
    assert!(!reloads(&keywords, &dictionary).await);
}

/// A storage error may hide a commit whose reply was lost, so every write
/// use case invalidates the dictionary after one.
#[tokio::test]
async fn internal_write_errors_invalidate() {
    let keywords = RecordingKeywords::new();
    let dictionary = loaded_dictionary(&keywords).await;
    let admin = actor(Role::Admin);
    let id = Uuid::from_u128(9);

    keywords.fail_next(KeywordRepoError::Database("boom".into()));
    let error = CreateKeywordHandler::new(keywords.clone(), dictionary.clone())
        .execute(CreateKeywordCommand {
            actor: admin,
            input: input("stopword", "zzq"),
        })
        .await
        .expect_err("storage error");
    assert!(matches!(error, TextAnalysisError::Internal(_)), "{error:?}");
    assert!(reloads(&keywords, &dictionary).await, "create");

    keywords.fail_next(KeywordRepoError::Database("boom".into()));
    let error = UpdateKeywordHandler::new(keywords.clone(), dictionary.clone())
        .execute(UpdateKeywordCommand {
            actor: admin,
            id,
            input: input("stopword", "zzq"),
        })
        .await
        .expect_err("storage error");
    assert!(matches!(error, TextAnalysisError::Internal(_)), "{error:?}");
    assert!(reloads(&keywords, &dictionary).await, "update");

    keywords.fail_next(KeywordRepoError::Database("boom".into()));
    let error = DeleteKeywordHandler::new(keywords.clone(), dictionary.clone())
        .execute(DeleteKeywordCommand { actor: admin, id })
        .await
        .expect_err("storage error");
    assert!(matches!(error, TextAnalysisError::Internal(_)), "{error:?}");
    assert!(reloads(&keywords, &dictionary).await, "delete");
}

#[tokio::test]
async fn update_and_delete_invalidate_on_success() {
    let keywords = RecordingKeywords::new();
    let dictionary = loaded_dictionary(&keywords).await;
    let admin = actor(Role::Admin);
    let id = Uuid::from_u128(9);

    let keyword = UpdateKeywordHandler::new(keywords.clone(), dictionary.clone())
        .execute(UpdateKeywordCommand {
            actor: admin,
            id,
            input: KeywordInput {
                replacement: Some("không".to_owned()),
                ..input("alias", "KO")
            },
        })
        .await
        .expect("update");
    assert_eq!(keyword.id, id);
    assert_eq!(keyword.phrase.as_str(), "ko");
    assert!(reloads(&keywords, &dictionary).await);

    keywords.delete_finds(true);
    DeleteKeywordHandler::new(keywords.clone(), dictionary.clone())
        .execute(DeleteKeywordCommand { actor: admin, id })
        .await
        .expect("delete");
    assert!(reloads(&keywords, &dictionary).await);
}

#[tokio::test]
async fn list_keywords_normalises_filters_and_validates_page() {
    let keywords = RecordingKeywords::new();
    let handler = ListKeywordsHandler::new(keywords.clone());
    let admin = actor(Role::Admin);

    let paged = handler
        .execute(ListKeywordsQuery {
            kind: Some("context".to_owned()),
            q: Some("  ZZQ  ne\u{0302}\u{0301}n ".to_owned()),
            page: Some("2".to_owned()),
            per_page: Some("20".to_owned()),
            ..list_query(admin)
        })
        .await
        .expect("list");
    assert_eq!((paged.page, paged.per_page, paged.total), (2, 20, 0));
    handler
        .execute(ListKeywordsQuery {
            q: Some(" !! ".to_owned()),
            ..list_query(admin)
        })
        .await
        .expect("list");

    let filters = keywords.filters();
    assert_eq!(filters[0].0.kind, Some(KeywordKind::Context));
    assert_eq!(filters[0].0.prefix.as_deref(), Some("zzq nến"));
    assert_eq!((filters[0].1.page(), filters[0].1.per_page()), (2, 20));
    assert_eq!(filters[1].0.prefix, None, "blank q is no filter");
    assert_eq!((filters[1].1.page(), filters[1].1.per_page()), (1, 50));

    let error = handler
        .execute(ListKeywordsQuery {
            kind: Some("robot".to_owned()),
            q: Some("a".repeat(61)),
            page: Some("abc".to_owned()),
            per_page: Some("101".to_owned()),
            ..list_query(admin)
        })
        .await
        .expect_err("invalid query");
    let TextAnalysisError::Validation(fields) = error else {
        panic!("expected Validation, got {error:?}");
    };
    assert_eq!(fields["kind"], ["invalid_choice"]);
    assert_eq!(fields["q"], ["too_long"]);
    assert_eq!(fields["page"], ["invalid"]);
    assert_eq!(fields["per_page"], ["out_of_range"]);
    assert_eq!(keywords.calls(), ["list", "list"], "invalid query not run");
}

#[tokio::test]
async fn unrecognized_use_cases_list_and_dismiss() {
    let phrases = RecordingUnrecognized::new();
    let admin = actor(Role::Admin);

    let paged = ListUnrecognizedHandler::new(phrases.clone())
        .execute(ListUnrecognizedQuery {
            actor: admin,
            page: None,
            per_page: Some("100".to_owned()),
        })
        .await
        .expect("list");
    assert_eq!((paged.page, paged.per_page), (1, 100));
    let error = ListUnrecognizedHandler::new(phrases.clone())
        .execute(ListUnrecognizedQuery {
            actor: admin,
            page: Some("0".to_owned()),
            per_page: None,
        })
        .await
        .expect_err("page 0");
    assert!(
        matches!(error, TextAnalysisError::Validation(_)),
        "{error:?}"
    );

    let dismiss = DismissUnrecognizedHandler::new(phrases.clone());
    let id = Uuid::from_u128(3);
    let error = dismiss
        .execute(DismissUnrecognizedCommand { actor: admin, id })
        .await
        .expect_err("missing");
    assert!(matches!(error, TextAnalysisError::NotFound), "{error:?}");
    phrases.delete_finds(true);
    dismiss
        .execute(DismissUnrecognizedCommand { actor: admin, id })
        .await
        .expect("dismiss");
    assert_eq!(phrases.calls(), ["list_visible", "delete", "delete"]);
}

/// Plan 4 Task 3: the gift types offered for a gift idea are the distinct
/// `gift_name`s of the gift keywords, for admins only.
#[tokio::test]
async fn list_gift_names_is_admin_only_and_lists_distinct_names() {
    let recording = RecordingKeywords::new();
    assert_forbidden(
        ListGiftNamesHandler::new(recording.clone())
            .execute(ListGiftNamesQuery {
                actor: actor(Role::User),
            })
            .await,
        "list_gift_names",
    );
    assert!(recording.calls().is_empty(), "{:?}", recording.calls());

    let gift = |phrase: &str, name: &str| {
        NewKeyword::validate(KeywordKind::Gift, phrase, Some(name), &[], None)
            .expect("valid keyword")
    };
    let keywords = FakeKeywords::with_entries(vec![
        gift("son", "Son"),
        gift("son môi", "Son"),
        gift("bánh kem", "Bánh kem"),
        NewKeyword::validate(KeywordKind::Stopword, "mua", None, &[], None).expect("valid keyword"),
    ]);
    let names = ListGiftNamesHandler::new(keywords)
        .execute(ListGiftNamesQuery {
            actor: actor(Role::Admin),
        })
        .await
        .expect("gift names");
    assert_eq!(names, ["Bánh kem", "Son"]);
}
