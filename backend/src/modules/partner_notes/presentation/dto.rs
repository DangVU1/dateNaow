//! Request and response shapes for "Về người ấy". Responses never carry
//! analysis results (spec §6.4, P23). None of these types derive `Debug`, so
//! a note text cannot end up in a log by accident.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::modules::partner_notes::application::list_partner_notes::PartnerNotesOverview;
use crate::modules::partner_notes::application::set_partner_birthday::SetPartnerBirthdayCommand;
use crate::modules::partner_notes::domain::{PartnerBirthday, PartnerNote};
use crate::shared::actor::Actor;
use crate::shared::error::{ApiError, FieldErrors};

#[derive(Serialize, ToSchema)]
pub struct PartnerNoteResponse {
    /// A UUID.
    #[schema(value_type = String, example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub id: Uuid,
    /// Trimmed, whitespace collapsed to single spaces, 1-500 characters.
    #[schema(example = "Thích nến thơm, ghét đồ cay")]
    pub body: String,
    #[schema(value_type = String, format = DateTime)]
    pub created_at: DateTime<Utc>,
    #[schema(value_type = String, format = DateTime)]
    pub updated_at: DateTime<Utc>,
}

impl From<PartnerNote> for PartnerNoteResponse {
    fn from(note: PartnerNote) -> Self {
        Self {
            id: note.id,
            body: note.body,
            created_at: note.created_at,
            updated_at: note.updated_at,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct PartnerBirthdayResponse {
    #[schema(example = 29)]
    pub day: i16,
    #[schema(example = 11)]
    pub month: i16,
    /// `null` when the author does not know the year.
    #[schema(example = 1999)]
    pub year: Option<i16>,
}

impl From<PartnerBirthday> for PartnerBirthdayResponse {
    fn from(birthday: PartnerBirthday) -> Self {
        Self {
            day: birthday.day(),
            month: birthday.month(),
            year: birthday.year(),
        }
    }
}

/// Body of `GET /api/v1/partner-notes`.
#[derive(Serialize, ToSchema)]
pub struct PartnerNotesResponse {
    /// `null` when not set.
    pub birthday: Option<PartnerBirthdayResponse>,
    /// Oldest first, at most 100.
    pub notes: Vec<PartnerNoteResponse>,
}

impl From<PartnerNotesOverview> for PartnerNotesResponse {
    fn from(overview: PartnerNotesOverview) -> Self {
        Self {
            birthday: overview.birthday.map(PartnerBirthdayResponse::from),
            notes: overview
                .notes
                .into_iter()
                .map(PartnerNoteResponse::from)
                .collect(),
        }
    }
}

/// Body of `POST /api/v1/partner-notes` and `PATCH /api/v1/partner-notes/{id}`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PartnerNoteRequest {
    /// Free text. Trimmed and whitespace collapsed; 1-500 characters after that.
    #[schema(example = "Thích nến thơm, ghét đồ cay")]
    pub body: String,
}

/// Body of `PUT /api/v1/partner-notes/birthday`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPartnerBirthdayRequest {
    #[schema(example = 29)]
    pub day: i64,
    #[schema(example = 11)]
    pub month: i64,
    /// Optional. From 1900; with a year the date may not be after today
    /// (Vietnam time).
    #[serde(default)]
    #[schema(example = 1999)]
    pub year: Option<i64>,
}

impl SetPartnerBirthdayRequest {
    /// Numbers too large for the database columns get the same codes as
    /// other out-of-range values.
    pub fn into_command(self, actor: Actor) -> Result<SetPartnerBirthdayCommand, ApiError> {
        let (Ok(day), Ok(month)) = (i16::try_from(self.day), i16::try_from(self.month)) else {
            return Err(validation("date", "invalid_date"));
        };
        let year = self
            .year
            .map(i16::try_from)
            .transpose()
            .map_err(|_| validation("year", "year_out_of_range"))?;
        Ok(SetPartnerBirthdayCommand {
            actor,
            day,
            month,
            year,
        })
    }
}

fn validation(field: &str, code: &str) -> ApiError {
    let mut fields = FieldErrors::new();
    fields.insert(field.to_owned(), vec![code.to_owned()]);
    ApiError::Validation(fields)
}
