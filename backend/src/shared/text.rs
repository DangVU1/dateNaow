//! Cleaning of one line of user free text (partner notes, wishes), before it
//! is validated and stored (DECISIONS #26). Pure: no infrastructure.

use unicode_normalization::UnicodeNormalization;

/// Characters that are dropped: U+0000, which PostgreSQL `TEXT` cannot store
/// (DECISIONS #59), and the invisible zero-width space and BOM. U+200C and
/// U+200D are kept, because emoji sequences use the zero-width joiner.
const DROPPED: [char; 3] = ['\u{0}', '\u{200B}', '\u{FEFF}'];

/// NFC, without U+0000, U+200B and U+FEFF, trimmed, every run of whitespace
/// (newlines too) collapsed to one space. Length limits are checked by the
/// caller on the result, counted in characters.
pub fn clean_user_line(raw: &str) -> String {
    let nfc: String = raw.nfc().filter(|c| !DROPPED.contains(c)).collect();
    nfc.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composes_to_nfc() {
        // "ữ" as u + combining horn + combining tilde.
        let nfd = "u\u{031B}\u{0303}";
        assert_eq!(clean_user_line(nfd), "ữ");
        assert_eq!(clean_user_line(nfd).chars().count(), 1);
    }

    #[test]
    fn drops_nul() {
        assert_eq!(clean_user_line("nến\u{0}thơm"), "nếnthơm");
        assert_eq!(clean_user_line("\u{0}"), "");
        assert_eq!(clean_user_line("a \u{0} b"), "a b");
    }

    #[test]
    fn drops_zero_width_space_and_bom_only() {
        assert_eq!(clean_user_line("\u{FEFF}nến\u{200B} thơm"), "nến thơm");
        assert_eq!(clean_user_line("\u{200B}"), "");
        let family = "👨\u{200D}👩\u{200D}👧";
        assert_eq!(clean_user_line(family), family);
        assert_eq!(clean_user_line("a\u{200C}b"), "a\u{200C}b");
    }

    #[test]
    fn trims_and_collapses_whitespace() {
        assert_eq!(
            clean_user_line("  Thích\tnến   thơm\r\n\nvà trà sữa \u{3000}"),
            "Thích nến thơm và trà sữa"
        );
    }
}
