//! Unit tests of the places use cases (plan 3 Task 2) on an in-memory fake:
//! the admin check runs before anything else (P29), input is validated
//! before storage, and `PlaceCatalog` hides hidden places only where it must.

use std::sync::Arc;

use uuid::Uuid;

use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::application::PlacesError;
use crate::modules::places::application::create_place::{
    CreatePlaceCommand, CreatePlaceHandler, PlaceDraft, draft,
};
use crate::modules::places::application::get_place_admin::{
    GetPlaceAdminHandler, GetPlaceAdminQuery,
};
use crate::modules::places::application::list_places_admin::{
    ListPlacesAdminHandler, ListPlacesAdminQuery,
};
use crate::modules::places::application::search_places::{SearchPlacesHandler, SearchPlacesQuery};
use crate::modules::places::application::set_place_hidden::{
    SetPlaceHiddenCommand, SetPlaceHiddenHandler,
};
use crate::modules::places::application::test_support::FakePlaces;
use crate::modules::places::application::update_place::{UpdatePlaceCommand, UpdatePlaceHandler};
use crate::modules::places::domain::Place;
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

/// A stored place built from a valid draft.
fn place(id: u128, name: &str, hidden: bool) -> Place {
    Place {
        id: Uuid::from_u128(id),
        fields: draft(name).validate().expect("valid draft"),
        photo_file: None,
        hidden,
    }
}

/// A draft that fails validation.
fn invalid_draft() -> PlaceDraft {
    let mut d = draft("A");
    d.name = String::new();
    d
}

fn list_query(actor: Actor) -> ListPlacesAdminQuery {
    ListPlacesAdminQuery {
        actor,
        q: None,
        hidden: None,
        page: None,
        per_page: None,
    }
}

#[tokio::test]
async fn every_admin_place_use_case_rejects_non_admin_actor() {
    let places = FakePlaces::new();
    places.insert(place(1, "Quán Một", false));
    let user = actor(Role::User);
    let id = Uuid::from_u128(1);

    // Valid and invalid input alike: the admin check comes first.
    for input in [draft("Mới"), invalid_draft()] {
        let created = CreatePlaceHandler::new(places.clone())
            .execute(CreatePlaceCommand {
                actor: user,
                input: input.clone(),
            })
            .await;
        assert!(
            matches!(created, Err(PlacesError::Forbidden)),
            "{created:?}"
        );

        let updated = UpdatePlaceHandler::new(places.clone())
            .execute(UpdatePlaceCommand {
                actor: user,
                id,
                input,
            })
            .await;
        assert!(
            matches!(updated, Err(PlacesError::Forbidden)),
            "{updated:?}"
        );
    }

    let got = GetPlaceAdminHandler::new(places.clone())
        .execute(GetPlaceAdminQuery { actor: user, id })
        .await;
    assert!(matches!(got, Err(PlacesError::Forbidden)), "{got:?}");

    let mut query = list_query(user);
    query.hidden = Some("maybe".to_owned());
    let listed = ListPlacesAdminHandler::new(places.clone())
        .execute(query)
        .await;
    assert!(matches!(listed, Err(PlacesError::Forbidden)), "{listed:?}");

    for hidden in [true, false] {
        let set = SetPlaceHiddenHandler::new(places.clone())
            .execute(SetPlaceHiddenCommand {
                actor: user,
                id,
                hidden,
            })
            .await;
        assert!(matches!(set, Err(PlacesError::Forbidden)), "{set:?}");
    }

    assert!(places.calls().is_empty(), "{:?}", places.calls());
}

#[tokio::test]
async fn admin_input_is_validated_before_storage() {
    let places = FakePlaces::new();
    let created = CreatePlaceHandler::new(places.clone())
        .execute(CreatePlaceCommand {
            actor: admin(),
            input: invalid_draft(),
        })
        .await;
    let Err(PlacesError::Validation(errors)) = created else {
        panic!("expected validation error: {created:?}");
    };
    assert_eq!(errors["name"], ["required"]);

    let updated = UpdatePlaceHandler::new(places.clone())
        .execute(UpdatePlaceCommand {
            actor: admin(),
            id: Uuid::from_u128(99),
            input: invalid_draft(),
        })
        .await;
    assert!(
        matches!(updated, Err(PlacesError::Validation(_))),
        "{updated:?}"
    );
    assert!(places.calls().is_empty(), "{:?}", places.calls());
}

#[tokio::test]
async fn admin_use_cases_create_read_update_and_hide() {
    let places = FakePlaces::new();
    let created = CreatePlaceHandler::new(places.clone())
        .execute(CreatePlaceCommand {
            actor: admin(),
            input: draft("Quán Mới"),
        })
        .await
        .expect("created");
    assert!(!created.hidden);

    let got = GetPlaceAdminHandler::new(places.clone())
        .execute(GetPlaceAdminQuery {
            actor: admin(),
            id: created.id,
        })
        .await
        .expect("found");
    assert_eq!(got, created);

    let updated = UpdatePlaceHandler::new(places.clone())
        .execute(UpdatePlaceCommand {
            actor: admin(),
            id: created.id,
            input: draft("Quán Sửa"),
        })
        .await
        .expect("updated");
    assert_eq!(updated.fields.name, "Quán Sửa");

    let hidden = SetPlaceHiddenHandler::new(places.clone())
        .execute(SetPlaceHiddenCommand {
            actor: admin(),
            id: created.id,
            hidden: true,
        })
        .await
        .expect("hidden");
    assert!(hidden.hidden);

    let missing = Uuid::from_u128(404);
    let got = GetPlaceAdminHandler::new(places.clone())
        .execute(GetPlaceAdminQuery {
            actor: admin(),
            id: missing,
        })
        .await;
    assert!(matches!(got, Err(PlacesError::NotFound)), "{got:?}");
    let updated = UpdatePlaceHandler::new(places.clone())
        .execute(UpdatePlaceCommand {
            actor: admin(),
            id: missing,
            input: draft("X"),
        })
        .await;
    assert!(matches!(updated, Err(PlacesError::NotFound)), "{updated:?}");
    let set = SetPlaceHiddenHandler::new(places.clone())
        .execute(SetPlaceHiddenCommand {
            actor: admin(),
            id: missing,
            hidden: false,
        })
        .await;
    assert!(matches!(set, Err(PlacesError::NotFound)), "{set:?}");
}

#[tokio::test]
async fn admin_list_reports_every_bad_filter_before_storage() {
    let places = FakePlaces::new();
    let query = ListPlacesAdminQuery {
        actor: admin(),
        q: Some("%".to_owned()),
        hidden: Some("yes".to_owned()),
        page: Some("0".to_owned()),
        per_page: Some("x".to_owned()),
    };
    let listed = ListPlacesAdminHandler::new(places.clone())
        .execute(query)
        .await;
    let Err(PlacesError::Validation(errors)) = listed else {
        panic!("expected validation error: {listed:?}");
    };
    assert_eq!(errors["q"], ["invalid"]);
    assert_eq!(errors["hidden"], ["invalid_choice"]);
    assert_eq!(errors["page"], ["out_of_range"]);
    assert_eq!(errors["per_page"], ["invalid"]);
    assert!(places.calls().is_empty());
}

#[tokio::test]
async fn search_returns_only_visible_places() {
    let places = FakePlaces::new();
    places.insert(place(1, "Phở Hòa", false));
    places.insert(place(2, "Phở Ẩn", true));
    let handler = SearchPlacesHandler::new(places.clone());

    let found = handler
        .execute(SearchPlacesQuery {
            q: Some("pho".to_owned()),
            ..SearchPlacesQuery::default()
        })
        .await
        .expect("search");
    let ids: Vec<Uuid> = found.items.iter().map(|p| p.id).collect();
    assert_eq!(ids, [Uuid::from_u128(1)]);
    assert_eq!(found.total, 1);

    let bad = handler
        .execute(SearchPlacesQuery {
            q: Some("a".repeat(61)),
            district: Some("ữ".repeat(51)),
            ..SearchPlacesQuery::default()
        })
        .await;
    let Err(PlacesError::Validation(errors)) = bad else {
        panic!("expected validation error: {bad:?}");
    };
    assert_eq!(errors["q"], ["too_long"]);
    assert_eq!(errors["district"], ["too_long"]);
    assert_eq!(places.calls(), ["list"], "the bad query reached no storage");
}

#[tokio::test]
async fn catalog_hides_hidden_places_except_by_ids() {
    let places = FakePlaces::new();
    places.insert(place(1, "Mở", false));
    places.insert(place(2, "Ẩn", true));
    let catalog = PlaceCatalog::new(Arc::clone(&places));

    let visible = catalog.visible_places().await.expect("visible");
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].id, Uuid::from_u128(1));

    let open = catalog
        .visible_by_id(Uuid::from_u128(1))
        .await
        .expect("lookup");
    assert_eq!(open.map(|p| p.id), Some(Uuid::from_u128(1)));
    assert!(
        catalog
            .visible_by_id(Uuid::from_u128(2))
            .await
            .expect("lookup")
            .is_none()
    );

    let both = catalog
        .by_ids(&[Uuid::from_u128(2), Uuid::from_u128(1), Uuid::from_u128(3)])
        .await
        .expect("by ids");
    assert_eq!(both.len(), 2);
    assert!(both.iter().any(|p| p.hidden));

    let before = places.calls().len();
    assert!(catalog.by_ids(&[]).await.expect("empty").is_empty());
    assert_eq!(places.calls().len(), before, "no query for no ids");
}
