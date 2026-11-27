use uuid::Uuid;

use crate::modules::text_analysis::domain::WishAnalysis;

/// Internal only: `owner_id` comes from the calling use case, never from a
/// client.
#[derive(Debug, Clone, Copy)]
pub struct GetAnalyzedWishesQuery {
    pub owner_id: Uuid,
}

/// One wish as gift selection sees it: its id and what the analyser read in
/// it. The wish text itself is deliberately not here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyzedWish {
    pub wish_id: Uuid,
    pub analysis: WishAnalysis,
}
