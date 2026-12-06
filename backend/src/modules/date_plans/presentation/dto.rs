//! Request and response shapes of the date plan API. None of these types
//! derive `Debug`, so times, budgets, coordinates and areas cannot end up in
//! a log by accident (P43). No response holds a user id, the couple id,
//! coordinates or the partner's gift budget: people are `"me"` /
//! `"partner"`, locations are flags (P33).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

use crate::modules::date_plans::application::list_plans::PlanSummary;
use crate::modules::date_plans::application::{
    Author, ItemBody, ItemView, PendingPickView, PlanDetail,
};
use crate::modules::date_plans::domain::ItemKind;
use crate::modules::places::domain::Place;
use crate::modules::places::presentation::dto::PlaceCardResponse;
use crate::shared::extract::double_option;
use crate::shared::pagination::Paged;

/// Body of `POST /api/v1/date-plans`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreatePlanRequest {
    /// `together` ("Cùng chọn": both partners see it; needs a couple) or
    /// `surprise` ("Bất ngờ": only the creator sees it). Anything else:
    /// 422 `invalid_choice`.
    #[schema(example = "together")]
    pub mode: String,
    /// RFC 3339. After now and at most one year ahead (`out_of_range`).
    #[schema(value_type = String, format = DateTime, example = "2026-12-14T12:00:00Z")]
    pub starts_at: DateTime<Utc>,
    /// 50 000 - 100 000 000 VND (`out_of_range`). Shared by the plan.
    #[schema(example = 500000)]
    pub outing_budget_vnd: i64,
    /// The creator's own gift budget, 0 - 100 000 000 VND (`out_of_range`).
    /// Only the creator ever sees it. Optional.
    #[schema(example = 300000)]
    pub gift_budget_vnd: Option<i64>,
    /// Surprise only (`not_allowed` on a together plan): the partner's area,
    /// one of `GET /api/v1/areas` exactly (`invalid_choice`). Optional.
    #[schema(example = "Quận 3")]
    pub partner_area: Option<String>,
}

/// Body of `PATCH /api/v1/date-plans/{id}`. A missing field keeps its value.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdatePlanRequest {
    /// As when creating.
    #[schema(value_type = Option<String>, format = DateTime, example = "2026-12-14T12:00:00Z")]
    pub starts_at: Option<DateTime<Utc>>,
    /// As when creating.
    #[schema(example = 600000)]
    pub outing_budget_vnd: Option<i64>,
    /// Surprise only (409 `wrong_mode` on a together plan). `null` clears it.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>, example = "Quận 3")]
    pub partner_area: Option<Option<String>>,
}

/// Body of `PUT /api/v1/date-plans/{id}/my-gift-budget`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GiftBudgetRequest {
    /// Required, but may be `null` to delete it. 0 - 100 000 000 VND.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<i64>, required = true, example = 300000)]
    pub amount_vnd: Option<Option<i64>>,
}

/// Body and answer of the gift budget: the caller's own amount.
#[derive(Serialize, ToSchema)]
pub struct GiftBudgetResponse {
    /// `null` when not set.
    #[schema(required = true, example = 300000)]
    pub amount_vnd: Option<i64>,
}

/// Body of `PUT /api/v1/date-plans/{id}/my-location`: either `lat` and
/// `lng` ("Dùng vị trí hiện tại") or `area` ("Chọn quận"), never both.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct LocationRequest {
    /// 10.3 - 11.2. Rounded to two decimals before it is stored.
    #[schema(example = 10.7725)]
    pub lat: Option<f64>,
    /// 106.3 - 107.1. Rounded to two decimals before it is stored.
    #[schema(example = 106.698)]
    pub lng: Option<f64>,
    /// One of `GET /api/v1/areas` exactly; its approximate centre is stored.
    #[schema(example = json!(null))]
    pub area: Option<String>,
}

/// Body of `POST /api/v1/date-plans/{id}/items`: exactly one of a catalogue
/// place (`place_id`), a place typed in (`custom_name` and
/// `custom_address`) or a quick reply (`quick_code`). There is no free-text
/// field (P35).
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AddItemRequest {
    /// A visible catalogue place (else 409 `place_unavailable`). A UUID.
    #[schema(value_type = Option<String>, example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub place_id: Option<Uuid>,
    /// 1-100 characters after cleaning (`required`, `too_long`).
    #[schema(example = json!(null))]
    pub custom_name: Option<String>,
    /// 1-200 characters after cleaning (`required`, `too_long`).
    #[schema(example = json!(null))]
    pub custom_address: Option<String>,
    /// `too_far`, `too_pricey`, `somewhere_else`, `looks_good`,
    /// `let_me_look` or `next_time` (else `invalid`). The text is shown by
    /// the app.
    #[schema(example = json!(null))]
    pub quick_code: Option<String>,
}

/// Body of `POST /api/v1/date-plans/{id}/picks`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposePickRequest {
    /// A place card of this plan's chat (else 422 `invalid`). A UUID.
    #[schema(value_type = String, example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub item_id: Uuid,
}

/// Body of `POST /api/v1/date-plans/{id}/picks/{pick_id}/respond`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RespondPickRequest {
    /// `true`: ♥, the place is confirmed. `false`: ✕, "Người ấy muốn xem
    /// chỗ khác".
    #[schema(example = true)]
    pub accept: bool,
}

/// Body of `POST /api/v1/date-plans/{id}/confirm`: exactly one of a
/// catalogue place (`place_id`) or a place typed in (`custom_name` and
/// `custom_address`).
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmPlaceRequest {
    /// A visible catalogue place (else 409 `place_unavailable`). A UUID.
    #[schema(value_type = Option<String>, example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub place_id: Option<Uuid>,
    /// 1-100 characters after cleaning (`required`, `too_long`).
    #[schema(example = json!(null))]
    pub custom_name: Option<String>,
    /// 1-200 characters after cleaning (`required`, `too_long`).
    #[schema(example = json!(null))]
    pub custom_address: Option<String>,
}

/// Query of `GET /api/v1/date-plans`. Values are validated by the use case,
/// so a bad value answers 422 with the field name.
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListPlansParams {
    /// `upcoming` (default: active plans not started yet, soonest first) or
    /// `past` (started or cancelled, latest first). Else `invalid_choice`.
    #[param(example = "upcoming")]
    pub scope: Option<String>,
    /// Starts at 1 (default 1). Not a whole number: 422 `invalid`.
    #[param(value_type = Option<u32>, minimum = 1, example = 1)]
    pub page: Option<String>,
    /// 1-100 (default 50). Not a whole number: 422 `invalid`.
    #[param(value_type = Option<u32>, minimum = 1, maximum = 100, example = 50)]
    pub per_page: Option<String>,
}

fn author(author: Author) -> &'static str {
    match author {
        Author::Me => "me",
        Author::Partner => "partner",
    }
}

/// A catalogue place card in the chat.
#[derive(Serialize, ToSchema)]
pub struct ChatPlaceResponse {
    #[serde(flatten)]
    pub card: PlaceCardResponse,
    /// `false` once an admin has hidden the place: shown dimmed with "Chỗ
    /// này tạm ngưng" and cannot be picked (P35).
    #[schema(example = true)]
    pub available: bool,
}

/// A place typed in by hand.
#[derive(Serialize, ToSchema)]
pub struct CustomPlaceResponse {
    #[schema(example = "Quán nhà bà Tư")]
    pub name: String,
    #[schema(example = "12 Lê Lợi")]
    pub address: String,
}

/// One chat line (P35).
#[derive(Serialize, ToSchema)]
pub struct ChatItemResponse {
    /// A UUID.
    #[schema(value_type = String, example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub id: Uuid,
    /// 1, 2, 3... within the plan.
    #[schema(example = 1)]
    pub seq: i32,
    /// `place`, `quick_reply` or `system`.
    #[schema(example = "system")]
    pub kind: &'static str,
    /// `me`, `partner`, or `null` once that account is gone. For a system
    /// line: who acted.
    #[schema(required = true, example = "partner")]
    pub author: Option<&'static str>,
    /// A catalogue place card, else `null`.
    #[schema(required = true)]
    pub place: Option<ChatPlaceResponse>,
    /// A place typed in by hand, else `null`.
    #[schema(required = true)]
    pub custom: Option<CustomPlaceResponse>,
    /// `too_far`, `too_pricey`, `somewhere_else`, `looks_good`,
    /// `let_me_look`, `next_time`, else `null`.
    #[schema(required = true, example = json!(null))]
    pub quick_code: Option<&'static str>,
    /// `time_changed`, `budget_changed`, `pick_declined`, `pick_withdrawn`,
    /// `confirmed`, else `null`.
    #[schema(required = true, example = "time_changed")]
    pub system_code: Option<&'static str>,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: DateTime<Utc>,
}

impl From<ItemView> for ChatItemResponse {
    fn from(item: ItemView) -> Self {
        let mut response = Self {
            id: item.id,
            seq: item.seq,
            kind: ItemKind::Place.as_str(),
            author: item.author.map(author),
            place: None,
            custom: None,
            quick_code: None,
            system_code: None,
            created_at: item.created_at,
        };
        match item.body {
            ItemBody::Place(place) => {
                response.place = place.map(|place| ChatPlaceResponse {
                    available: !place.hidden,
                    card: place.into(),
                });
            }
            ItemBody::Custom(place) => {
                response.custom = Some(CustomPlaceResponse {
                    name: place.name().to_owned(),
                    address: place.address().to_owned(),
                });
            }
            ItemBody::QuickReply(reply) => {
                response.kind = ItemKind::QuickReply.as_str();
                response.quick_code = Some(reply.as_str());
            }
            ItemBody::System(event) => {
                response.kind = ItemKind::System.as_str();
                response.system_code = Some(event.as_str());
            }
        }
        response
    }
}

/// The plan's pending pick (P36).
#[derive(Serialize, ToSchema)]
pub struct PendingPickResponse {
    /// A UUID.
    #[schema(value_type = String)]
    pub id: Uuid,
    /// The proposed place card. A UUID.
    #[schema(value_type = String)]
    pub item_id: Uuid,
    /// `me` or `partner`.
    #[schema(example = "partner")]
    pub proposed_by: &'static str,
}

impl From<PendingPickView> for PendingPickResponse {
    fn from(pick: PendingPickView) -> Self {
        Self {
            id: pick.id,
            item_id: pick.item_id,
            proposed_by: author(pick.proposed_by),
        }
    }
}

/// A plan as the caller may see it.
#[derive(Serialize, ToSchema)]
pub struct PlanDetailResponse {
    /// A UUID.
    #[schema(value_type = String, example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub id: Uuid,
    /// `together` or `surprise`.
    #[schema(example = "together")]
    pub mode: &'static str,
    #[schema(value_type = String, format = DateTime)]
    pub starts_at: DateTime<Utc>,
    #[schema(example = 500000)]
    pub outing_budget_vnd: i64,
    /// `active` or `cancelled`. An active plan whose start time has passed
    /// is history (read only).
    #[schema(example = "active")]
    pub status: &'static str,
    /// `by_user` or `unlinked` when cancelled, else `null`.
    #[schema(required = true, example = json!(null))]
    pub cancel_reason: Option<&'static str>,
    /// The caller's own gift budget, or `null`. Never the partner's.
    #[schema(required = true, example = 300000)]
    pub my_gift_budget_vnd: Option<i64>,
    /// The caller's own private nickname for the partner on a together
    /// plan of the caller's current couple, else `null` (the app shows
    /// "Người ấy"). The same in every response that returns a plan. Never
    /// the nickname the partner chose; always `null` on a surprise plan.
    #[schema(value_type = Option<String>, required = true, example = "Gấu")]
    pub partner_label: Option<String>,
    /// Surprise plans only (seen by their creator only), else `null`.
    #[schema(required = true, example = json!(null))]
    pub partner_area: Option<String>,
    pub my_location_set: bool,
    /// Together plans only: whether the partner has shared a location for
    /// this plan (never where). `null` on a surprise plan.
    #[schema(required = true, example = false)]
    pub partner_location_set: Option<bool>,
    /// Every chat line in order.
    pub items: Vec<ChatItemResponse>,
    #[schema(required = true)]
    pub pending_pick: Option<PendingPickResponse>,
    /// The chat line of the chosen place, or `null`. A UUID.
    #[schema(value_type = Option<String>, required = true)]
    pub confirmed_item_id: Option<Uuid>,
}

impl From<PlanDetail> for PlanDetailResponse {
    fn from(plan: PlanDetail) -> Self {
        Self {
            id: plan.id,
            mode: plan.mode.as_str(),
            starts_at: plan.starts_at,
            outing_budget_vnd: plan.outing_budget_vnd,
            status: plan.status.as_str(),
            cancel_reason: plan.cancel_reason.map(|reason| reason.as_str()),
            my_gift_budget_vnd: plan.my_gift_budget_vnd,
            partner_label: plan.partner_label,
            partner_area: plan.partner_area,
            my_location_set: plan.my_location_set,
            partner_location_set: plan.partner_location_set,
            items: plan.items.into_iter().map(Into::into).collect(),
            pending_pick: plan.pending_pick.map(Into::into),
            confirmed_item_id: plan.confirmed_item_id,
        }
    }
}

/// One row of the plan list.
#[derive(Serialize, ToSchema)]
pub struct PlanSummaryResponse {
    /// A UUID.
    #[schema(value_type = String, example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub id: Uuid,
    /// `together` or `surprise`.
    #[schema(example = "together")]
    pub mode: &'static str,
    #[schema(value_type = String, format = DateTime)]
    pub starts_at: DateTime<Utc>,
    #[schema(example = 500000)]
    pub outing_budget_vnd: i64,
    /// `active` or `cancelled`.
    #[schema(example = "active")]
    pub status: &'static str,
    /// `by_user` or `unlinked` when cancelled, else `null`; the same value
    /// as in the plan detail.
    #[schema(required = true, example = json!(null))]
    pub cancel_reason: Option<&'static str>,
    /// The confirmed place, or `null` before one is chosen.
    #[schema(required = true, example = "Cà phê Mây")]
    pub confirmed_place_name: Option<String>,
}

impl From<PlanSummary> for PlanSummaryResponse {
    fn from(plan: PlanSummary) -> Self {
        Self {
            id: plan.id,
            mode: plan.mode.as_str(),
            starts_at: plan.starts_at,
            outing_budget_vnd: plan.outing_budget_vnd,
            status: plan.status.as_str(),
            cancel_reason: plan.cancel_reason.map(|reason| reason.as_str()),
            confirmed_place_name: plan.confirmed_place_name,
        }
    }
}

/// One page of plans.
#[derive(Serialize, ToSchema)]
pub struct PlanListResponse {
    pub items: Vec<PlanSummaryResponse>,
    #[schema(example = 1)]
    pub page: u32,
    #[schema(example = 50)]
    pub per_page: u32,
    /// Number of plans in the scope over all pages.
    #[schema(example = 3)]
    pub total: i64,
}

impl From<Paged<PlanSummary>> for PlanListResponse {
    fn from(paged: Paged<PlanSummary>) -> Self {
        Self {
            items: paged.items.into_iter().map(Into::into).collect(),
            page: paged.page,
            per_page: paged.per_page,
            total: paged.total,
        }
    }
}

/// Body of `GET /api/v1/date-plans/{id}/suggestions`: the suggested places,
/// best first. The same card as place search, so no coordinates; and no
/// score, distance or midpoint, from which the partner's location could be
/// worked out (P33).
#[derive(Serialize, ToSchema)]
pub struct SuggestionsResponse {
    /// At most 10.
    pub items: Vec<PlaceCardResponse>,
}

impl From<Vec<Place>> for SuggestionsResponse {
    fn from(places: Vec<Place>) -> Self {
        Self {
            items: places.into_iter().map(Into::into).collect(),
        }
    }
}
