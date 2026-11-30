use std::fmt;

use crate::modules::text_analysis::domain::{KeywordKind, NewKeyword};
use crate::shared::actor::Actor;
use crate::shared::error::FieldErrors;

/// A keyword as an admin typed it, for create and for update (which
/// replaces every field).
#[derive(Clone)]
pub struct KeywordInput {
    pub kind: String,
    pub phrase: String,
    pub gift_name: Option<String>,
    pub tags: Vec<String>,
    pub replacement: Option<String>,
}

impl KeywordInput {
    /// `kind`: `required` when blank, `invalid_choice` when unknown. The other
    /// fields follow the rules of [`NewKeyword::validate`], which depend on
    /// the kind, so they are checked only once the kind is valid.
    pub fn validate(&self) -> Result<NewKeyword, FieldErrors> {
        let kind = self.kind.trim();
        let kind = if kind.is_empty() {
            Err("required")
        } else {
            kind.parse::<KeywordKind>().map_err(|_| "invalid_choice")
        };
        match kind {
            Ok(kind) => NewKeyword::validate(
                kind,
                &self.phrase,
                self.gift_name.as_deref(),
                &self.tags,
                self.replacement.as_deref(),
            ),
            Err(code) => Err(FieldErrors::from([(
                "kind".to_owned(),
                vec![code.to_owned()],
            )])),
        }
    }
}

/// Written by hand: only the kind is printed, never the texts.
impl fmt::Debug for KeywordInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeywordInput")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
pub struct CreateKeywordCommand {
    pub actor: Actor,
    pub input: KeywordInput,
}
