//! The key of a gift (P54): what "already chosen" and "already shown" are
//! matched on. A gift type name (the dictionary `gift_name` of a wish item,
//! or the `gift_type` of a gift idea), or `idea:{id}` for an idea without a
//! type. So "Nến thơm" chosen from a wish last year also matches the
//! "Nến thơm" ideas of the catalogue this year.

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

/// A gift key. Type names compare, order and hash without regard to case
/// or Unicode normalisation form, so `Nến thơm` and `nến thơm` are one key.
#[derive(Debug, Clone)]
pub enum GiftKey {
    /// A gift type name, NFC and trimmed when built with [`GiftKey::of_type`].
    Type(String),
    /// A gift idea without a type.
    Idea(Uuid),
}

/// What keys are compared on: the lower-case NFC type name, or the id.
/// Types order before ideas.
#[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Folded {
    Type(String),
    Idea(Uuid),
}

impl GiftKey {
    /// The key of a gift type name, stored NFC and trimmed.
    pub fn of_type(name: &str) -> Self {
        Self::Type(name.nfc().collect::<String>().trim().to_owned())
    }

    /// The stored form: `type:Nến thơm` or `idea:<uuid>`. The type name is
    /// NFC and trimmed but keeps its case, so two stored strings of one key
    /// can differ in case: compare keys as `GiftKey`, not as stored strings.
    pub fn as_stored(&self) -> String {
        match self {
            Self::Type(name) => format!("type:{}", name.nfc().collect::<String>().trim()),
            Self::Idea(id) => format!("idea:{id}"),
        }
    }

    /// Reads a stored form back: `type:{name}` (a non-blank name, made NFC
    /// and trimmed as by [`GiftKey::of_type`]) or `idea:{uuid}`. `None` for
    /// anything else. The inverse of [`GiftKey::as_stored`].
    pub fn from_stored(stored: &str) -> Option<Self> {
        if let Some(name) = stored.strip_prefix("type:") {
            let key = Self::of_type(name);
            return match &key {
                Self::Type(name) if !name.is_empty() => Some(key),
                _ => None,
            };
        }
        let id = stored.strip_prefix("idea:")?;
        Uuid::parse_str(id).ok().map(Self::Idea)
    }

    fn folded(&self) -> Folded {
        match self {
            Self::Type(name) => Folded::Type(name.trim().to_lowercase().nfc().collect()),
            Self::Idea(id) => Folded::Idea(*id),
        }
    }
}

impl PartialEq for GiftKey {
    fn eq(&self, other: &Self) -> bool {
        self.folded() == other.folded()
    }
}

impl Eq for GiftKey {}

impl PartialOrd for GiftKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for GiftKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.folded().cmp(&other.folded())
    }
}

impl Hash for GiftKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.folded().hash(state);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashSet};

    use super::*;

    #[test]
    fn stored_forms() {
        assert_eq!(GiftKey::of_type("  Nến thơm ").as_stored(), "type:Nến thơm");
        let id = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0001);
        assert_eq!(
            GiftKey::Idea(id).as_stored(),
            "idea:01930000-0000-7000-8000-000000000001"
        );
    }

    #[test]
    fn stored_forms_read_back() {
        let id = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0001);
        for key in [
            GiftKey::of_type("Nến thơm"),
            GiftKey::of_type("SON"),
            GiftKey::Idea(id),
        ] {
            let stored = key.as_stored();
            let read = GiftKey::from_stored(&stored).expect("stored form reads back");
            assert_eq!(read, key);
            assert_eq!(read.as_stored(), stored, "case and form are kept");
        }
        assert_eq!(
            GiftKey::from_stored("type:  nến THƠM "),
            Some(GiftKey::of_type("Nến thơm"))
        );
        assert_eq!(
            GiftKey::from_stored("type:Ne\u{0302}\u{0301}n tho\u{031B}m")
                .map(|key| key.as_stored()),
            Some("type:Nến thơm".to_owned())
        );
        assert_eq!(
            GiftKey::from_stored("idea:01930000-0000-7000-8000-000000000001"),
            Some(GiftKey::Idea(id))
        );
    }

    #[test]
    fn bad_stored_forms_are_rejected() {
        for stored in [
            "",
            "type:",
            "type:   ",
            "idea:",
            "idea:not-a-uuid",
            "Nến thơm",
            "Type:Nến thơm",
            "IDEA:01930000-0000-7000-8000-000000000001",
            "gift:Son",
        ] {
            assert_eq!(GiftKey::from_stored(stored), None, "{stored:?}");
        }
    }

    #[test]
    fn type_names_compare_case_insensitively() {
        assert_eq!(GiftKey::of_type("Nến thơm"), GiftKey::of_type("NẾN THƠM"));
        assert_eq!(GiftKey::of_type("Nến thơm"), GiftKey::of_type(" nến thơm"));
        assert_ne!(GiftKey::of_type("Nến thơm"), GiftKey::of_type("Son"));
        assert_ne!(
            GiftKey::of_type("Nến thơm"),
            GiftKey::Idea(Uuid::from_u128(1))
        );
        assert_eq!(
            GiftKey::of_type("Nến thơm").cmp(&GiftKey::of_type("nến THƠM")),
            Ordering::Equal
        );

        let chosen: BTreeSet<GiftKey> = [GiftKey::of_type("Nến thơm")].into();
        assert!(chosen.contains(&GiftKey::of_type("nến thơm")));
        assert!(!chosen.contains(&GiftKey::of_type("Son")));
        let hashed: HashSet<GiftKey> = [GiftKey::of_type("Son")].into();
        assert!(hashed.contains(&GiftKey::of_type("SON")));
    }

    #[test]
    fn decomposed_name_equals_composed() {
        // "ế" as e + combining circumflex + combining acute, "ơ" as o +
        // combining horn.
        let decomposed = "Ne\u{0302}\u{0301}n tho\u{031B}m";
        let key = GiftKey::of_type(decomposed);
        assert_eq!(key.as_stored(), "type:Nến thơm");
        assert_eq!(key, GiftKey::of_type("Nến thơm"));
        // Built directly, without `of_type`, it still compares equal.
        assert_eq!(
            GiftKey::Type(decomposed.to_owned()),
            GiftKey::of_type("nến thơm")
        );
        // And its stored form is NFC too.
        assert_eq!(
            GiftKey::Type(decomposed.to_owned()).as_stored(),
            "type:Nến thơm"
        );
    }

    #[test]
    fn types_order_before_ideas() {
        let set: BTreeSet<GiftKey> = [
            GiftKey::Idea(Uuid::from_u128(2)),
            GiftKey::of_type("Son"),
            GiftKey::Idea(Uuid::from_u128(1)),
            GiftKey::of_type("nến thơm"),
        ]
        .into();
        let stored: Vec<String> = set.iter().map(GiftKey::as_stored).collect();
        assert_eq!(
            stored,
            [
                "type:nến thơm",
                "type:Son",
                "idea:00000000-0000-0000-0000-000000000001",
                "idea:00000000-0000-0000-0000-000000000002",
            ]
        );
    }
}
