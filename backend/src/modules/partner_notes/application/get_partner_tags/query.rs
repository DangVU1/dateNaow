use std::collections::BTreeSet;

use uuid::Uuid;

/// Internal only: `author_id` comes from the calling use case, never from a
/// client.
#[derive(Debug, Clone, Copy)]
pub struct GetPartnerTagsQuery {
    pub author_id: Uuid,
}

/// A tag that is liked in one note and disliked in another is only in
/// `disliked`, the same rule `analyze_note` applies within one note.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartnerTags {
    pub liked: BTreeSet<String>,
    pub disliked: BTreeSet<String>,
}
