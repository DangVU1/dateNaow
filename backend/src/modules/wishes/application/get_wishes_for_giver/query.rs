use uuid::Uuid;

use crate::modules::text_analysis::domain::WishAnalysis;

/// Internal only: `giver_id` is the person asking for a gift idea and always
/// comes from the authenticated actor's token, never from a client.
#[derive(Debug, Clone, Copy)]
pub struct GetWishesForGiverQuery {
    pub giver_id: Uuid,
}

/// One wish of the giver's linked partner as gift selection sees it: its id
/// and what the analyser read in it. The wish text itself is deliberately
/// not here, and `wish_id` never leaves the `gifts` application layer.
///
/// `Debug` prints gift names, tags and the price the analyser read: never
/// log it (plan 4 Global Constraints).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyzedWish {
    pub wish_id: Uuid,
    pub analysis: WishAnalysis,
}
