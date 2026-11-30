//! Request and response shapes of the admin dictionary API. None of these
//! types derive `Debug`, so phrases cannot end up in a log by accident. The
//! unrecognised-phrase response has only `id`, `phrase` and `user_count`:
//! never a sentence, a user id or a user key (P15).

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

use crate::modules::text_analysis::application::create_keyword::KeywordInput;
use crate::modules::text_analysis::domain::{Keyword, Phrase, UnrecognizedEntry};
use crate::shared::pagination::Paged;

/// The six keyword kinds, for the OpenAPI document only: the domain
/// `KeywordKind` stays free of `utoipa`. Requests and query strings still
/// carry the kind as text, so an unknown value answers 422 `invalid_choice`.
#[derive(ToSchema)]
#[schema(as = KeywordKind)]
#[allow(dead_code)]
#[serde(rename_all = "snake_case")]
pub enum KeywordKindSchema {
    Gift,
    Context,
    Intensity,
    Negation,
    Stopword,
    Alias,
}

/// Query of `GET /api/v1/admin/keywords`. Values are validated by the use
/// case, so a bad value answers 422 with the field name.
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListKeywordsParams {
    /// `gift`, `context`, `intensity`, `negation`, `stopword` or `alias`
    /// (`invalid_choice` otherwise). Missing: every kind.
    #[param(value_type = Option<KeywordKindSchema>, example = "gift")]
    pub kind: Option<String>,
    /// Keeps phrases that start with this text, after normalising it like a
    /// phrase (case, accents in NFC, punctuation and spaces). No wildcards.
    /// At most 60 characters (`too_long`).
    #[param(example = "nến")]
    pub q: Option<String>,
    /// Starts at 1 (default 1). Not a whole number: 422 `invalid`.
    #[param(value_type = Option<u32>, minimum = 1, example = 1)]
    pub page: Option<String>,
    /// 1-100 (default 50). Not a whole number: 422 `invalid`.
    #[param(value_type = Option<u32>, minimum = 1, maximum = 100, example = 50)]
    pub per_page: Option<String>,
}

/// Query of `GET /api/v1/admin/unrecognized-keywords`. There is no
/// parameter for the 3-user threshold: it is fixed on the server.
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PageParams {
    /// Starts at 1 (default 1). Not a whole number: 422 `invalid`.
    #[param(value_type = Option<u32>, minimum = 1, example = 1)]
    pub page: Option<String>,
    /// 1-100 (default 50). Not a whole number: 422 `invalid`.
    #[param(value_type = Option<u32>, minimum = 1, maximum = 100, example = 50)]
    pub per_page: Option<String>,
}

/// Body of `POST /api/v1/admin/keywords` and `PATCH /api/v1/admin/keywords/{id}`
/// (PATCH replaces every field). Missing fields count as blank, so they
/// answer 422 with the field name.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct KeywordRequest {
    /// `gift`, `context`, `intensity`, `negation`, `stopword` or `alias`.
    #[serde(default)]
    #[schema(value_type = KeywordKindSchema, example = "gift", required = true)]
    pub kind: String,
    /// 1-4 syllables, at most 60 characters, no digits; stored normalised.
    /// An `alias` phrase is one syllable.
    #[serde(default)]
    #[schema(example = "nến thơm", required = true)]
    pub phrase: String,
    /// Required for `gift`, not allowed otherwise. 1-60 characters, no
    /// control characters.
    #[serde(default)]
    #[schema(example = "Nến thơm")]
    pub gift_name: Option<String>,
    /// Only for `gift` and `context`: at most 10, each a phrase. Missing or
    /// `null` means no tags.
    #[serde(default)]
    #[schema(example = json!(["thư giãn", "mùi hương"]))]
    pub tags: Option<Vec<String>>,
    /// Required for `alias`, not allowed otherwise: 1-4 syllables.
    #[serde(default)]
    #[schema(example = json!(null))]
    pub replacement: Option<String>,
}

impl From<KeywordRequest> for KeywordInput {
    fn from(request: KeywordRequest) -> Self {
        Self {
            kind: request.kind,
            phrase: request.phrase,
            gift_name: request.gift_name,
            tags: request.tags.unwrap_or_default(),
            replacement: request.replacement,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct KeywordResponse {
    /// A UUID.
    #[schema(value_type = String, example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub id: Uuid,
    #[schema(value_type = KeywordKindSchema, example = "gift")]
    pub kind: &'static str,
    /// Normalised: lower case, NFC, single spaces.
    #[schema(example = "nến thơm")]
    pub phrase: String,
    /// Only for `gift`.
    #[schema(example = "Nến thơm")]
    pub gift_name: Option<String>,
    #[schema(example = json!(["thư giãn", "mùi hương"]))]
    pub tags: Vec<String>,
    /// Only for `alias`.
    #[schema(example = json!(null))]
    pub replacement: Option<String>,
}

impl From<Keyword> for KeywordResponse {
    fn from(keyword: Keyword) -> Self {
        Self {
            id: keyword.id,
            kind: keyword.kind.as_str(),
            phrase: keyword.phrase.into_string(),
            gift_name: keyword.gift_name,
            tags: keyword.tags,
            replacement: keyword.replacement.map(Phrase::into_string),
        }
    }
}

/// One page of keywords, ordered by phrase.
#[derive(Serialize, ToSchema)]
pub struct KeywordListResponse {
    pub items: Vec<KeywordResponse>,
    #[schema(example = 1)]
    pub page: u32,
    #[schema(example = 50)]
    pub per_page: u32,
    /// Number of keywords matching the filter over all pages.
    #[schema(example = 120)]
    pub total: i64,
}

impl From<Paged<Keyword>> for KeywordListResponse {
    fn from(paged: Paged<Keyword>) -> Self {
        Self {
            items: paged.items.into_iter().map(Into::into).collect(),
            page: paged.page,
            per_page: paged.per_page,
            total: paged.total,
        }
    }
}

/// A phrase that the dictionary did not recognise, written by at least 3
/// different users. Nothing else about those users or their texts.
#[derive(Serialize, ToSchema)]
pub struct UnrecognizedKeywordResponse {
    /// A UUID.
    #[schema(value_type = String, example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub id: Uuid,
    /// 1-3 syllables, normalised.
    #[schema(example = "nến sáp ong")]
    pub phrase: String,
    /// Number of different users who wrote it (at least 3).
    #[schema(example = 3)]
    pub user_count: i64,
}

impl From<UnrecognizedEntry> for UnrecognizedKeywordResponse {
    fn from(entry: UnrecognizedEntry) -> Self {
        Self {
            id: entry.id,
            phrase: entry.phrase,
            user_count: entry.user_count,
        }
    }
}

/// One page of unrecognised phrases, most users first, then by phrase.
#[derive(Serialize, ToSchema)]
pub struct UnrecognizedKeywordListResponse {
    pub items: Vec<UnrecognizedKeywordResponse>,
    #[schema(example = 1)]
    pub page: u32,
    #[schema(example = 50)]
    pub per_page: u32,
    /// Number of phrases with at least 3 users over all pages.
    #[schema(example = 4)]
    pub total: i64,
}

impl From<Paged<UnrecognizedEntry>> for UnrecognizedKeywordListResponse {
    fn from(paged: Paged<UnrecognizedEntry>) -> Self {
        Self {
            items: paged.items.into_iter().map(Into::into).collect(),
            page: paged.page,
            per_page: paged.per_page,
            total: paged.total,
        }
    }
}

#[cfg(test)]
mod tests {
    use utoipa::PartialSchema;

    use crate::modules::text_analysis::domain::KeywordKind;

    use super::KeywordKindSchema;

    #[test]
    fn kind_schema_lists_exactly_the_domain_kinds() {
        let schema = serde_json::to_value(KeywordKindSchema::schema()).expect("schema json");
        let listed: Vec<&str> = schema["enum"]
            .as_array()
            .expect("enum")
            .iter()
            .map(|v| v.as_str().expect("string"))
            .collect();
        let domain: Vec<&str> = KeywordKind::ALL.iter().map(|k| k.as_str()).collect();
        assert_eq!(listed, domain);
    }
}
