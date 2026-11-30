//! Page parameters for paginated lists (P30): `page` starts at 1 and
//! defaults to 1; `per_page` defaults to 50 and is at most 100.
//!
//! Pure types, so repository traits in a domain layer can use them.

use std::collections::BTreeMap;

use serde::Serialize;

pub const DEFAULT_PER_PAGE: u32 = 50;
pub const MAX_PER_PAGE: u32 = 100;

/// A validated page request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    page: u32,
    per_page: u32,
}

impl Page {
    /// A missing value takes its default. `page` 0, `per_page` 0 or above
    /// 100 give `{"page" | "per_page": ["out_of_range"]}` (same shape as
    /// `shared::error::FieldErrors`).
    pub fn new(
        page: Option<u32>,
        per_page: Option<u32>,
    ) -> Result<Self, BTreeMap<String, Vec<String>>> {
        let page = page.unwrap_or(1);
        let per_page = per_page.unwrap_or(DEFAULT_PER_PAGE);
        let mut errors = BTreeMap::new();
        if page == 0 {
            errors.insert("page".to_owned(), vec!["out_of_range".to_owned()]);
        }
        if per_page == 0 || per_page > MAX_PER_PAGE {
            errors.insert("per_page".to_owned(), vec!["out_of_range".to_owned()]);
        }
        if errors.is_empty() {
            Ok(Self { page, per_page })
        } else {
            Err(errors)
        }
    }

    /// Like [`Page::new`], from raw query-string values: a value that is not
    /// a whole number from 0 to 4294967295 (e.g. `abc`, `-1` or empty) gives
    /// `invalid` for that field.
    pub fn from_query(
        page: Option<&str>,
        per_page: Option<&str>,
    ) -> Result<Self, BTreeMap<String, Vec<String>>> {
        fn number(raw: Option<&str>) -> Result<Option<u32>, ()> {
            raw.map(|value| value.parse::<u32>().map_err(|_| ()))
                .transpose()
        }
        let (page, per_page) = match (number(page), number(per_page)) {
            (Ok(page), Ok(per_page)) => (page, per_page),
            (page, per_page) => {
                let mut errors = BTreeMap::new();
                for (field, value) in [("page", page), ("per_page", per_page)] {
                    if value.is_err() {
                        errors.insert(field.to_owned(), vec!["invalid".to_owned()]);
                    }
                }
                // A field that did parse still reports its range error.
                let page = page.ok().flatten();
                let per_page = per_page.ok().flatten();
                if let Err(range) = Self::new(page, per_page) {
                    for (field, codes) in range {
                        errors.entry(field).or_insert(codes);
                    }
                }
                return Err(errors);
            }
        };
        Self::new(page, per_page)
    }

    pub fn page(self) -> u32 {
        self.page
    }

    pub fn per_page(self) -> u32 {
        self.per_page
    }

    /// SQL `LIMIT`.
    pub fn limit(self) -> i64 {
        i64::from(self.per_page)
    }

    /// SQL `OFFSET`; cannot overflow (`u32 * u32` fits in `i64`).
    pub fn offset(self) -> i64 {
        i64::from(self.page - 1) * i64::from(self.per_page)
    }
}

/// One page of a list, with the total number of items over all pages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Paged<T> {
    pub items: Vec<T>,
    pub page: u32,
    pub per_page: u32,
    pub total: i64,
}

impl<T> Paged<T> {
    pub fn new(items: Vec<T>, page: Page, total: i64) -> Self {
        Self {
            items,
            page: page.page,
            per_page: page.per_page,
            total,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_first_page_of_fifty() {
        let page = Page::new(None, None).expect("defaults");
        assert_eq!((page.page(), page.per_page()), (1, 50));
        assert_eq!((page.limit(), page.offset()), (50, 0));
    }

    #[test]
    fn offset_counts_earlier_pages() {
        let page = Page::new(Some(3), Some(20)).expect("valid");
        assert_eq!((page.limit(), page.offset()), (20, 40));
        let last = Page::new(Some(u32::MAX), Some(MAX_PER_PAGE)).expect("valid");
        assert_eq!(last.offset(), i64::from(u32::MAX - 1) * 100);
    }

    #[test]
    fn rejects_out_of_range_values() {
        let err = Page::new(Some(0), Some(101)).expect_err("both invalid");
        assert_eq!(err["page"], ["out_of_range"]);
        assert_eq!(err["per_page"], ["out_of_range"]);
        let err = Page::new(None, Some(0)).expect_err("per_page 0");
        assert!(!err.contains_key("page"));
        assert!(Page::new(Some(1), Some(100)).is_ok());
    }

    #[test]
    fn from_query_parses_and_reports_invalid_numbers() {
        let page = Page::from_query(Some("2"), Some("20")).expect("valid");
        assert_eq!((page.page(), page.per_page()), (2, 20));
        assert_eq!(Page::from_query(None, None), Page::new(None, None));
        let err = Page::from_query(Some("abc"), Some("-1")).expect_err("not numbers");
        assert_eq!(err["page"], ["invalid"]);
        assert_eq!(err["per_page"], ["invalid"]);
        let err = Page::from_query(Some(""), Some("101")).expect_err("mixed");
        assert_eq!(err["page"], ["invalid"]);
        assert_eq!(err["per_page"], ["out_of_range"]);
        let err = Page::from_query(Some("0"), None).expect_err("page 0");
        assert_eq!(err["page"], ["out_of_range"]);
    }

    #[test]
    fn paged_carries_page_numbers() {
        let page = Page::new(Some(2), Some(10)).expect("valid");
        let paged = Paged::new(vec!["a"], page, 11);
        assert_eq!((paged.page, paged.per_page, paged.total), (2, 10, 11));
    }
}
