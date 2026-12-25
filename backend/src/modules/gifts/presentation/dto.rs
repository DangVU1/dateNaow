//! Request and response shapes of the gift idea admin API, of the gift
//! suggestion API (Task 6) and of the cat's next bubble (Task 7). None of
//! these types derive `Debug`, so names, tags, prices, budgets and occasion
//! keys cannot end up in a log by accident (P63).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

use crate::modules::gifts::application::create_gift_idea::GiftIdeaDraft;
use crate::modules::gifts::application::list_occasions::{CalendarKind, OccasionItem};
use crate::modules::gifts::application::next_cat_bubble::CatBubble;
use crate::modules::gifts::application::suggest_gift::GiftSuggestion;
use crate::modules::gifts::domain::{GiftIdea, OccasionKey, OccasionKind, ReminderStage};
use crate::shared::extract::double_option;
use crate::shared::pagination::Paged;

/// The nine occasion codes a gift idea can fit (P56), for the OpenAPI
/// document only: the domain `OccasionTag` stays free of `utoipa`. Requests
/// carry the codes as text, so an unknown value answers 422
/// `invalid_occasion`.
#[derive(ToSchema)]
#[schema(as = GiftOccasion)]
#[allow(dead_code)]
#[serde(rename_all = "snake_case")]
pub enum GiftOccasionSchema {
    Valentine,
    WhiteValentine,
    WomensDay,
    VnWomensDay,
    MensDay,
    Christmas,
    Qixi,
    Birthday,
    Anniversary,
}

/// Query of `GET /api/v1/admin/gift-ideas`. Values are validated by the use
/// case, so a bad value answers 422 with the field name.
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminGiftIdeasParams {
    /// Finds ideas whose name contains this text, ignoring accents, case and
    /// punctuation (`nen thom` finds `Nến thơm`). No wildcards. 1-60
    /// characters after that (`invalid` when only punctuation is left,
    /// `too_long`). Missing or blank: every idea.
    #[param(example = "nen thom")]
    pub q: Option<String>,
    /// `true`: only hidden ideas; `false`: only visible ones (anything else:
    /// `invalid_choice`). Missing: both.
    #[param(value_type = Option<bool>, example = false)]
    pub hidden: Option<String>,
    /// Starts at 1 (default 1). Not a whole number: 422 `invalid`.
    #[param(value_type = Option<u32>, minimum = 1, example = 1)]
    pub page: Option<String>,
    /// 1-100 (default 50). Not a whole number: 422 `invalid`.
    #[param(value_type = Option<u32>, minimum = 1, maximum = 100, example = 50)]
    pub per_page: Option<String>,
}

/// Body of `POST /api/v1/admin/gift-ideas` and `PATCH
/// /api/v1/admin/gift-ideas/{id}` (PATCH replaces every field). A missing
/// `name` or price answers 422 `required` with its name; a value of the
/// wrong type or an unknown field is 400 `invalid_json`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GiftIdeaRequest {
    /// 1-60 characters, one line.
    #[serde(default)]
    #[schema(example = "Hộp nến thơm handmade", required = true)]
    pub name: String,
    /// A gift name of the keyword dictionary (`GET
    /// /api/v1/admin/gift-types`), 1-60 characters, no control characters.
    /// Missing, `null` or blank: none.
    #[serde(default)]
    #[schema(example = "Nến thơm")]
    pub gift_type: Option<String>,
    /// Lowest price in VND, 0-100 000 000.
    #[serde(default)]
    #[schema(value_type = i64, example = 200000, required = true)]
    pub price_min_vnd: Option<i64>,
    /// Highest price in VND, 0-100 000 000 and at least `price_min_vnd`
    /// (else `min_above_max`, reported on this field).
    #[serde(default)]
    #[schema(value_type = i64, example = 400000, required = true)]
    pub price_max_vnd: Option<i64>,
    /// At most 10 dictionary-style phrases; stored normalised, without
    /// duplicates. Missing or `null`: no tags.
    #[serde(default)]
    #[schema(example = json!(["thư giãn", "handmade"]))]
    pub tags: Option<Vec<String>>,
    /// Occasion codes the idea fits, without duplicates. Missing or `null`:
    /// none.
    #[serde(default)]
    #[schema(value_type = Option<Vec<GiftOccasionSchema>>, example = json!(["valentine", "birthday"]))]
    pub occasions: Option<Vec<String>>,
}

impl From<GiftIdeaRequest> for GiftIdeaDraft {
    fn from(request: GiftIdeaRequest) -> Self {
        Self {
            name: request.name,
            gift_type: request.gift_type,
            price_min_vnd: request.price_min_vnd,
            price_max_vnd: request.price_max_vnd,
            tags: request.tags.unwrap_or_default(),
            occasions: request.occasions.unwrap_or_default(),
        }
    }
}

/// Every field of a gift idea, for admins.
#[derive(Serialize, ToSchema)]
pub struct AdminGiftIdeaResponse {
    /// A UUID.
    #[schema(value_type = String, example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub id: Uuid,
    #[schema(example = "Hộp nến thơm handmade")]
    pub name: String,
    /// `null`: no gift type.
    #[schema(example = "Nến thơm")]
    pub gift_type: Option<String>,
    #[schema(example = 200000)]
    pub price_min_vnd: i64,
    #[schema(example = 400000)]
    pub price_max_vnd: i64,
    #[schema(example = json!(["thư giãn", "handmade"]))]
    pub tags: Vec<String>,
    #[schema(value_type = Vec<GiftOccasionSchema>, example = json!(["valentine", "birthday"]))]
    pub occasions: Vec<&'static str>,
    /// Hidden ideas are never suggested.
    #[schema(example = false)]
    pub hidden: bool,
}

impl From<GiftIdea> for AdminGiftIdeaResponse {
    fn from(idea: GiftIdea) -> Self {
        let fields = idea.fields;
        Self {
            id: idea.id,
            name: fields.name,
            gift_type: fields.gift_type,
            price_min_vnd: fields.price_min_vnd,
            price_max_vnd: fields.price_max_vnd,
            tags: fields.tags,
            occasions: fields.occasions.iter().map(|o| o.as_str()).collect(),
            hidden: idea.hidden,
        }
    }
}

/// One page of gift ideas for admins, ordered by name.
#[derive(Serialize, ToSchema)]
pub struct AdminGiftIdeaListResponse {
    pub items: Vec<AdminGiftIdeaResponse>,
    #[schema(example = 1)]
    pub page: u32,
    #[schema(example = 50)]
    pub per_page: u32,
    /// Number of ideas matching the filter over all pages.
    #[schema(example = 40)]
    pub total: i64,
}

impl From<Paged<GiftIdea>> for AdminGiftIdeaListResponse {
    fn from(paged: Paged<GiftIdea>) -> Self {
        Self {
            items: paged.items.into_iter().map(Into::into).collect(),
            page: paged.page,
            per_page: paged.per_page,
            total: paged.total,
        }
    }
}

/// The gift types an idea may have: the distinct gift names of the keyword
/// dictionary, sorted.
#[derive(Serialize, ToSchema)]
pub struct GiftTypesResponse {
    #[schema(example = json!(["Bánh kem", "Nến thơm", "Son"]))]
    pub items: Vec<String>,
}

#[cfg(test)]
mod tests {
    use utoipa::PartialSchema;

    use crate::modules::gifts::domain::OccasionTag;

    use super::GiftOccasionSchema;

    #[test]
    fn occasion_schema_lists_exactly_the_domain_occasion_tags() {
        let schema = serde_json::to_value(GiftOccasionSchema::schema()).expect("schema json");
        let listed: Vec<&str> = schema["enum"]
            .as_array()
            .expect("enum")
            .iter()
            .map(|v| v.as_str().expect("string"))
            .collect();
        let domain: Vec<&str> = OccasionTag::ALL.iter().map(|t| t.as_str()).collect();
        assert_eq!(listed, domain);
    }
}

/// Answer of `GET /api/v1/gifts/occasions`: the caller's calendar
/// occasions of the next 365 days, by date (P52).
#[derive(Serialize, ToSchema)]
pub struct GiftOccasionsResponse {
    pub items: Vec<GiftOccasionItemResponse>,
}

/// One calendar occasion of the caller.
#[derive(Serialize, ToSchema)]
pub struct GiftOccasionItemResponse {
    /// The occasion key to send back in bodies (never in a URL, P59).
    #[schema(example = "valentine-2027-02-14")]
    pub key: String,
    /// `holiday`, `birthday` (from the caller's own notes) or
    /// `anniversary` (of the current couple).
    #[schema(example = "holiday")]
    pub kind: &'static str,
    /// The holiday code (`valentine`, `white_valentine`, `womens_day`,
    /// `vn_womens_day`, `mens_day`, `christmas`, `qixi`) or `null`.
    #[schema(required = true, example = "valentine")]
    pub holiday: Option<&'static str>,
    #[schema(value_type = String, format = Date, example = "2027-02-14")]
    pub date: NaiveDate,
    /// Days from today (Vietnam time), 0 on the day.
    #[schema(example = 64)]
    pub days_left: i64,
    /// The caller's own gift budget for it: the first plan on that day if
    /// any (earliest start, then id), else the occasion's. `null` when not
    /// set. Nobody else ever sees it.
    #[schema(required = true, example = 500000)]
    pub my_budget_vnd: Option<i64>,
}

impl From<OccasionItem> for GiftOccasionItemResponse {
    fn from(item: OccasionItem) -> Self {
        let (kind, holiday) = match item.kind {
            CalendarKind::Holiday(holiday) => ("holiday", Some(holiday.as_str())),
            CalendarKind::Birthday => ("birthday", None),
            CalendarKind::Anniversary => ("anniversary", None),
        };
        Self {
            key: item.key.to_string(),
            kind,
            holiday,
            date: item.date,
            days_left: item.days_left,
            my_budget_vnd: item.my_budget_vnd,
        }
    }
}

/// Body of `PUT /api/v1/gifts/budget`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OccasionBudgetRequest {
    /// An occasion key: from `GET /api/v1/gifts/occasions`, `plan-{id}` or
    /// `casual-{today}`.
    #[schema(example = "valentine-2027-02-14")]
    pub occasion: String,
    /// Required, but may be `null` to delete it. 0 - 100 000 000 VND.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<i64>, required = true, example = 500000)]
    pub amount_vnd: Option<Option<i64>>,
}

/// Answer of `PUT /api/v1/gifts/budget`: the caller's own amount.
#[derive(Serialize, ToSchema)]
pub struct OccasionBudgetResponse {
    /// `null` when deleted.
    #[schema(required = true, example = 500000)]
    pub amount_vnd: Option<i64>,
}

/// Body of `POST /api/v1/gifts/suggestion`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GiftSuggestionRequest {
    #[schema(example = "casual-2026-12-12")]
    pub occasion: String,
    /// `true`: start again from the best gift ("Gợi ý quà"); `false` or
    /// missing: the next gift not shown yet ("Gợi ý khác").
    #[serde(default)]
    #[schema(example = true)]
    pub restart: bool,
}

/// Answer of `POST /api/v1/gifts/suggestion`.
#[derive(Serialize, ToSchema)]
pub struct GiftSuggestionResponse {
    /// `null` when no gift fits the budget or every gift of this round was
    /// shown (at most 10).
    #[schema(required = true)]
    pub suggestion: Option<GiftSuggestionBody>,
}

/// A suggested gift: only its name, price and reason (P59). Never a wish
/// id, an idea id, a source or a score.
#[derive(Serialize, ToSchema)]
#[schema(as = GiftSuggestion)]
pub struct GiftSuggestionBody {
    #[schema(example = "Nến thơm")]
    pub gift_name: String,
    pub price: GiftPriceResponse,
    pub reason: GiftReasonResponse,
}

/// A price range in VND; both ends are equal for a single price.
#[derive(Serialize, ToSchema)]
#[schema(as = GiftPrice)]
pub struct GiftPriceResponse {
    #[schema(example = 300000)]
    pub min_vnd: i64,
    #[schema(example = 300000)]
    pub max_vnd: i64,
}

/// Why the gift is suggested; the app writes the cat's sentence (P55).
#[derive(Serialize, ToSchema)]
#[schema(as = GiftReason)]
pub struct GiftReasonResponse {
    /// `very_wanted`, `liked_tag`, `occasion` or `budget_fit`.
    #[schema(example = "liked_tag")]
    pub kind: &'static str,
    /// The liked tag for `liked_tag`, else `null`.
    #[schema(required = true, example = "thư giãn")]
    pub tag: Option<String>,
}

impl From<GiftSuggestion> for GiftSuggestionBody {
    fn from(suggestion: GiftSuggestion) -> Self {
        Self {
            gift_name: suggestion.gift_name,
            price: GiftPriceResponse {
                min_vnd: suggestion.price_min_vnd,
                max_vnd: suggestion.price_max_vnd,
            },
            reason: GiftReasonResponse {
                kind: suggestion.reason.kind.as_str(),
                tag: suggestion.reason.tag,
            },
        }
    }
}

/// Body of `POST /api/v1/gifts/answer`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GiftAnswerRequest {
    #[schema(example = "valentine-2027-02-14")]
    pub occasion: String,
    /// `chosen` (the gift being shown), `self`, `none`, or for a holiday,
    /// birthday or anniversary only, `dismiss` or `ready`.
    #[schema(example = "chosen")]
    pub answer: String,
}

/// Body of `POST /api/v1/cat/next`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CatNextRequest {
    /// The page asking: `home` (every kind of bubble) or `date_plan` (only
    /// that plan's gift suggestion). Anything else: 422 `invalid_choice`.
    #[schema(example = "home")]
    pub context: String,
    /// The plan of a `date_plan` page (a UUID): required there, not
    /// allowed with `home`. Sent in the body, never in a URL (P59).
    #[serde(default)]
    #[schema(example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub plan_id: Option<String>,
}

/// Answer of `POST /api/v1/cat/next`.
#[derive(Serialize, ToSchema)]
pub struct CatNextResponse {
    /// `null`: the cat has nothing to say now.
    #[schema(required = true)]
    pub bubble: Option<CatBubbleResponse>,
}

/// One bubble of the cat; the app writes its sentences and buttons (P50,
/// P53). Never a wish's text or id, nor anybody else's budget.
#[derive(Serialize, ToSchema)]
#[schema(as = CatBubble)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CatBubbleResponse {
    /// A reminder before a holiday, birthday or anniversary: `early` in
    /// T-7..T-4 when not prepared, `late` in T-3..T-1, each once.
    Reminder {
        /// `early` or `late`.
        #[schema(example = "early")]
        stage: &'static str,
        /// The caller sees a plan on that day, or set a gift budget for the
        /// occasion. Always `false` for `early`.
        #[schema(example = false)]
        prepared: bool,
        /// A plan the caller sees is on that day ("bạn đã sẵn sàng cho buổi
        /// date chưa?"); `prepared` without it means a budget only. Always
        /// `false` for `early`.
        #[schema(example = false)]
        has_plan: bool,
        /// Days from today (Vietnam time), 1-7.
        #[schema(example = 5)]
        days_left: u32,
        occasion: CatOccasionResponse,
    },
    /// A random gift suggestion for an upcoming plan, at most once per
    /// window of the plan and once a day.
    Gift {
        occasion: CatOccasionResponse,
        /// The caller has no gift budget for this plan yet: ask it first
        /// (`PUT /api/v1/gifts/budget`); `suggestion` is then `null`.
        #[schema(example = false)]
        budget_required: bool,
        /// With a budget: the first gift of a new round, now the one being
        /// shown (as `POST /api/v1/gifts/suggestion` with `restart`, without
        /// spending one of its 30 calls). `null` when nothing fits.
        #[schema(required = true)]
        suggestion: Option<GiftSuggestionBody>,
    },
}

/// The occasion of a bubble. Its `key` is what the gift routes take.
#[derive(Serialize, ToSchema)]
#[schema(as = CatOccasion)]
pub struct CatOccasionResponse {
    #[schema(example = "valentine-2027-02-14")]
    pub key: String,
    /// `holiday`, `birthday`, `anniversary` or `date_plan`.
    #[schema(example = "holiday")]
    pub kind: &'static str,
    /// The holiday code, or `null`.
    #[schema(required = true, example = "valentine")]
    pub holiday: Option<&'static str>,
    /// `null` for a plan.
    #[schema(value_type = Option<String>, format = Date, required = true, example = "2027-02-14")]
    pub date: Option<NaiveDate>,
    /// The plan of a `date_plan` occasion, else `null`.
    #[schema(value_type = Option<String>, required = true, example = json!(null))]
    pub plan_id: Option<Uuid>,
}

impl From<OccasionKey> for CatOccasionResponse {
    fn from(key: OccasionKey) -> Self {
        let (kind, holiday, plan_id) = match key.kind() {
            OccasionKind::Holiday(holiday) => ("holiday", Some(holiday.as_str()), None),
            OccasionKind::Birthday => ("birthday", None, None),
            OccasionKind::Anniversary => ("anniversary", None, None),
            OccasionKind::Plan(plan_id) => ("date_plan", None, Some(plan_id)),
            // The cat never speaks of a casual date.
            OccasionKind::Casual => ("casual", None, None),
        };
        Self {
            key: key.to_string(),
            kind,
            holiday,
            date: key.date(),
            plan_id,
        }
    }
}

impl From<CatBubble> for CatBubbleResponse {
    fn from(bubble: CatBubble) -> Self {
        match bubble {
            CatBubble::Reminder {
                stage,
                prepared,
                has_plan,
                days_left,
                occasion,
            } => Self::Reminder {
                stage: match stage {
                    ReminderStage::Early => "early",
                    ReminderStage::Late => "late",
                },
                prepared,
                has_plan,
                days_left,
                occasion: occasion.into(),
            },
            CatBubble::Gift {
                occasion,
                budget_required,
                suggestion,
            } => Self::Gift {
                occasion: occasion.into(),
                budget_required,
                suggestion: suggestion.map(Into::into),
            },
        }
    }
}
