//! Request and response shapes for the wish list. Responses never carry
//! analysis results: a wish is saved as written, with no preview (spec §6.4,
//! P23). None of these types derive `Debug`, so a wish text cannot end up in
//! a log by accident.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::modules::wishes::domain::Wish;

#[derive(Serialize, ToSchema)]
pub struct WishResponse {
    /// A UUID.
    #[schema(value_type = String, example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub id: Uuid,
    /// One line: trimmed, whitespace and newlines collapsed to single
    /// spaces, 1-200 characters.
    #[schema(example = "Dạo này mệt quá, rất muốn có hộp nến thơm tầm 300k")]
    pub body: String,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: DateTime<Utc>,
    #[schema(value_type = String, format = DateTime)]
    pub updated_at: DateTime<Utc>,
}

impl From<Wish> for WishResponse {
    fn from(wish: Wish) -> Self {
        Self {
            id: wish.id,
            body: wish.body,
            created_at: wish.created_at,
            updated_at: wish.updated_at,
        }
    }
}

/// Body of `GET /api/v1/wishes`.
#[derive(Serialize, ToSchema)]
pub struct WishesResponse {
    /// Oldest first, at most 100.
    pub wishes: Vec<WishResponse>,
}

impl From<Vec<Wish>> for WishesResponse {
    fn from(wishes: Vec<Wish>) -> Self {
        Self {
            wishes: wishes.into_iter().map(WishResponse::from).collect(),
        }
    }
}

/// Body of `POST /api/v1/wishes` and `PATCH /api/v1/wishes/{id}`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct WishRequest {
    /// Free text, one line. Trimmed and whitespace collapsed; 1-200
    /// characters after that.
    #[schema(example = "Dạo này mệt quá, rất muốn có hộp nến thơm tầm 300k")]
    pub body: String,
}
