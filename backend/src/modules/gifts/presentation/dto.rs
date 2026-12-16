//! Request and response shapes of the gift idea admin API. None of these
//! types derive `Debug`, so names, tags and prices cannot end up in a log by
//! accident (P63).

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

use crate::modules::gifts::application::create_gift_idea::GiftIdeaDraft;
use crate::modules::gifts::domain::GiftIdea;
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
