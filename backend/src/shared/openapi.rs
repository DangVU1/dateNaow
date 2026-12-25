//! OpenAPI document served at `GET /api/v1/openapi.json` (P8).
//!
//! Every task that adds an endpoint adds its handler to `paths(...)` here.

use axum::Json;
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};

use crate::modules::auth::presentation::dto::{
    AuthResponse, LoginRequest, PasswordResetConfirmRequest, PasswordResetRequest, RegisterRequest,
};
use crate::modules::auth::presentation::handlers as auth;
use crate::modules::couples::presentation::dto::{
    AnswerNotePromptRequest, CoupleResponse, InviteResponse, NotePromptKindResponse,
    NotePromptsResponse, RedeemRequest, SetPartnerNicknameRequest, UpdateCoupleRequest,
};
use crate::modules::couples::presentation::handlers as couples;
use crate::modules::date_plans::presentation::dto::{
    AddItemRequest, ChatItemResponse, ChatPlaceResponse, ConfirmPlaceRequest, CreatePlanRequest,
    CustomPlaceResponse, GiftBudgetRequest, GiftBudgetResponse, LocationRequest,
    PendingPickResponse, PlanDetailResponse, PlanListResponse, PlanSummaryResponse,
    ProposePickRequest, RespondPickRequest, SuggestionsResponse, UpdatePlanRequest,
};
use crate::modules::date_plans::presentation::handlers as date_plans;
use crate::modules::date_plans::presentation::ws as date_plan_ws;
use crate::modules::gifts::presentation::dto::{
    AdminGiftIdeaListResponse, AdminGiftIdeaResponse, CatBubbleResponse, CatNextRequest,
    CatNextResponse, CatOccasionResponse, GiftAnswerRequest, GiftIdeaRequest,
    GiftOccasionItemResponse, GiftOccasionSchema, GiftOccasionsResponse, GiftPriceResponse,
    GiftReasonResponse, GiftSuggestionBody, GiftSuggestionRequest, GiftSuggestionResponse,
    GiftTypesResponse, OccasionBudgetRequest, OccasionBudgetResponse,
};
use crate::modules::gifts::presentation::handlers as gifts;
use crate::modules::partner_notes::presentation::dto::{
    PartnerBirthdayResponse, PartnerNoteRequest, PartnerNoteResponse, PartnerNotesResponse,
    SetPartnerBirthdayRequest,
};
use crate::modules::partner_notes::presentation::handlers as partner_notes;
use crate::modules::places::presentation::dto::{
    AdminPlaceListResponse, AdminPlaceResponse, OpeningHoursEntry, PlaceCardListResponse,
    PlaceCardResponse, PlaceCategorySchema, PlacePhotoUpload, PlaceRequest,
};
use crate::modules::places::presentation::handlers as places;
use crate::modules::text_analysis::presentation::dto::{
    KeywordKindSchema, KeywordListResponse, KeywordRequest, KeywordResponse,
    UnrecognizedKeywordListResponse, UnrecognizedKeywordResponse,
};
use crate::modules::text_analysis::presentation::handlers as admin_keywords;
use crate::modules::users::presentation::dto::{UpdateMeRequest, UserResponse};
use crate::modules::users::presentation::handlers as users;
use crate::modules::wishes::presentation::dto::{WishRequest, WishResponse, WishesResponse};
use crate::modules::wishes::presentation::handlers as wishes;
use crate::shared::error::{ErrorBody, ErrorResponse};
use crate::shared::health;

#[derive(OpenApi)]
#[openapi(
    info(title = "dateNaow API"),
    paths(
        health::health,
        auth::register,
        auth::login,
        auth::refresh,
        auth::logout,
        auth::request_password_reset,
        auth::confirm_password_reset,
        users::get_current_user,
        users::update_gender,
        partner_notes::list_partner_notes,
        partner_notes::create_partner_note,
        partner_notes::update_partner_note,
        partner_notes::delete_partner_note,
        partner_notes::set_partner_birthday,
        partner_notes::clear_partner_birthday,
        wishes::list_wishes,
        wishes::create_wish,
        wishes::update_wish,
        wishes::delete_wish,
        couples::get_my_couple,
        couples::create_invite,
        couples::redeem_invite,
        couples::update_couple,
        couples::set_partner_nickname,
        couples::unlink,
        couples::list_note_prompts,
        couples::answer_note_prompt,
        admin_keywords::list_keywords,
        admin_keywords::create_keyword,
        admin_keywords::update_keyword,
        admin_keywords::delete_keyword,
        admin_keywords::list_unrecognized_keywords,
        admin_keywords::dismiss_unrecognized_keyword,
        places::search_places,
        places::list_places,
        places::create_place,
        places::get_place,
        places::update_place,
        places::hide_place,
        places::unhide_place,
        places::set_place_photo,
        places::remove_place_photo,
        gifts::list_gift_ideas,
        gifts::create_gift_idea,
        gifts::get_gift_idea,
        gifts::update_gift_idea,
        gifts::hide_gift_idea,
        gifts::unhide_gift_idea,
        gifts::list_gift_types,
        gifts::list_occasions,
        gifts::set_occasion_budget,
        gifts::suggest_gift,
        gifts::answer_gift,
        gifts::next_cat_bubble,
        date_plans::create_plan,
        date_plans::list_plans,
        date_plans::get_plan,
        date_plans::update_plan,
        date_plans::cancel_plan,
        date_plans::set_gift_budget,
        date_plans::set_location,
        date_plans::get_suggestions,
        date_plans::add_item,
        date_plans::propose_pick,
        date_plans::respond_pick,
        date_plans::withdraw_pick,
        date_plans::confirm_place,
        date_plans::list_areas,
        date_plan_ws::plan_socket
    ),
    components(schemas(
        ErrorResponse,
        ErrorBody,
        RegisterRequest,
        LoginRequest,
        PasswordResetRequest,
        PasswordResetConfirmRequest,
        AuthResponse,
        UserResponse,
        UpdateMeRequest,
        PartnerNotesResponse,
        PartnerNoteResponse,
        PartnerBirthdayResponse,
        PartnerNoteRequest,
        SetPartnerBirthdayRequest,
        WishesResponse,
        WishResponse,
        WishRequest,
        CoupleResponse,
        InviteResponse,
        RedeemRequest,
        UpdateCoupleRequest,
        SetPartnerNicknameRequest,
        NotePromptsResponse,
        NotePromptKindResponse,
        AnswerNotePromptRequest,
        KeywordKindSchema,
        KeywordListResponse,
        KeywordResponse,
        KeywordRequest,
        UnrecognizedKeywordListResponse,
        UnrecognizedKeywordResponse,
        PlaceCategorySchema,
        PlaceCardListResponse,
        PlaceCardResponse,
        AdminPlaceListResponse,
        AdminPlaceResponse,
        PlaceRequest,
        PlacePhotoUpload,
        OpeningHoursEntry,
        CreatePlanRequest,
        UpdatePlanRequest,
        GiftBudgetRequest,
        GiftBudgetResponse,
        LocationRequest,
        PlanDetailResponse,
        ChatItemResponse,
        ChatPlaceResponse,
        CustomPlaceResponse,
        PendingPickResponse,
        PlanSummaryResponse,
        PlanListResponse,
        SuggestionsResponse,
        AddItemRequest,
        ProposePickRequest,
        RespondPickRequest,
        ConfirmPlaceRequest,
        GiftOccasionSchema,
        GiftIdeaRequest,
        AdminGiftIdeaResponse,
        AdminGiftIdeaListResponse,
        GiftTypesResponse,
        GiftOccasionsResponse,
        GiftOccasionItemResponse,
        OccasionBudgetRequest,
        OccasionBudgetResponse,
        GiftSuggestionRequest,
        GiftSuggestionResponse,
        GiftSuggestionBody,
        GiftPriceResponse,
        GiftReasonResponse,
        GiftAnswerRequest,
        CatNextRequest,
        CatNextResponse,
        CatBubbleResponse,
        CatOccasionResponse
    )),
    modifiers(&BearerAuth)
)]
pub struct ApiDoc;

/// Registers the `bearer_auth` scheme (`Authorization: Bearer <access token>`)
/// that protected paths reference with `security(("bearer_auth" = []))`.
struct BearerAuth;

impl Modify for BearerAuth {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        openapi
            .components
            .get_or_insert_with(Default::default)
            .add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
    }
}

pub async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}
