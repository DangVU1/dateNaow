use std::fmt;

use crate::modules::gifts::domain::{GiftIdeaFields, GiftIdeaInput, MAX_PRICE_VND};
use crate::shared::actor::Actor;
use crate::shared::error::FieldErrors;

/// A gift idea as the admin typed it, for create and for update (which
/// replaces every field). A missing price is `None`.
#[derive(Clone, PartialEq, Eq)]
pub struct GiftIdeaDraft {
    pub name: String,
    /// A dictionary gift type name such as "Nến thơm"; blank means none.
    pub gift_type: Option<String>,
    pub price_min_vnd: Option<i64>,
    pub price_max_vnd: Option<i64>,
    pub tags: Vec<String>,
    /// Occasion codes (P56).
    pub occasions: Vec<String>,
}

impl GiftIdeaDraft {
    /// Checks the draft and reports every failing field: a missing price is
    /// `required`; every other rule is [`GiftIdeaFields::validate`]'s. A
    /// field already reported as `required` gets no other code.
    pub fn validate(&self) -> Result<GiftIdeaFields, FieldErrors> {
        let mut errors = FieldErrors::new();
        // A missing value gets a valid placeholder, so the domain check does
        // not report it a second time.
        let price_min_vnd = self.price_min_vnd.unwrap_or_else(|| {
            push(&mut errors, "price_min_vnd", "required");
            0
        });
        let price_max_vnd = self.price_max_vnd.unwrap_or_else(|| {
            push(&mut errors, "price_max_vnd", "required");
            MAX_PRICE_VND
        });

        let input = GiftIdeaInput {
            name: self.name.clone(),
            gift_type: self.gift_type.clone(),
            price_min_vnd,
            price_max_vnd,
            tags: self.tags.clone(),
            occasions: self.occasions.clone(),
        };
        match GiftIdeaFields::validate(&input) {
            Ok(fields) if errors.is_empty() => Ok(fields),
            Ok(_) => Err(errors),
            Err(domain_errors) => {
                for (field, codes) in domain_errors {
                    if errors.contains_key(&field) {
                        continue;
                    }
                    for code in codes {
                        push(&mut errors, &field, &code);
                    }
                }
                Err(errors)
            }
        }
    }
}

/// Written by hand: names, tags and prices never reach a log (P63).
impl fmt::Debug for GiftIdeaDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GiftIdeaDraft").finish_non_exhaustive()
    }
}

fn push(errors: &mut FieldErrors, field: &str, code: &str) {
    let codes = errors.entry(field.to_owned()).or_default();
    if !codes.iter().any(|c| c == code) {
        codes.push(code.to_owned());
    }
}

#[derive(Debug, Clone)]
pub struct CreateGiftIdeaCommand {
    pub actor: Actor,
    pub input: GiftIdeaDraft,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> GiftIdeaDraft {
        GiftIdeaDraft {
            name: "Hộp nến".to_owned(),
            gift_type: None,
            price_min_vnd: Some(100_000),
            price_max_vnd: Some(200_000),
            tags: Vec::new(),
            occasions: Vec::new(),
        }
    }

    #[test]
    fn valid_draft_becomes_fields() {
        let fields = draft().validate().expect("valid");
        assert_eq!(fields.name, "Hộp nến");
        assert_eq!(
            (fields.price_min_vnd, fields.price_max_vnd),
            (100_000, 200_000)
        );
    }

    #[test]
    fn missing_prices_are_required_and_reported_once() {
        let mut d = draft();
        d.name = String::new();
        d.price_min_vnd = None;
        d.price_max_vnd = None;
        let errors = d.validate().expect_err("rejected");
        assert_eq!(errors["name"], ["required"]);
        assert_eq!(errors["price_min_vnd"], ["required"]);
        assert_eq!(errors["price_max_vnd"], ["required"]);
        assert_eq!(errors.len(), 3, "{errors:?}");

        // A given minimum with a missing maximum is not `min_above_max`.
        let mut d = draft();
        d.price_min_vnd = Some(MAX_PRICE_VND);
        d.price_max_vnd = None;
        let errors = d.validate().expect_err("rejected");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors["price_max_vnd"], ["required"]);

        // A missing price alone fails even when the rest is valid.
        let mut d = draft();
        d.price_min_vnd = None;
        let errors = d.validate().expect_err("rejected");
        assert_eq!(errors.len(), 1, "{errors:?}");
    }

    #[test]
    fn debug_hides_names_tags_and_prices() {
        let mut d = draft();
        d.name = "Quà Bí Mật".to_owned();
        d.tags = vec!["thư giãn".to_owned()];
        let printed = format!("{d:?}");
        assert!(!printed.contains("Bí Mật"), "{printed}");
        assert!(!printed.contains("thư giãn"), "{printed}");
        assert!(!printed.contains("100000"), "{printed}");
    }
}
