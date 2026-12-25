//! Query-string filters of the admin gift idea list. Values arrive as raw
//! text (DECISIONS #28) and are checked here, after the permission check of
//! the use case. Same rules and codes as the admin place list (P39).

use crate::modules::gifts::domain::search_key;
use crate::shared::error::FieldErrors;
use crate::shared::pagination::Page;

/// Longest search text, counted in characters after [`search_key`].
pub const MAX_SEARCH_CHARS: usize = 60;

/// `q`: missing or blank means no filter. Otherwise it becomes a
/// [`search_key`] of 1-60 characters: `invalid` when nothing is left (e.g.
/// `%` alone, which is punctuation), `too_long` above 60.
pub(crate) fn search(raw: Option<&str>, errors: &mut FieldErrors) -> Option<String> {
    let raw = raw.map(str::trim).filter(|raw| !raw.is_empty())?;
    let key = search_key(raw);
    if key.is_empty() {
        push(errors, "q", "invalid");
        None
    } else if key.chars().count() > MAX_SEARCH_CHARS {
        push(errors, "q", "too_long");
        None
    } else {
        Some(key)
    }
}

/// `hidden`: `true`, `false` or missing; anything else is `invalid_choice`.
pub(crate) fn hidden(raw: Option<&str>, errors: &mut FieldErrors) -> Option<bool> {
    match raw? {
        "true" => Some(true),
        "false" => Some(false),
        _ => {
            push(errors, "hidden", "invalid_choice");
            None
        }
    }
}

/// `page`/`per_page` as in [`Page::from_query`]; their errors are added to
/// `errors`.
pub(crate) fn page(
    page: Option<&str>,
    per_page: Option<&str>,
    errors: &mut FieldErrors,
) -> Option<Page> {
    match Page::from_query(page, per_page) {
        Ok(page) => Some(page),
        Err(page_errors) => {
            errors.extend(page_errors);
            None
        }
    }
}

fn push(errors: &mut FieldErrors, field: &str, code: &str) {
    errors
        .entry(field.to_owned())
        .or_default()
        .push(code.to_owned());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(errors: &FieldErrors, field: &str) -> Vec<String> {
        errors.get(field).cloned().unwrap_or_default()
    }

    #[test]
    fn search_is_normalised_and_limited() {
        let mut errors = FieldErrors::new();
        assert_eq!(search(None, &mut errors), None);
        assert_eq!(search(Some("   "), &mut errors), None);
        assert_eq!(
            search(Some(" NẾN  Thơm "), &mut errors),
            Some("nen thom".to_owned())
        );
        let sixty = "a".repeat(MAX_SEARCH_CHARS);
        assert_eq!(search(Some(&sixty), &mut errors), Some(sixty.clone()));
        assert!(errors.is_empty(), "{errors:?}");

        assert_eq!(search(Some("%_\\"), &mut errors), None);
        assert_eq!(codes(&errors, "q"), ["invalid"]);
        let mut errors = FieldErrors::new();
        assert_eq!(search(Some(&format!("{sixty}a")), &mut errors), None);
        assert_eq!(codes(&errors, "q"), ["too_long"]);
    }

    #[test]
    fn hidden_accepts_only_true_and_false() {
        let mut errors = FieldErrors::new();
        assert_eq!(hidden(None, &mut errors), None);
        assert_eq!(hidden(Some("true"), &mut errors), Some(true));
        assert_eq!(hidden(Some("false"), &mut errors), Some(false));
        assert!(errors.is_empty());
        for bad in ["TRUE", "1", "", "yes"] {
            let mut errors = FieldErrors::new();
            assert_eq!(hidden(Some(bad), &mut errors), None, "{bad}");
            assert_eq!(codes(&errors, "hidden"), ["invalid_choice"], "{bad}");
        }
    }
}
