//! Sentence normalisation for the free-text analyser (P18).
//!
//! Every sentence is brought to one canonical form before matching: Unicode
//! NFC (so text typed with combining marks, as some keyboards send it, equals
//! precomposed text), lower case, every character that is not a letter or a
//! digit turned into a space, and runs of spaces collapsed. A `.` or `,`
//! between two digits is kept, because it is part of a price (`1.5tr`,
//! `300,000`). A combining mark that does not sit on a letter or digit
//! (after punctuation, a space or at the start) is dropped, so no syllable is
//! ever made of marks alone.
//!
//! [`strip_accents`] gives the unaccented form used for the per-phrase accent
//! mode: a phrase typed without any mark is matched against the unaccented
//! dictionary.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Canonical form of a sentence: NFC, lower case, only letters, digits and
/// single spaces (plus `.`/`,` between two digits), trimmed.
pub fn normalize(text: &str) -> String {
    let lowered: Vec<char> = text
        .nfc()
        .collect::<String>()
        .to_lowercase()
        .nfc()
        .collect();
    let mut out = String::with_capacity(lowered.len());
    let mut pending_space = false;
    for (i, &c) in lowered.iter().enumerate() {
        let keep = if is_combining_mark(c) {
            // A mark left over after NFC is kept only on a letter or digit
            // (or after another kept mark); one after a space, punctuation or
            // at the start would become a syllable with no base letter.
            let on_base = !pending_space
                && out
                    .chars()
                    .next_back()
                    .is_some_and(|last| last.is_alphanumeric() || is_combining_mark(last));
            if !on_base {
                continue;
            }
            true
        } else if c.is_alphanumeric() {
            true
        } else if c == '.' || c == ',' {
            let before = i.checked_sub(1).and_then(|p| lowered.get(p));
            let after = lowered.get(i + 1);
            matches!((before, after), (Some(b), Some(a)) if b.is_ascii_digit() && a.is_ascii_digit())
        } else {
            false
        };
        if keep {
            if pending_space && !out.is_empty() {
                out.push(' ');
            }
            pending_space = false;
            out.push(c);
        } else {
            pending_space = true;
        }
    }
    out
}

/// Unaccented, lower-case form: NFD, combining marks dropped, `đ`/`Đ` → `d`,
/// then NFC. Lower-casing makes `Đà Lạt` and `da lat` the same; input from
/// [`normalize`] is already lower case, so for it this only removes marks.
pub fn strip_accents(s: &str) -> String {
    s.nfd()
        .filter(|&c| !is_combining_mark(c))
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'đ' { 'd' } else { c })
        .nfc()
        .collect()
}

/// `true` when the text has at least one Vietnamese mark: a combining mark
/// (after NFD) or the letter `đ`/`Đ`. For lower-case input this is exactly
/// `strip_accents(s) != s`; unlike that comparison it does not count upper
/// case as a mark.
pub fn has_vietnamese_marks(s: &str) -> bool {
    s.nfd()
        .any(|c| is_combining_mark(c) || c == 'đ' || c == 'Đ')
}

/// Syllables of a normalised sentence, split on spaces.
pub fn syllables(s: &str) -> Vec<&str> {
    s.split_whitespace().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowercases_and_collapses_spaces() {
        assert_eq!(normalize("  Rất   MUỐN\nnến!! "), "rất muốn nến");
    }

    #[test]
    fn nfd_input_equals_nfc_input() {
        assert_eq!(
            normalize("ne\u{0302}\u{0301}n tho\u{031b}m"),
            normalize("nến thơm")
        );
        assert_eq!(normalize("ne\u{0302}\u{0301}n tho\u{031b}m"), "nến thơm");
    }

    #[test]
    fn keeps_decimal_separators_between_digits() {
        assert_eq!(normalize("1.5tr, ok."), "1.5tr ok");
        assert_eq!(normalize("300,000 vnd"), "300,000 vnd");
        assert_eq!(normalize("200-400k"), "200 400k");
    }

    #[test]
    fn drops_combining_marks_not_after_a_letter_or_digit() {
        assert_eq!(normalize("!\u{0301}"), "");
        assert_eq!(normalize("\u{0301}son"), "son");
        assert_eq!(normalize("son !\u{0301} 300k"), "son 300k");
        assert_eq!(normalize("a \u{0301}\u{0323}b"), "a b");
        for text in [
            "!\u{0301}",
            " \u{0300} x",
            "đ \u{0302}",
            "ne\u{0302}\u{0301}n !\u{0301}",
        ] {
            let n = normalize(text);
            for s in syllables(&n) {
                assert!(!strip_accents(s).is_empty(), "{text:?} -> {s:?}");
            }
        }
    }

    #[test]
    fn strip_accents_handles_d_stroke() {
        assert_eq!(strip_accents("đồ ngọt Đà Lạt"), "do ngot da lat");
    }

    #[test]
    fn strip_accents_handles_nfd_input() {
        assert_eq!(strip_accents("ne\u{0302}\u{0301}n"), "nen");
    }

    #[test]
    fn detects_marks() {
        assert!(has_vietnamese_marks("mê"));
        assert!(has_vietnamese_marks("đc"));
        assert!(!has_vietnamese_marks("me"));
        assert!(!has_vietnamese_marks("300k"));
    }

    #[test]
    fn syllables_split_on_spaces() {
        assert_eq!(syllables("rất muốn nến"), ["rất", "muốn", "nến"]);
        assert!(syllables("").is_empty());
    }
}
