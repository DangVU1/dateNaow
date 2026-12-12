use std::fmt;

/// Raw query-string values, validated by the handler (DECISIONS #28). Any
/// signed-in user may search (the route requires a valid token), so there is
/// no actor to check.
#[derive(Clone, Default)]
pub struct SearchPlacesQuery {
    pub q: Option<String>,
    /// Exact district, e.g. `Quận 1`.
    pub district: Option<String>,
    pub page: Option<String>,
    pub per_page: Option<String>,
}

/// Written by hand: the search text and district never reach a log (P43).
impl fmt::Debug for SearchPlacesQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SearchPlacesQuery")
            .field("page", &self.page)
            .field("per_page", &self.per_page)
            .finish_non_exhaustive()
    }
}
