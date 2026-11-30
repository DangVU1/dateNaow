//! The in-memory keyword dictionary (P19) with its lookup tables.
//!
//! Built once per dictionary version, read by every analysis. Each phrase is
//! indexed twice: as stored (accented) and without accents. A lookup uses the
//! accent mode of the phrase being looked up (P18): a phrase with any
//! Vietnamese mark is compared with the accented table, a phrase without
//! marks with the unaccented one, so `me` finds `mê` but `mế` does not, and
//! `sơn` never finds `son`. Several entries may share a key (the same phrase
//! in two kinds, or `dc`/`đc` without accents); a lookup returns all of them.
//! Aliases live in their own tables, because they are applied before
//! matching and are never matched as keywords.

use std::collections::HashMap;

use crate::modules::text_analysis::domain::enums::keyword_kind::KeywordKind;
use crate::modules::text_analysis::domain::services::normalize::{
    has_vietnamese_marks, strip_accents,
};
use crate::modules::text_analysis::domain::value_objects::keyword::Keyword;
use crate::modules::text_analysis::domain::value_objects::phrase::Phrase;

/// Phrase (syllables joined by one space) to indices into `entries`.
type Table = HashMap<String, Vec<usize>>;

#[derive(Debug, Default)]
pub struct Dictionary {
    entries: Vec<Keyword>,
    accented: Table,
    unaccented: Table,
    alias_accented: Table,
    alias_unaccented: Table,
    /// Longest non-alias phrase, in syllables.
    max_words: usize,
}

impl Dictionary {
    pub fn new(entries: Vec<Keyword>) -> Self {
        let mut d = Self::default();
        for (i, keyword) in entries.iter().enumerate() {
            let key = keyword.phrase.as_str();
            let (accented, unaccented) = if keyword.kind == KeywordKind::Alias {
                (&mut d.alias_accented, &mut d.alias_unaccented)
            } else {
                d.max_words = d.max_words.max(keyword.phrase.word_count());
                (&mut d.accented, &mut d.unaccented)
            };
            accented.entry(key.to_owned()).or_default().push(i);
            unaccented.entry(strip_accents(key)).or_default().push(i);
        }
        d.entries = entries;
        d
    }

    pub fn entries(&self) -> &[Keyword] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Longest non-alias phrase, in syllables (0 when there is none).
    pub fn max_words(&self) -> usize {
        self.max_words
    }

    /// Every non-alias entry for `phrase` (normalised syllables joined by one
    /// space), using the accent mode of `phrase`. Empty when nothing matches.
    pub fn find(&self, phrase: &str) -> Vec<&Keyword> {
        self.find_in_mode(phrase, has_vietnamese_marks(phrase))
    }

    /// Like [`Dictionary::find`] with the accent mode given by the caller:
    /// `accented` looks `phrase` up as written in the accented table;
    /// otherwise its unaccented form is looked up in the unaccented table.
    /// The analyser uses this when part of a phrase comes from a teencode
    /// replacement, whose marks the user did not type.
    pub fn find_in_mode(&self, phrase: &str, accented: bool) -> Vec<&Keyword> {
        let found = if accented {
            self.accented.get(phrase)
        } else if has_vietnamese_marks(phrase) {
            self.unaccented.get(&strip_accents(phrase))
        } else {
            self.unaccented.get(phrase)
        };
        found
            .into_iter()
            .flatten()
            .filter_map(|&i| self.entries.get(i))
            .collect()
    }

    /// The replacement of an alias for one syllable, using the accent mode of
    /// that syllable. When several aliases share the unaccented form, the
    /// first one given to [`Dictionary::new`] wins.
    pub fn alias_replacement(&self, word: &str) -> Option<&Phrase> {
        self.resolve(&self.alias_accented, &self.alias_unaccented, word)
            .find_map(|k| k.replacement.as_ref())
    }

    fn resolve<'a>(
        &'a self,
        accented: &'a Table,
        unaccented: &'a Table,
        key: &str,
    ) -> impl Iterator<Item = &'a Keyword> + 'a {
        let table = if has_vietnamese_marks(key) {
            accented
        } else {
            unaccented
        };
        table
            .get(key)
            .into_iter()
            .flatten()
            .filter_map(|&i| self.entries.get(i))
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::modules::text_analysis::domain::{Keyword, KeywordKind};

    fn kw(n: u128, kind: KeywordKind, phrase: &str, replacement: Option<&str>) -> Keyword {
        let gift_name = (kind == KeywordKind::Gift).then_some("Quà");
        Keyword::validate(
            Uuid::from_u128(n),
            kind,
            phrase,
            gift_name,
            &[],
            replacement,
        )
        .expect("valid test keyword")
    }

    fn ids(found: &[&Keyword]) -> Vec<u128> {
        found.iter().map(|k| k.id.as_u128()).collect()
    }

    #[test]
    fn accented_phrase_uses_accented_table_and_plain_phrase_uses_unaccented_table() {
        let d = Dictionary::new(vec![
            kw(1, KeywordKind::Intensity, "mê", None),
            kw(2, KeywordKind::Gift, "son", None),
            kw(3, KeywordKind::Context, "nến thơm", None),
        ]);
        assert_eq!(ids(&d.find("mê")), [1]);
        assert_eq!(ids(&d.find("me")), [1]);
        assert_eq!(ids(&d.find("son")), [2]);
        assert!(d.find("sơn").is_empty());
        assert_eq!(ids(&d.find("nen thom")), [3]);
        assert!(d.find("nến thom").is_empty());
        assert!(d.find("nến").is_empty());
        assert_eq!(d.max_words(), 2);
        assert_eq!(d.len(), 3);
    }

    #[test]
    fn phrases_colliding_without_accents_return_every_entry() {
        let d = Dictionary::new(vec![
            kw(1, KeywordKind::Negation, "chả", None),
            kw(2, KeywordKind::Gift, "cha", None),
            kw(3, KeywordKind::Context, "cha", None),
        ]);
        assert_eq!(ids(&d.find("cha")), [1, 2, 3]);
        assert_eq!(ids(&d.find("chả")), [1]);
    }

    #[test]
    fn aliases_are_kept_apart_from_matching_entries() {
        let d = Dictionary::new(vec![
            kw(1, KeywordKind::Alias, "dc", Some("được")),
            kw(2, KeywordKind::Alias, "đc", Some("được")),
            kw(3, KeywordKind::Alias, "mún", Some("muốn")),
        ]);
        assert!(d.find("dc").is_empty());
        assert_eq!(d.alias_replacement("dc").map(Phrase::as_str), Some("được"));
        assert_eq!(d.alias_replacement("đc").map(Phrase::as_str), Some("được"));
        assert_eq!(d.alias_replacement("mun").map(Phrase::as_str), Some("muốn"));
        assert_eq!(d.alias_replacement("mún").map(Phrase::as_str), Some("muốn"));
        assert_eq!(d.alias_replacement("mùn"), None);
        assert_eq!(d.max_words(), 0);
    }

    #[test]
    fn empty_dictionary_finds_nothing() {
        let d = Dictionary::default();
        assert!(d.is_empty());
        assert!(d.find("son").is_empty());
        assert_eq!(d.alias_replacement("k"), None);
    }
}
