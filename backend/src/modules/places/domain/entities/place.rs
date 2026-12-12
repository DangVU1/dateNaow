//! A catalogue place.

use uuid::Uuid;

use crate::modules::places::domain::value_objects::place_fields::PlaceFields;

/// A place in the curated catalogue. Places are hidden, never deleted (P39).
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub id: Uuid,
    pub fields: PlaceFields,
    /// Stored photo file name (`{uuid}.{jpg|png|webp}`), if any.
    pub photo_file: Option<String>,
    /// Hidden places are never recommended.
    pub hidden: bool,
}
