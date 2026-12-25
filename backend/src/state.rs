//! Shared application state handed to every handler through Axum `State`.
//! This is the composition root: concrete repositories and services are
//! wired together here.

use std::sync::Arc;

use anyhow::Context;
use sqlx::PgPool;

use crate::config::Config;
use crate::modules::auth::application::confirm_password_reset::ConfirmPasswordResetHandler;
use crate::modules::auth::application::login::LoginHandler;
use crate::modules::auth::application::ports::EmailSender;
use crate::modules::auth::application::register::RegisterHandler;
use crate::modules::auth::application::request_password_reset::RequestPasswordResetHandler;
use crate::modules::auth::application::services::{
    AttemptLimiter, JwtService, PasswordHashService, SessionService,
};
use crate::modules::auth::infrastructure::{
    PgAttemptRepository, PgPasswordResetRepository, PgRefreshTokenRepository,
};
use crate::modules::couples::application::DatePlanEvents;
use crate::modules::couples::application::answer_note_prompt::AnswerNotePromptHandler;
use crate::modules::couples::application::create_invite::CreateInviteHandler;
use crate::modules::couples::application::get_my_couple::GetMyCoupleHandler;
use crate::modules::couples::application::get_my_nickname_for_partner::GetMyNicknameForPartnerHandler;
use crate::modules::couples::application::get_partner::GetPartnerHandler;
use crate::modules::couples::application::list_note_prompts::ListNotePromptsHandler;
use crate::modules::couples::application::redeem_invite::RedeemInviteHandler;
use crate::modules::couples::application::set_partner_nickname::SetPartnerNicknameHandler;
use crate::modules::couples::application::unlink::UnlinkHandler;
use crate::modules::couples::application::update_anniversary::UpdateAnniversaryHandler;
use crate::modules::couples::infrastructure::PgCoupleRepository;
use crate::modules::date_plans::application::PlanEvents;
use crate::modules::date_plans::application::add_item::AddItemHandler;
use crate::modules::date_plans::application::cancel_plan::CancelPlanHandler;
use crate::modules::date_plans::application::confirm_surprise::ConfirmSurpriseHandler;
use crate::modules::date_plans::application::create_plan::CreatePlanHandler;
use crate::modules::date_plans::application::get_gift_plan::GetGiftPlanHandler;
use crate::modules::date_plans::application::get_plan::GetPlanHandler;
use crate::modules::date_plans::application::get_suggestions::GetSuggestionsHandler;
use crate::modules::date_plans::application::list_gift_plans::ListGiftPlansHandler;
use crate::modules::date_plans::application::list_plans::ListPlansHandler;
use crate::modules::date_plans::application::propose_pick::ProposePickHandler;
use crate::modules::date_plans::application::respond_pick::RespondPickHandler;
use crate::modules::date_plans::application::set_gift_budget::SetGiftBudgetHandler;
use crate::modules::date_plans::application::set_location::SetLocationHandler;
use crate::modules::date_plans::application::update_plan::UpdatePlanHandler;
use crate::modules::date_plans::application::watch_plan::WatchPlanHandler;
use crate::modules::date_plans::application::withdraw_pick::WithdrawPickHandler;
use crate::modules::date_plans::infrastructure::{DatePlanHub, PgDatePlanRepository};
use crate::modules::gifts::application::answer_gift::AnswerGiftHandler;
use crate::modules::gifts::application::create_gift_idea::CreateGiftIdeaHandler;
use crate::modules::gifts::application::get_gift_idea_admin::GetGiftIdeaAdminHandler;
use crate::modules::gifts::application::list_gift_ideas_admin::ListGiftIdeasAdminHandler;
use crate::modules::gifts::application::list_gift_types::ListGiftTypesHandler;
use crate::modules::gifts::application::list_occasions::ListOccasionsHandler;
use crate::modules::gifts::application::next_cat_bubble::NextCatBubbleHandler;
use crate::modules::gifts::application::occasion_context::OccasionContextBuilder;
use crate::modules::gifts::application::set_gift_idea_hidden::SetGiftIdeaHiddenHandler;
use crate::modules::gifts::application::set_occasion_budget::SetOccasionBudgetHandler;
use crate::modules::gifts::application::suggest_gift::SuggestGiftHandler;
use crate::modules::gifts::application::update_gift_idea::UpdateGiftIdeaHandler;
use crate::modules::gifts::domain::GiftWeights;
use crate::modules::gifts::infrastructure::{PgGiftIdeaRepository, PgGiftOccasionRepository};
use crate::modules::partner_notes::application::clear_partner_birthday::ClearPartnerBirthdayHandler;
use crate::modules::partner_notes::application::create_partner_note::CreatePartnerNoteHandler;
use crate::modules::partner_notes::application::delete_partner_note::DeletePartnerNoteHandler;
use crate::modules::partner_notes::application::get_partner_facts::GetPartnerFactsHandler;
use crate::modules::partner_notes::application::get_partner_tags::GetPartnerTagsHandler;
use crate::modules::partner_notes::application::list_partner_notes::ListPartnerNotesHandler;
use crate::modules::partner_notes::application::set_partner_birthday::SetPartnerBirthdayHandler;
use crate::modules::partner_notes::application::update_partner_note::UpdatePartnerNoteHandler;
use crate::modules::partner_notes::infrastructure::PgPartnerNoteRepository;
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::application::create_place::CreatePlaceHandler;
use crate::modules::places::application::get_place_admin::GetPlaceAdminHandler;
use crate::modules::places::application::list_places_admin::ListPlacesAdminHandler;
use crate::modules::places::application::search_places::SearchPlacesHandler;
use crate::modules::places::application::set_place_hidden::SetPlaceHiddenHandler;
use crate::modules::places::application::set_place_photo::SetPlacePhotoHandler;
use crate::modules::places::application::update_place::UpdatePlaceHandler;
use crate::modules::places::domain::Weights;
use crate::modules::places::infrastructure::{PLACE_PHOTOS_SUBDIR, PgPlaceRepository, PhotoStore};
use crate::modules::text_analysis::application::create_keyword::CreateKeywordHandler;
use crate::modules::text_analysis::application::delete_keyword::DeleteKeywordHandler;
use crate::modules::text_analysis::application::dismiss_unrecognized::DismissUnrecognizedHandler;
use crate::modules::text_analysis::application::list_keywords::ListKeywordsHandler;
use crate::modules::text_analysis::application::list_unrecognized::ListUnrecognizedHandler;
use crate::modules::text_analysis::application::record_unrecognized::{
    RecordUnrecognizedHandler, UserKeySecret,
};
use crate::modules::text_analysis::application::update_keyword::UpdateKeywordHandler;
use crate::modules::text_analysis::application::{DictionaryStore, TextAnalysis};
use crate::modules::text_analysis::infrastructure::{
    PgKeywordRepository, PgUnrecognizedRepository,
};
use crate::modules::users::application::get_current_user::GetCurrentUserHandler;
use crate::modules::users::application::update_gender::UpdateGenderHandler;
use crate::modules::users::infrastructure::PgUserRepository;
use crate::modules::wishes::application::create_wish::CreateWishHandler;
use crate::modules::wishes::application::delete_wish::DeleteWishHandler;
use crate::modules::wishes::application::get_wishes_for_giver::GetWishesForGiverHandler;
use crate::modules::wishes::application::list_wishes::ListWishesHandler;
use crate::modules::wishes::application::update_wish::UpdateWishHandler;
use crate::modules::wishes::infrastructure::PgWishRepository;
use crate::shared::clock::Clock;

pub type Sessions = SessionService<PgUserRepository, PgRefreshTokenRepository>;
pub type Register =
    RegisterHandler<PgUserRepository, PgRefreshTokenRepository, PgAttemptRepository>;
pub type Login = LoginHandler<PgUserRepository, PgRefreshTokenRepository, PgAttemptRepository>;
pub type RequestReset =
    RequestPasswordResetHandler<PgUserRepository, PgPasswordResetRepository, PgAttemptRepository>;
pub type ConfirmReset =
    ConfirmPasswordResetHandler<PgUserRepository, PgPasswordResetRepository, PgAttemptRepository>;
pub type GetCurrentUser = GetCurrentUserHandler<PgUserRepository>;
pub type UpdateGender = UpdateGenderHandler<PgUserRepository>;
pub type KeywordDictionary = DictionaryStore<PgKeywordRepository>;
pub type RecordUnrecognized =
    RecordUnrecognizedHandler<PgKeywordRepository, PgUnrecognizedRepository>;
/// The text analyser used by `wishes` and `partner_notes` (P29).
pub type TextAnalysisService = TextAnalysis<PgKeywordRepository, PgUnrecognizedRepository>;
pub type ListKeywords = ListKeywordsHandler<PgKeywordRepository>;
pub type CreateKeyword = CreateKeywordHandler<PgKeywordRepository>;
pub type UpdateKeyword = UpdateKeywordHandler<PgKeywordRepository>;
pub type DeleteKeyword = DeleteKeywordHandler<PgKeywordRepository>;
pub type ListUnrecognized = ListUnrecognizedHandler<PgUnrecognizedRepository>;
pub type DismissUnrecognized = DismissUnrecognizedHandler<PgUnrecognizedRepository>;
pub type ListPartnerNotes = ListPartnerNotesHandler<PgPartnerNoteRepository>;
pub type CreatePartnerNote = CreatePartnerNoteHandler<
    PgPartnerNoteRepository,
    PgKeywordRepository,
    PgUnrecognizedRepository,
>;
pub type UpdatePartnerNote = UpdatePartnerNoteHandler<
    PgPartnerNoteRepository,
    PgKeywordRepository,
    PgUnrecognizedRepository,
>;
pub type DeletePartnerNote = DeletePartnerNoteHandler<PgPartnerNoteRepository>;
pub type SetPartnerBirthday = SetPartnerBirthdayHandler<PgPartnerNoteRepository>;
pub type ClearPartnerBirthday = ClearPartnerBirthdayHandler<PgPartnerNoteRepository>;
/// Internal only (no HTTP route): used by place and gift recommendation.
pub type GetPartnerTags =
    GetPartnerTagsHandler<PgPartnerNoteRepository, PgKeywordRepository, PgUnrecognizedRepository>;
/// Internal only (no HTTP route): used by gift reminders. Reads only the
/// signed-in user's own notes and birthday.
pub type GetPartnerFacts = GetPartnerFactsHandler<PgPartnerNoteRepository>;
pub type ListWishes = ListWishesHandler<PgWishRepository>;
pub type CreateWish =
    CreateWishHandler<PgWishRepository, PgKeywordRepository, PgUnrecognizedRepository>;
pub type UpdateWish =
    UpdateWishHandler<PgWishRepository, PgKeywordRepository, PgUnrecognizedRepository>;
pub type DeleteWish = DeleteWishHandler<PgWishRepository>;
/// Internal only (no HTTP route): the only way gift selection reads wishes,
/// always for the signed-in giver. See the caller duties on
/// `GetWishesForGiverHandler`.
pub type GetWishesForGiver = GetWishesForGiverHandler<
    PgWishRepository,
    PgKeywordRepository,
    PgUnrecognizedRepository,
    PgCoupleRepository,
>;

pub type GetMyCouple = GetMyCoupleHandler<PgCoupleRepository>;
pub type CreateInvite = CreateInviteHandler<PgCoupleRepository>;
pub type RedeemInvite = RedeemInviteHandler<PgCoupleRepository, PgAttemptRepository>;
pub type UpdateAnniversary = UpdateAnniversaryHandler<PgCoupleRepository>;
pub type SetPartnerNickname = SetPartnerNicknameHandler<PgCoupleRepository>;
pub type Unlink = UnlinkHandler<PgCoupleRepository>;
pub type ListNotePrompts = ListNotePromptsHandler<PgCoupleRepository>;
pub type AnswerNotePrompt = AnswerNotePromptHandler<PgCoupleRepository>;
/// Internal only (no HTTP route): used by date plans and gift suggestions.
pub type GetPartner = GetPartnerHandler<PgCoupleRepository>;
/// Internal only (no HTTP route): `partner_label` of a date plan.
pub type GetMyNicknameForPartner = GetMyNicknameForPartnerHandler<PgCoupleRepository>;

pub type SearchPlaces = SearchPlacesHandler<PgPlaceRepository>;
/// Internal only (no HTTP route): how `date_plans` reads the catalogue (P44).
pub type PlaceCatalogService = PlaceCatalog<PgPlaceRepository>;
pub type ListPlacesAdmin = ListPlacesAdminHandler<PgPlaceRepository>;
pub type GetPlaceAdmin = GetPlaceAdminHandler<PgPlaceRepository>;
pub type CreatePlace = CreatePlaceHandler<PgPlaceRepository>;
pub type UpdatePlace = UpdatePlaceHandler<PgPlaceRepository>;
pub type SetPlaceHidden = SetPlaceHiddenHandler<PgPlaceRepository>;
pub type SetPlacePhoto = SetPlacePhotoHandler<PgPlaceRepository, PhotoStore>;

pub type CreateDatePlan =
    CreatePlanHandler<PgDatePlanRepository, PgPlaceRepository, PgCoupleRepository>;
pub type ListDatePlans = ListPlansHandler<PgDatePlanRepository, PgPlaceRepository>;
pub type GetDatePlan = GetPlanHandler<PgDatePlanRepository, PgPlaceRepository, PgCoupleRepository>;
pub type UpdateDatePlan = UpdatePlanHandler<
    PgDatePlanRepository,
    PgPlaceRepository,
    PgAttemptRepository,
    PgCoupleRepository,
>;
pub type CancelDatePlan = CancelPlanHandler<PgDatePlanRepository>;
pub type SetGiftBudget = SetGiftBudgetHandler<PgDatePlanRepository>;
pub type SetPlanLocation = SetLocationHandler<PgDatePlanRepository, PgAttemptRepository>;
pub type GetPlanSuggestions = GetSuggestionsHandler<
    PgDatePlanRepository,
    PgPlaceRepository,
    PgAttemptRepository,
    PgPartnerNoteRepository,
    PgKeywordRepository,
    PgUnrecognizedRepository,
>;
pub type AddChatItem = AddItemHandler<PgDatePlanRepository, PgPlaceRepository, PgAttemptRepository>;
pub type ProposePick = ProposePickHandler<PgDatePlanRepository, PgAttemptRepository>;
pub type RespondPick =
    RespondPickHandler<PgDatePlanRepository, PgPlaceRepository, PgCoupleRepository>;
pub type WithdrawPick = WithdrawPickHandler<PgDatePlanRepository>;
pub type ConfirmSurprisePlace = ConfirmSurpriseHandler<
    PgDatePlanRepository,
    PgPlaceRepository,
    PgAttemptRepository,
    PgCoupleRepository,
>;
pub type WatchDatePlan = WatchPlanHandler<PgDatePlanRepository>;
/// Internal only (no HTTP route): plans as gift suggestions read them, with
/// the reader's own gift budget only (plan 4).
pub type ListGiftPlans = ListGiftPlansHandler<PgDatePlanRepository>;
pub type GetGiftPlan = GetGiftPlanHandler<PgDatePlanRepository>;

pub type ListGiftIdeasAdmin = ListGiftIdeasAdminHandler<PgGiftIdeaRepository>;
pub type GetGiftIdeaAdmin = GetGiftIdeaAdminHandler<PgGiftIdeaRepository>;
pub type CreateGiftIdea = CreateGiftIdeaHandler<PgGiftIdeaRepository>;
pub type UpdateGiftIdea = UpdateGiftIdeaHandler<PgGiftIdeaRepository>;
pub type SetGiftIdeaHidden = SetGiftIdeaHiddenHandler<PgGiftIdeaRepository>;
pub type ListGiftTypes = ListGiftTypesHandler<PgKeywordRepository>;
pub type GiftOccasionContext = OccasionContextBuilder<
    PgPartnerNoteRepository,
    PgCoupleRepository,
    PgDatePlanRepository,
    PgGiftOccasionRepository,
>;
pub type ListGiftOccasions = ListOccasionsHandler<
    PgPartnerNoteRepository,
    PgCoupleRepository,
    PgDatePlanRepository,
    PgGiftOccasionRepository,
>;
pub type SetOccasionBudget = SetOccasionBudgetHandler<
    PgPartnerNoteRepository,
    PgCoupleRepository,
    PgDatePlanRepository,
    PgGiftOccasionRepository,
>;
pub type SuggestGift = SuggestGiftHandler<
    PgPartnerNoteRepository,
    PgCoupleRepository,
    PgDatePlanRepository,
    PgGiftOccasionRepository,
    PgGiftIdeaRepository,
    PgWishRepository,
    PgKeywordRepository,
    PgUnrecognizedRepository,
    PgAttemptRepository,
>;
pub type NextCatBubble = NextCatBubbleHandler<
    PgPartnerNoteRepository,
    PgCoupleRepository,
    PgDatePlanRepository,
    PgGiftOccasionRepository,
    PgGiftIdeaRepository,
    PgWishRepository,
    PgKeywordRepository,
    PgUnrecognizedRepository,
    PgAttemptRepository,
    PgUserRepository,
>;
pub type AnswerGift = AnswerGiftHandler<
    PgPartnerNoteRepository,
    PgCoupleRepository,
    PgDatePlanRepository,
    PgGiftOccasionRepository,
>;

/// The auth use cases, each shared behind an `Arc`.
#[derive(Clone)]
pub struct AuthHandlers {
    pub register: Arc<Register>,
    pub login: Arc<Login>,
    pub sessions: Arc<Sessions>,
    pub request_reset: Arc<RequestReset>,
    pub confirm_reset: Arc<ConfirmReset>,
}

/// The users use cases, each shared behind an `Arc`.
#[derive(Clone)]
pub struct UsersHandlers {
    pub get_current_user: Arc<GetCurrentUser>,
    pub update_gender: Arc<UpdateGender>,
}

/// The partner_notes use cases, each shared behind an `Arc`.
#[derive(Clone)]
pub struct PartnerNotesHandlers {
    pub list: Arc<ListPartnerNotes>,
    pub create: Arc<CreatePartnerNote>,
    pub update: Arc<UpdatePartnerNote>,
    pub delete: Arc<DeletePartnerNote>,
    pub set_birthday: Arc<SetPartnerBirthday>,
    pub clear_birthday: Arc<ClearPartnerBirthday>,
    pub get_tags: Arc<GetPartnerTags>,
    pub get_facts: Arc<GetPartnerFacts>,
}

impl PartnerNotesHandlers {
    fn new(db: &PgPool, clock: Arc<dyn Clock>, text_analysis: &TextAnalysisService) -> Self {
        let repo = || PgPartnerNoteRepository::new(db.clone());
        Self {
            list: Arc::new(ListPartnerNotesHandler::new(repo())),
            create: Arc::new(CreatePartnerNoteHandler::new(repo(), text_analysis.clone())),
            update: Arc::new(UpdatePartnerNoteHandler::new(repo(), text_analysis.clone())),
            delete: Arc::new(DeletePartnerNoteHandler::new(repo())),
            set_birthday: Arc::new(SetPartnerBirthdayHandler::new(repo(), clock)),
            clear_birthday: Arc::new(ClearPartnerBirthdayHandler::new(repo())),
            get_tags: Arc::new(GetPartnerTagsHandler::new(repo(), text_analysis.clone())),
            get_facts: Arc::new(GetPartnerFactsHandler::new(repo())),
        }
    }
}

/// The wishes use cases, each shared behind an `Arc`.
#[derive(Clone)]
pub struct WishesHandlers {
    pub list: Arc<ListWishes>,
    pub create: Arc<CreateWish>,
    pub update: Arc<UpdateWish>,
    pub delete: Arc<DeleteWish>,
    pub for_giver: Arc<GetWishesForGiver>,
}

impl WishesHandlers {
    fn new(db: &PgPool, text_analysis: &TextAnalysisService) -> Self {
        let repo = || PgWishRepository::new(db.clone());
        Self {
            list: Arc::new(ListWishesHandler::new(repo())),
            create: Arc::new(CreateWishHandler::new(repo(), text_analysis.clone())),
            update: Arc::new(UpdateWishHandler::new(repo(), text_analysis.clone())),
            delete: Arc::new(DeleteWishHandler::new(repo())),
            for_giver: Arc::new(GetWishesForGiverHandler::new(
                repo(),
                text_analysis.clone(),
                PgCoupleRepository::new(db.clone()),
            )),
        }
    }
}

/// The admin use cases of the keyword dictionary and the unrecognised list
/// (plan 2 Task 9), each shared behind an `Arc`. Keyword edits invalidate
/// the dictionary shared with `AppState::text_analysis`.
#[derive(Clone)]
pub struct AdminKeywordsHandlers {
    pub list_keywords: Arc<ListKeywords>,
    pub create_keyword: Arc<CreateKeyword>,
    pub update_keyword: Arc<UpdateKeyword>,
    pub delete_keyword: Arc<DeleteKeyword>,
    pub list_unrecognized: Arc<ListUnrecognized>,
    pub dismiss_unrecognized: Arc<DismissUnrecognized>,
}

impl AdminKeywordsHandlers {
    fn new(db: &PgPool, dictionary: &Arc<KeywordDictionary>) -> Self {
        let keywords = || PgKeywordRepository::new(db.clone());
        let phrases = || PgUnrecognizedRepository::new(db.clone());
        Self {
            list_keywords: Arc::new(ListKeywordsHandler::new(keywords())),
            create_keyword: Arc::new(CreateKeywordHandler::new(keywords(), dictionary.clone())),
            update_keyword: Arc::new(UpdateKeywordHandler::new(keywords(), dictionary.clone())),
            delete_keyword: Arc::new(DeleteKeywordHandler::new(keywords(), dictionary.clone())),
            list_unrecognized: Arc::new(ListUnrecognizedHandler::new(phrases())),
            dismiss_unrecognized: Arc::new(DismissUnrecognizedHandler::new(phrases())),
        }
    }
}

/// The places services for signed-in users and other modules, each shared
/// behind an `Arc`.
#[derive(Clone)]
pub struct PlacesHandlers {
    pub search: Arc<SearchPlaces>,
    pub catalog: Arc<PlaceCatalogService>,
}

/// The admin use cases of the place catalogue (plan 3 Task 2), each shared
/// behind an `Arc`.
#[derive(Clone)]
pub struct AdminPlacesHandlers {
    pub list: Arc<ListPlacesAdmin>,
    pub get: Arc<GetPlaceAdmin>,
    pub create: Arc<CreatePlace>,
    pub update: Arc<UpdatePlace>,
    pub set_hidden: Arc<SetPlaceHidden>,
    pub set_photo: Arc<SetPlacePhoto>,
}

impl PlacesHandlers {
    fn new(db: &PgPool) -> Self {
        let repo = || PgPlaceRepository::new(db.clone());
        Self {
            search: Arc::new(SearchPlacesHandler::new(repo())),
            catalog: Arc::new(PlaceCatalog::new(repo())),
        }
    }
}

impl AdminPlacesHandlers {
    fn new(db: &PgPool, config: &Config) -> Self {
        let repo = || PgPlaceRepository::new(db.clone());
        let photos = PhotoStore::new(config.upload_dir.join(PLACE_PHOTOS_SUBDIR));
        Self {
            list: Arc::new(ListPlacesAdminHandler::new(repo())),
            get: Arc::new(GetPlaceAdminHandler::new(repo())),
            create: Arc::new(CreatePlaceHandler::new(repo())),
            update: Arc::new(UpdatePlaceHandler::new(repo())),
            set_hidden: Arc::new(SetPlaceHiddenHandler::new(repo())),
            set_photo: Arc::new(SetPlacePhotoHandler::new(repo(), photos)),
        }
    }
}

/// The gift idea admin use cases (plan 4 Task 3), each shared behind an
/// `Arc`.
#[derive(Clone)]
pub struct AdminGiftsHandlers {
    pub list: Arc<ListGiftIdeasAdmin>,
    pub get: Arc<GetGiftIdeaAdmin>,
    pub create: Arc<CreateGiftIdea>,
    pub update: Arc<UpdateGiftIdea>,
    pub set_hidden: Arc<SetGiftIdeaHidden>,
    pub list_types: Arc<ListGiftTypes>,
}

impl AdminGiftsHandlers {
    fn new(db: &PgPool) -> Self {
        let repo = || PgGiftIdeaRepository::new(db.clone());
        Self {
            list: Arc::new(ListGiftIdeasAdminHandler::new(repo())),
            get: Arc::new(GetGiftIdeaAdminHandler::new(repo())),
            create: Arc::new(CreateGiftIdeaHandler::new(repo())),
            update: Arc::new(UpdateGiftIdeaHandler::new(repo())),
            set_hidden: Arc::new(SetGiftIdeaHiddenHandler::new(repo())),
            list_types: Arc::new(ListGiftTypesHandler::new(PgKeywordRepository::new(
                db.clone(),
            ))),
        }
    }
}

/// The date plan use cases (plan 3 Tasks 5-7, 9), each shared behind an `Arc`.
#[derive(Clone)]
pub struct DatePlansHandlers {
    pub create: Arc<CreateDatePlan>,
    pub list: Arc<ListDatePlans>,
    pub get: Arc<GetDatePlan>,
    pub update: Arc<UpdateDatePlan>,
    pub cancel: Arc<CancelDatePlan>,
    pub set_gift_budget: Arc<SetGiftBudget>,
    pub set_location: Arc<SetPlanLocation>,
    pub get_suggestions: Arc<GetPlanSuggestions>,
    pub add_item: Arc<AddChatItem>,
    pub propose_pick: Arc<ProposePick>,
    pub respond_pick: Arc<RespondPick>,
    pub withdraw_pick: Arc<WithdrawPick>,
    pub confirm_surprise: Arc<ConfirmSurprisePlace>,
    /// Internal to the WebSocket handler (P42): may this user watch a plan.
    pub watch: Arc<WatchDatePlan>,
    /// Internal to gift suggestions (plan 4).
    pub list_gift_plans: Arc<ListGiftPlans>,
    pub get_gift_plan: Arc<GetGiftPlan>,
}

impl DatePlansHandlers {
    fn new(
        db: &PgPool,
        clock: &Arc<dyn Clock>,
        catalog: &Arc<PlaceCatalogService>,
        tags: &Arc<GetPartnerTags>,
        nicknames: &Arc<GetMyNicknameForPartner>,
        events: &Arc<dyn PlanEvents>,
        weights: Weights,
    ) -> Self {
        let repo = || PgDatePlanRepository::new(db.clone());
        let limiter = || AttemptLimiter::new(PgAttemptRepository::new(db.clone()), clock.clone());
        Self {
            create: Arc::new(CreatePlanHandler::new(
                repo(),
                catalog.clone(),
                nicknames.clone(),
                clock.clone(),
            )),
            list: Arc::new(ListPlansHandler::new(
                repo(),
                catalog.clone(),
                clock.clone(),
            )),
            get: Arc::new(GetPlanHandler::new(
                repo(),
                catalog.clone(),
                nicknames.clone(),
            )),
            update: Arc::new(UpdatePlanHandler::new(
                repo(),
                catalog.clone(),
                nicknames.clone(),
                limiter(),
                events.clone(),
                clock.clone(),
            )),
            cancel: Arc::new(CancelPlanHandler::new(
                repo(),
                events.clone(),
                clock.clone(),
            )),
            set_gift_budget: Arc::new(SetGiftBudgetHandler::new(repo(), clock.clone())),
            set_location: Arc::new(SetLocationHandler::new(repo(), limiter(), clock.clone())),
            get_suggestions: Arc::new(GetSuggestionsHandler::new(
                repo(),
                catalog.clone(),
                tags.clone(),
                limiter(),
                weights,
                clock.clone(),
            )),
            add_item: Arc::new(AddItemHandler::new(
                repo(),
                catalog.clone(),
                limiter(),
                events.clone(),
                clock.clone(),
            )),
            propose_pick: Arc::new(ProposePickHandler::new(
                repo(),
                limiter(),
                events.clone(),
                clock.clone(),
            )),
            respond_pick: Arc::new(RespondPickHandler::new(
                repo(),
                catalog.clone(),
                nicknames.clone(),
                events.clone(),
                clock.clone(),
            )),
            withdraw_pick: Arc::new(WithdrawPickHandler::new(
                repo(),
                events.clone(),
                clock.clone(),
            )),
            confirm_surprise: Arc::new(ConfirmSurpriseHandler::new(
                repo(),
                catalog.clone(),
                nicknames.clone(),
                limiter(),
                events.clone(),
                clock.clone(),
            )),
            watch: Arc::new(WatchPlanHandler::new(repo(), clock.clone())),
            list_gift_plans: Arc::new(ListGiftPlansHandler::new(repo())),
            get_gift_plan: Arc::new(GetGiftPlanHandler::new(repo())),
        }
    }
}

/// The gift suggestion use cases of the signed-in user (plan 4 Tasks 6-7),
/// each shared behind an `Arc`. They read other modules only through these
/// modules' use cases (P60) and never notify the plan WebSocket (P63).
#[derive(Clone)]
pub struct GiftsHandlers {
    pub list_occasions: Arc<ListGiftOccasions>,
    pub set_budget: Arc<SetOccasionBudget>,
    pub suggest: Arc<SuggestGift>,
    pub answer: Arc<AnswerGift>,
    /// The cat's next bubble (Task 7): reminders and random suggestions.
    pub next_cat_bubble: Arc<NextCatBubble>,
}

/// The other modules' use cases the gift use cases read (P60).
struct GiftSources<'a> {
    partner_notes: &'a PartnerNotesHandlers,
    wishes: &'a WishesHandlers,
    couples: &'a CouplesHandlers,
    date_plans: &'a DatePlansHandlers,
    users: &'a UsersHandlers,
}

impl GiftsHandlers {
    fn new(
        db: &PgPool,
        clock: &Arc<dyn Clock>,
        sources: GiftSources<'_>,
        weights: GiftWeights,
    ) -> Self {
        let GiftSources {
            partner_notes,
            wishes,
            couples,
            date_plans,
            users,
        } = sources;
        let context: GiftOccasionContext = OccasionContextBuilder::new(
            partner_notes.get_facts.clone(),
            couples.get_my_couple.clone(),
            date_plans.list_gift_plans.clone(),
            date_plans.get_gift_plan.clone(),
            PgGiftOccasionRepository::new(db.clone()),
            clock.clone(),
        );
        let limiter = || AttemptLimiter::new(PgAttemptRepository::new(db.clone()), clock.clone());
        let suggest = Arc::new(SuggestGiftHandler::new(
            context.clone(),
            PgGiftIdeaRepository::new(db.clone()),
            wishes.for_giver.clone(),
            partner_notes.get_tags.clone(),
            limiter(),
            weights,
        ));
        Self {
            list_occasions: Arc::new(ListOccasionsHandler::new(context.clone())),
            set_budget: Arc::new(SetOccasionBudgetHandler::new(
                context.clone(),
                date_plans.set_gift_budget.clone(),
            )),
            next_cat_bubble: Arc::new(NextCatBubbleHandler::new(
                context.clone(),
                suggest.clone(),
                users.get_current_user.clone(),
                limiter(),
            )),
            suggest,
            answer: Arc::new(AnswerGiftHandler::new(context)),
        }
    }
}

/// The couples use cases, each shared behind an `Arc`.
#[derive(Clone)]
pub struct CouplesHandlers {
    pub get_my_couple: Arc<GetMyCouple>,
    pub create_invite: Arc<CreateInvite>,
    pub redeem: Arc<RedeemInvite>,
    pub update_anniversary: Arc<UpdateAnniversary>,
    pub set_partner_nickname: Arc<SetPartnerNickname>,
    pub unlink: Arc<Unlink>,
    pub list_note_prompts: Arc<ListNotePrompts>,
    pub answer_note_prompt: Arc<AnswerNotePrompt>,
    pub get_partner: Arc<GetPartner>,
    pub get_nickname_for_partner: Arc<GetMyNicknameForPartner>,
}

impl CouplesHandlers {
    fn new(
        db: &PgPool,
        clock: &Arc<dyn Clock>,
        date_plan_events: &Arc<dyn DatePlanEvents>,
    ) -> Self {
        let repo = || PgCoupleRepository::new(db.clone());
        let limiter = AttemptLimiter::new(PgAttemptRepository::new(db.clone()), clock.clone());
        Self {
            get_my_couple: Arc::new(GetMyCoupleHandler::new(repo(), clock.clone())),
            create_invite: Arc::new(CreateInviteHandler::new(repo(), clock.clone())),
            redeem: Arc::new(RedeemInviteHandler::new(repo(), limiter, clock.clone())),
            update_anniversary: Arc::new(UpdateAnniversaryHandler::new(repo(), clock.clone())),
            set_partner_nickname: Arc::new(SetPartnerNicknameHandler::new(repo())),
            unlink: Arc::new(UnlinkHandler::new(
                repo(),
                clock.clone(),
                date_plan_events.clone(),
            )),
            list_note_prompts: Arc::new(ListNotePromptsHandler::new(repo())),
            answer_note_prompt: Arc::new(AnswerNotePromptHandler::new(repo())),
            get_partner: Arc::new(GetPartnerHandler::new(repo())),
            get_nickname_for_partner: Arc::new(GetMyNicknameForPartnerHandler::new(repo())),
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    pub clock: Arc<dyn Clock>,
    pub jwt: Arc<JwtService>,
    pub users_repo: PgUserRepository,
    pub auth: AuthHandlers,
    pub users: UsersHandlers,
    /// One shared in-memory dictionary for the whole process (P19).
    pub text_analysis: TextAnalysisService,
    pub partner_notes: PartnerNotesHandlers,
    pub wishes: WishesHandlers,
    pub couples: CouplesHandlers,
    pub admin_keywords: AdminKeywordsHandlers,
    pub places: PlacesHandlers,
    pub admin_places: AdminPlacesHandlers,
    pub admin_gifts: AdminGiftsHandlers,
    pub date_plans: DatePlansHandlers,
    pub gifts: GiftsHandlers,
    /// The live channels of the open date plan WebSockets (P42). The same
    /// hub is the `PlanEvents` of the date plan use cases and the
    /// `DatePlanEvents` of unlinking.
    pub date_plan_hub: Arc<DatePlanHub>,
}

impl AppState {
    /// Builds every dependency. Runs one Argon2 hash (the dummy hash used to
    /// equalise sign-in timing), so call it once at startup.
    pub fn new(
        config: Config,
        db: PgPool,
        clock: Arc<dyn Clock>,
        mailer: Arc<dyn EmailSender>,
    ) -> anyhow::Result<Self> {
        let jwt = Arc::new(JwtService::new(
            config.jwt_secret.as_bytes(),
            chrono::Duration::seconds(config.access_token_ttl_secs),
        ));
        let hasher = PasswordHashService::new(
            config
                .argon2_params()
                .context("invalid Argon2 parameters")?,
        );
        let users_repo = PgUserRepository::new(db.clone());

        let sessions = Arc::new(SessionService::new(
            users_repo.clone(),
            PgRefreshTokenRepository::new(db.clone()),
            jwt.clone(),
            clock.clone(),
            chrono::Duration::days(config.refresh_token_ttl_days),
        ));
        let limiter = || AttemptLimiter::new(PgAttemptRepository::new(db.clone()), clock.clone());
        let register = Arc::new(RegisterHandler::new(
            users_repo.clone(),
            hasher.clone(),
            limiter(),
            sessions.clone(),
        ));
        let login = Arc::new(LoginHandler::new(
            users_repo.clone(),
            hasher.clone(),
            limiter(),
            sessions.clone(),
        ));
        let request_reset = Arc::new(RequestPasswordResetHandler::new(
            users_repo.clone(),
            PgPasswordResetRepository::new(db.clone()),
            limiter(),
            mailer,
            clock.clone(),
            config.app_base_url.clone(),
            chrono::Duration::minutes(config.reset_token_ttl_mins),
        ));
        let dictionary: Arc<KeywordDictionary> =
            Arc::new(DictionaryStore::new(PgKeywordRepository::new(db.clone())));
        let record_unrecognized: Arc<RecordUnrecognized> =
            Arc::new(RecordUnrecognizedHandler::new(
                dictionary.clone(),
                PgUnrecognizedRepository::new(db.clone()),
                UserKeySecret::new(config.keyword_user_secret.as_bytes()),
            ));
        let admin_keywords = AdminKeywordsHandlers::new(&db, &dictionary);
        let text_analysis = TextAnalysis::new(dictionary, record_unrecognized);
        let partner_notes = PartnerNotesHandlers::new(&db, clock.clone(), &text_analysis);
        let wishes = WishesHandlers::new(&db, &text_analysis);
        // One hub for every plan signal: unlinking (`DatePlanEvents`, which
        // forwards to `PlanEvents::cancelled`) and the date plan use cases.
        let date_plan_hub = Arc::new(DatePlanHub::new());
        let date_plan_events: Arc<dyn DatePlanEvents> = date_plan_hub.clone();
        let couples = CouplesHandlers::new(&db, &clock, &date_plan_events);
        let places = PlacesHandlers::new(&db);
        let admin_places = AdminPlacesHandlers::new(&db, &config);
        let admin_gifts = AdminGiftsHandlers::new(&db);
        let plan_events: Arc<dyn PlanEvents> = date_plan_hub.clone();
        let date_plans = DatePlansHandlers::new(
            &db,
            &clock,
            &places.catalog,
            &partner_notes.get_tags,
            &couples.get_nickname_for_partner,
            &plan_events,
            config.place_weights,
        );
        let users = UsersHandlers {
            get_current_user: Arc::new(GetCurrentUserHandler::new(users_repo.clone())),
            update_gender: Arc::new(UpdateGenderHandler::new(users_repo.clone())),
        };
        let gifts = GiftsHandlers::new(
            &db,
            &clock,
            GiftSources {
                partner_notes: &partner_notes,
                wishes: &wishes,
                couples: &couples,
                date_plans: &date_plans,
                users: &users,
            },
            config.gift_weights,
        );
        let confirm_reset = Arc::new(ConfirmPasswordResetHandler::new(
            users_repo.clone(),
            PgPasswordResetRepository::new(db.clone()),
            hasher,
            limiter(),
            clock.clone(),
        ));

        Ok(Self {
            db,
            config: Arc::new(config),
            clock,
            jwt,
            auth: AuthHandlers {
                register,
                login,
                sessions,
                request_reset,
                confirm_reset,
            },
            users,
            users_repo,
            text_analysis,
            partner_notes,
            wishes,
            couples,
            admin_keywords,
            places,
            admin_places,
            admin_gifts,
            date_plans,
            gifts,
            date_plan_hub,
        })
    }
}
