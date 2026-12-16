//! Unit tests of the gift idea admin use cases (plan 4 Task 3) on in-memory
//! fakes: the admin check runs before anything else (P29), input is
//! validated before storage, and the gift types come from the dictionary.

use uuid::Uuid;

use crate::modules::gifts::application::GiftsError;
use crate::modules::gifts::application::create_gift_idea::{
    CreateGiftIdeaCommand, CreateGiftIdeaHandler, GiftIdeaDraft,
};
use crate::modules::gifts::application::get_gift_idea_admin::{
    GetGiftIdeaAdminHandler, GetGiftIdeaAdminQuery,
};
use crate::modules::gifts::application::list_gift_ideas_admin::{
    ListGiftIdeasAdminHandler, ListGiftIdeasAdminQuery,
};
use crate::modules::gifts::application::list_gift_types::{
    ListGiftTypesHandler, ListGiftTypesQuery,
};
use crate::modules::gifts::application::set_gift_idea_hidden::{
    SetGiftIdeaHiddenCommand, SetGiftIdeaHiddenHandler,
};
use crate::modules::gifts::application::test_support::FakeGiftIdeas;
use crate::modules::gifts::application::update_gift_idea::{
    UpdateGiftIdeaCommand, UpdateGiftIdeaHandler,
};
use crate::modules::gifts::domain::GiftIdea;
use crate::modules::text_analysis::application::test_support::{FakeKeywords, RecordingKeywords};
use crate::modules::text_analysis::domain::{KeywordKind, NewKeyword};
use crate::shared::actor::{Actor, Role};

fn actor(role: Role) -> Actor {
    Actor {
        user_id: Uuid::from_u128(7),
        role,
    }
}

fn admin() -> Actor {
    actor(Role::Admin)
}

/// A valid idea as the admin typed it.
fn input(name: &str) -> GiftIdeaDraft {
    GiftIdeaDraft {
        name: name.to_owned(),
        gift_type: Some("Nến thơm".to_owned()),
        price_min_vnd: Some(200_000),
        price_max_vnd: Some(400_000),
        tags: vec!["thư giãn".to_owned()],
        occasions: vec!["birthday".to_owned()],
    }
}

/// An idea that fails validation (blank name).
fn invalid_input() -> GiftIdeaDraft {
    let mut i = input("A");
    i.name = String::new();
    i
}

/// A stored idea built from a valid input.
fn idea(id: u128, name: &str, hidden: bool) -> GiftIdea {
    GiftIdea {
        id: Uuid::from_u128(id),
        fields: input(name).validate().expect("valid input"),
        hidden,
    }
}

fn list_query(actor: Actor) -> ListGiftIdeasAdminQuery {
    ListGiftIdeasAdminQuery {
        actor,
        q: None,
        hidden: None,
        page: None,
        per_page: None,
    }
}

fn gift_keyword(phrase: &str, gift_name: &str) -> NewKeyword {
    NewKeyword::validate(KeywordKind::Gift, phrase, Some(gift_name), &[], None)
        .expect("valid keyword")
}

#[tokio::test]
async fn every_gift_idea_admin_use_case_rejects_non_admin_actor() {
    let ideas = FakeGiftIdeas::new();
    ideas.insert(idea(1, "Hộp nến", false));
    let keywords = RecordingKeywords::new();
    let user = actor(Role::User);
    let id = Uuid::from_u128(1);

    // Valid and invalid input alike: the admin check comes first.
    for input in [input("Mới"), invalid_input()] {
        let created = CreateGiftIdeaHandler::new(ideas.clone())
            .execute(CreateGiftIdeaCommand {
                actor: user,
                input: input.clone(),
            })
            .await;
        assert!(matches!(created, Err(GiftsError::Forbidden)), "{created:?}");

        let updated = UpdateGiftIdeaHandler::new(ideas.clone())
            .execute(UpdateGiftIdeaCommand {
                actor: user,
                id,
                input,
            })
            .await;
        assert!(matches!(updated, Err(GiftsError::Forbidden)), "{updated:?}");
    }

    let got = GetGiftIdeaAdminHandler::new(ideas.clone())
        .execute(GetGiftIdeaAdminQuery { actor: user, id })
        .await;
    assert!(matches!(got, Err(GiftsError::Forbidden)), "{got:?}");

    // A bad filter from a non-admin is still Forbidden, not Validation.
    let mut query = list_query(user);
    query.hidden = Some("maybe".to_owned());
    let listed = ListGiftIdeasAdminHandler::new(ideas.clone())
        .execute(query)
        .await;
    assert!(matches!(listed, Err(GiftsError::Forbidden)), "{listed:?}");
    let listed = ListGiftIdeasAdminHandler::new(ideas.clone())
        .execute(list_query(user))
        .await;
    assert!(matches!(listed, Err(GiftsError::Forbidden)), "{listed:?}");

    for hidden in [true, false] {
        let set = SetGiftIdeaHiddenHandler::new(ideas.clone())
            .execute(SetGiftIdeaHiddenCommand {
                actor: user,
                id,
                hidden,
            })
            .await;
        assert!(matches!(set, Err(GiftsError::Forbidden)), "{set:?}");
    }

    let types = ListGiftTypesHandler::new(keywords.clone())
        .execute(ListGiftTypesQuery { actor: user })
        .await;
    assert!(matches!(types, Err(GiftsError::Forbidden)), "{types:?}");

    assert!(ideas.calls().is_empty(), "{:?}", ideas.calls());
    assert!(keywords.calls().is_empty(), "{:?}", keywords.calls());
}

#[tokio::test]
async fn admin_input_is_validated_before_storage() {
    let ideas = FakeGiftIdeas::new();
    let created = CreateGiftIdeaHandler::new(ideas.clone())
        .execute(CreateGiftIdeaCommand {
            actor: admin(),
            input: invalid_input(),
        })
        .await;
    let Err(GiftsError::Validation(errors)) = created else {
        panic!("expected validation error: {created:?}");
    };
    assert_eq!(errors["name"], ["required"]);

    let mut bad = input("Hộp nến");
    bad.price_min_vnd = Some(500_000);
    bad.price_max_vnd = Some(100_000);
    bad.occasions = vec!["tet".to_owned()];
    bad.tags = (0..11)
        .map(|i| format!("thẻ {}", "a".repeat(i + 1)))
        .collect();
    bad.name = "a".repeat(61);
    let created = CreateGiftIdeaHandler::new(ideas.clone())
        .execute(CreateGiftIdeaCommand {
            actor: admin(),
            input: bad.clone(),
        })
        .await;
    let Err(GiftsError::Validation(errors)) = created else {
        panic!("expected validation error: {created:?}");
    };
    assert_eq!(errors["price_max_vnd"], ["min_above_max"]);
    assert_eq!(errors["occasions"], ["invalid_occasion"]);
    assert_eq!(errors["tags"], ["too_many_tags"]);
    assert_eq!(errors["name"], ["too_long"]);

    // Update validates before the id is looked up.
    let updated = UpdateGiftIdeaHandler::new(ideas.clone())
        .execute(UpdateGiftIdeaCommand {
            actor: admin(),
            id: Uuid::from_u128(99),
            input: bad,
        })
        .await;
    assert!(
        matches!(updated, Err(GiftsError::Validation(_))),
        "{updated:?}"
    );
    assert!(ideas.calls().is_empty(), "{:?}", ideas.calls());
}

#[tokio::test]
async fn admin_use_cases_create_read_update_and_hide() {
    let ideas = FakeGiftIdeas::new();
    let created = CreateGiftIdeaHandler::new(ideas.clone())
        .execute(CreateGiftIdeaCommand {
            actor: admin(),
            input: input("  Hộp nến   thơm "),
        })
        .await
        .expect("created");
    assert!(!created.hidden);
    assert_eq!(created.fields.name, "Hộp nến thơm");

    let got = GetGiftIdeaAdminHandler::new(ideas.clone())
        .execute(GetGiftIdeaAdminQuery {
            actor: admin(),
            id: created.id,
        })
        .await
        .expect("found");
    assert_eq!(got, created);

    let hidden = SetGiftIdeaHiddenHandler::new(ideas.clone())
        .execute(SetGiftIdeaHiddenCommand {
            actor: admin(),
            id: created.id,
            hidden: true,
        })
        .await
        .expect("hidden");
    assert!(hidden.hidden);

    let mut replacement = input("Bó hoa");
    replacement.gift_type = None;
    replacement.tags.clear();
    replacement.occasions = vec!["valentine".to_owned()];
    let updated = UpdateGiftIdeaHandler::new(ideas.clone())
        .execute(UpdateGiftIdeaCommand {
            actor: admin(),
            id: created.id,
            input: replacement,
        })
        .await
        .expect("updated");
    assert_eq!(updated.fields.name, "Bó hoa");
    assert_eq!(updated.fields.gift_type, None);
    assert!(updated.fields.tags.is_empty());
    assert!(updated.hidden, "update keeps the hidden state");

    let shown = SetGiftIdeaHiddenHandler::new(ideas.clone())
        .execute(SetGiftIdeaHiddenCommand {
            actor: admin(),
            id: created.id,
            hidden: false,
        })
        .await
        .expect("shown");
    assert!(!shown.hidden);

    let missing = Uuid::from_u128(404);
    let got = GetGiftIdeaAdminHandler::new(ideas.clone())
        .execute(GetGiftIdeaAdminQuery {
            actor: admin(),
            id: missing,
        })
        .await;
    assert!(matches!(got, Err(GiftsError::NotFound)), "{got:?}");
    let updated = UpdateGiftIdeaHandler::new(ideas.clone())
        .execute(UpdateGiftIdeaCommand {
            actor: admin(),
            id: missing,
            input: input("X"),
        })
        .await;
    assert!(matches!(updated, Err(GiftsError::NotFound)), "{updated:?}");
    for hidden in [true, false] {
        let set = SetGiftIdeaHiddenHandler::new(ideas.clone())
            .execute(SetGiftIdeaHiddenCommand {
                actor: admin(),
                id: missing,
                hidden,
            })
            .await;
        assert!(matches!(set, Err(GiftsError::NotFound)), "{set:?}");
    }
}

#[tokio::test]
async fn admin_list_reports_every_bad_filter_before_storage() {
    let ideas = FakeGiftIdeas::new();
    let query = ListGiftIdeasAdminQuery {
        actor: admin(),
        q: Some("%".to_owned()),
        hidden: Some("yes".to_owned()),
        page: Some("0".to_owned()),
        per_page: Some("x".to_owned()),
    };
    let listed = ListGiftIdeasAdminHandler::new(ideas.clone())
        .execute(query)
        .await;
    let Err(GiftsError::Validation(errors)) = listed else {
        panic!("expected validation error: {listed:?}");
    };
    assert_eq!(errors["q"], ["invalid"]);
    assert_eq!(errors["hidden"], ["invalid_choice"]);
    assert_eq!(errors["page"], ["out_of_range"]);
    assert_eq!(errors["per_page"], ["invalid"]);

    let mut query = list_query(admin());
    query.q = Some("a".repeat(61));
    let listed = ListGiftIdeasAdminHandler::new(ideas.clone())
        .execute(query)
        .await;
    let Err(GiftsError::Validation(errors)) = listed else {
        panic!("expected validation error: {listed:?}");
    };
    assert_eq!(errors["q"], ["too_long"]);

    assert!(ideas.calls().is_empty(), "{:?}", ideas.calls());
}

#[tokio::test]
async fn admin_list_searches_without_accents_and_filters_hidden() {
    let ideas = FakeGiftIdeas::new();
    ideas.insert(idea(1, "Hộp nến thơm", false));
    ideas.insert(idea(2, "Nến Đá", true));
    ideas.insert(idea(3, "Bó hoa", false));
    let handler = ListGiftIdeasAdminHandler::new(ideas.clone());

    let names = |paged: &crate::shared::pagination::Paged<GiftIdea>| -> Vec<String> {
        paged
            .items
            .iter()
            .map(|idea| idea.fields.name.clone())
            .collect()
    };

    let mut query = list_query(admin());
    query.q = Some("  NEN ".to_owned());
    let found = handler.execute(query).await.expect("list");
    assert_eq!(names(&found), ["Hộp nến thơm", "Nến Đá"]);
    assert_eq!(found.total, 2);

    let mut query = list_query(admin());
    query.q = Some("nen da".to_owned());
    let found = handler.execute(query).await.expect("list");
    assert_eq!(names(&found), ["Nến Đá"]);

    let mut query = list_query(admin());
    query.hidden = Some("false".to_owned());
    query.per_page = Some("1".to_owned());
    query.page = Some("2".to_owned());
    let page2 = handler.execute(query).await.expect("list");
    assert_eq!(names(&page2), ["Hộp nến thơm"]);
    assert_eq!(page2.total, 2);
    assert_eq!((page2.page, page2.per_page), (2, 1));
}

#[tokio::test]
async fn list_gift_types_lists_distinct_dictionary_gift_names() {
    let keywords = FakeKeywords::with_entries(vec![
        gift_keyword("son", "Son"),
        gift_keyword("son môi", "Son"),
        gift_keyword("bánh kem", "Bánh kem"),
        NewKeyword::validate(KeywordKind::Stopword, "mua", None, &[], None).expect("valid keyword"),
    ]);
    let types = ListGiftTypesHandler::new(keywords)
        .execute(ListGiftTypesQuery { actor: admin() })
        .await
        .expect("gift types");
    assert_eq!(types, ["Bánh kem", "Son"]);
}
