//! The free-text analyser (spec §7.2, P18, P15).
//!
//! Steps (plan 2 Task 2):
//! 1. [`normalize`] the sentence and find prices; each price becomes one
//!    `Price` token (bound words such as `tầm`, `k quá` included), every
//!    other syllable a `Word` token.
//! 2. Replace teencode: a `Word` that is an alias (accent mode of that
//!    token) becomes the syllables of its replacement (`ny` → `người yêu`).
//! 3. Left to right, take the longest run of 4 down to 1 `Word` tokens found
//!    in the dictionary. Accent mode of the run: accented when a syllable
//!    the user typed has marks (or every syllable comes from an alias),
//!    otherwise unaccented, so `ko thich` (alias `không` + typed `thich`)
//!    still finds `không thích`.
//! 4. A run with several entries applies all of them.
//! 5. A gift, context or intensity is negated when the closest entry before
//!    it is a negation, skipping prices and stopwords; an unmatched word or
//!    a gift or context in between ends the negation. An intensity in
//!    between is negated itself and passes the negation on, so in
//!    `không mê son` neither `mê` nor `son` counts (owner-approved review
//!    finding 2).
//! 6. to 8. [`analyze_wish`], [`analyze_note`], [`unrecognized_phrases`].

use std::collections::BTreeSet;

use super::normalize::{has_vietnamese_marks, normalize, syllables};
use super::price::find_prices;
use crate::modules::text_analysis::domain::entities::dictionary::Dictionary;
use crate::modules::text_analysis::domain::enums::keyword_kind::KeywordKind;
use crate::modules::text_analysis::domain::value_objects::keyword::Keyword;
use crate::modules::text_analysis::domain::value_objects::phrase::MAX_PHRASE_CHARS;

/// Longest unrecognised run kept for the admin list, in syllables (P15).
pub const MAX_UNRECOGNIZED_WORDS: usize = 3;

/// One gift the person wants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WishItem {
    pub gift_name: String,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WishAnalysis {
    /// One item per gift that is not negated, in order of appearance; gifts
    /// with the same `gift_name` are merged.
    pub items: Vec<WishItem>,
    pub context_tags: BTreeSet<String>,
    pub very_wanted: bool,
    pub price_vnd: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NoteAnalysis {
    pub liked_tags: BTreeSet<String>,
    /// A tag both liked and disliked is only here.
    pub disliked_tags: BTreeSet<String>,
}

/// Analyses one wish line.
pub fn analyze_wish(dict: &Dictionary, text: &str) -> WishAnalysis {
    let tokens = tokenize(dict, text);
    let units = match_units(dict, &tokens);
    let mut out = WishAnalysis {
        price_vnd: tokens.iter().find_map(|t| match t {
            Token::Price(amount) => Some(*amount),
            Token::Word { .. } => None,
        }),
        ..WishAnalysis::default()
    };
    for hit in hits(&units).filter(|h| !h.negated) {
        let keyword = hit.keyword;
        match keyword.kind {
            KeywordKind::Gift => {
                let Some(name) = keyword.gift_name.as_deref() else {
                    continue;
                };
                let tags = keyword.tags.iter().cloned();
                match out.items.iter_mut().find(|i| i.gift_name == name) {
                    Some(item) => item.tags.extend(tags),
                    None => out.items.push(WishItem {
                        gift_name: name.to_owned(),
                        tags: tags.collect(),
                    }),
                }
            }
            KeywordKind::Context => out.context_tags.extend(keyword.tags.iter().cloned()),
            KeywordKind::Intensity => out.very_wanted = true,
            KeywordKind::Negation | KeywordKind::Stopword | KeywordKind::Alias => {}
        }
    }
    out
}

/// Analyses one "Về người ấy" note: tags of gifts and contexts become liked
/// tags, or disliked tags when negated.
pub fn analyze_note(dict: &Dictionary, text: &str) -> NoteAnalysis {
    let tokens = tokenize(dict, text);
    let units = match_units(dict, &tokens);
    let mut out = NoteAnalysis::default();
    for hit in hits(&units) {
        if !hit.keyword.kind.takes_tags() {
            continue;
        }
        let target = if hit.negated {
            &mut out.disliked_tags
        } else {
            &mut out.liked_tags
        };
        target.extend(hit.keyword.tags.iter().cloned());
    }
    let disliked = &out.disliked_tags;
    out.liked_tags.retain(|tag| !disliked.contains(tag));
    out
}

/// Runs of 1-3 consecutive syllables that match nothing in the dictionary
/// (P15), in normalised form (after teencode replacement). Prices, keywords,
/// stopwords, syllables with digits and one-character syllables end a run;
/// a run longer than 3 syllables (or 60 characters) is dropped whole, never
/// cut into pieces.
pub fn unrecognized_phrases(dict: &Dictionary, text: &str) -> BTreeSet<String> {
    let tokens = tokenize(dict, text);
    let units = match_units(dict, &tokens);
    let mut out = BTreeSet::new();
    let mut run: Vec<&str> = Vec::new();
    for unit in &units {
        match unit {
            Unit::Unmatched(word) if is_candidate(word) => run.push(word),
            _ => flush_run(&mut run, &mut out),
        }
    }
    flush_run(&mut run, &mut out);
    out
}

fn is_candidate(word: &str) -> bool {
    word.chars().nth(1).is_some() && !word.chars().any(char::is_numeric)
}

fn flush_run(run: &mut Vec<&str>, out: &mut BTreeSet<String>) {
    if (1..=MAX_UNRECOGNIZED_WORDS).contains(&run.len()) {
        let phrase = run.join(" ");
        if phrase.chars().count() <= MAX_PHRASE_CHARS {
            out.insert(phrase);
        }
    }
    run.clear();
}

enum Token {
    Price(i64),
    /// `from_alias`: the syllable comes from a teencode replacement, so its
    /// marks were not typed by the user and do not set the accent mode.
    Word {
        text: String,
        from_alias: bool,
    },
}

/// Steps 1 and 2: normalise, find prices, replace teencode.
fn tokenize(dict: &Dictionary, text: &str) -> Vec<Token> {
    let normalized = normalize(text);
    let words = syllables(&normalized);
    let prices = find_prices(&words);
    let mut tokens = Vec::with_capacity(words.len());
    let mut prices = prices.iter().peekable();
    let mut i = 0;
    while let Some(&word) = words.get(i) {
        if let Some(price) = prices.next_if(|p| p.start == i) {
            tokens.push(Token::Price(price.amount_vnd));
            i += price.len.max(1);
            continue;
        }
        match dict.alias_replacement(word) {
            Some(replacement) => {
                tokens.extend(replacement.words().map(|w| Token::Word {
                    text: w.to_owned(),
                    from_alias: true,
                }));
            }
            None => tokens.push(Token::Word {
                text: word.to_owned(),
                from_alias: false,
            }),
        }
        i += 1;
    }
    tokens
}

enum Unit<'d, 't> {
    Price,
    Matched(Vec<&'d Keyword>),
    Unmatched(&'t str),
}

/// Steps 3 and 4: longest match first, all entries of a match kept.
fn match_units<'d, 't>(dict: &'d Dictionary, tokens: &'t [Token]) -> Vec<Unit<'d, 't>> {
    let mut units = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while let Some(token) = tokens.get(i) {
        let word = match token {
            Token::Price(_) => {
                units.push(Unit::Price);
                i += 1;
                continue;
            }
            Token::Word { text, .. } => text.as_str(),
        };
        // Accent mode of the run (P18) is decided by the syllables the user
        // typed; a run made only of alias output uses the accented table.
        let mut key = String::new();
        let mut typed_any = false;
        let mut typed_marks = false;
        let mut best: Option<(usize, Vec<&Keyword>)> = None;
        let window = tokens.iter().skip(i).take(dict.max_words());
        for (n, next) in window.enumerate() {
            let Token::Word { text, from_alias } = next else {
                break;
            };
            if n > 0 {
                key.push(' ');
            }
            key.push_str(text);
            if !from_alias {
                typed_any = true;
                typed_marks |= has_vietnamese_marks(text);
            }
            let found = dict.find_in_mode(&key, typed_marks || !typed_any);
            if !found.is_empty() {
                best = Some((n + 1, found));
            }
        }
        match best {
            Some((len, found)) => {
                units.push(Unit::Matched(found));
                i += len;
            }
            None => {
                units.push(Unit::Unmatched(word));
                i += 1;
            }
        }
    }
    units
}

struct Hit<'d> {
    keyword: &'d Keyword,
    negated: bool,
}

/// Step 5: gifts, contexts and intensities with their negation flag.
fn hits<'d>(units: &[Unit<'d, '_>]) -> impl Iterator<Item = Hit<'d>> {
    let mut out = Vec::new();
    let mut pending_negation = false;
    for unit in units {
        let found = match unit {
            Unit::Price => continue,
            Unit::Unmatched(_) => {
                pending_negation = false;
                continue;
            }
            Unit::Matched(found) => found,
        };
        let has_negation = found.iter().any(|k| k.kind == KeywordKind::Negation);
        let mut has_tagged = false;
        for &keyword in found {
            if matches!(
                keyword.kind,
                KeywordKind::Gift | KeywordKind::Context | KeywordKind::Intensity
            ) {
                has_tagged |= keyword.kind.takes_tags();
                out.push(Hit {
                    keyword,
                    negated: pending_negation,
                });
            }
        }
        if has_tagged {
            // A gift or context uses up the negation.
            pending_negation = has_negation;
        } else if has_negation {
            pending_negation = true;
        }
        // Intensity only (`không mê son`): the negation carries on to the
        // next gift or context. Stopword only: nothing changes.
    }
    out.into_iter()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use uuid::Uuid;

    use super::*;
    use crate::modules::text_analysis::domain::{Dictionary, Keyword, KeywordKind};

    use KeywordKind::{Alias, Context, Gift, Intensity, Negation, Stopword};

    fn kw(
        n: usize,
        kind: KeywordKind,
        phrase: &str,
        gift_name: Option<&str>,
        tags: &[&str],
        replacement: Option<&str>,
    ) -> Keyword {
        let tags: Vec<String> = tags.iter().map(|t| (*t).to_owned()).collect();
        Keyword::validate(
            Uuid::from_u128(n as u128),
            kind,
            phrase,
            gift_name,
            &tags,
            replacement,
        )
        .expect("valid test keyword")
    }

    /// Kind, phrase, gift name, tags, replacement.
    type Spec = (
        KeywordKind,
        &'static str,
        Option<&'static str>,
        &'static [&'static str],
        Option<&'static str>,
    );

    /// The test dictionary of plan 2 Task 2 (no standalone `nến`).
    fn entries() -> Vec<Keyword> {
        let specs: [Spec; 24] = [
            (
                Gift,
                "nến thơm",
                Some("Nến thơm"),
                &["thư giãn", "mùi hương"],
                None,
            ),
            (Gift, "son", Some("Son"), &["làm đẹp"], None),
            (
                Gift,
                "nước hoa",
                Some("Nước hoa"),
                &["làm đẹp", "mùi hương"],
                None,
            ),
            (Context, "mệt", None, &["thư giãn"], None),
            (Context, "đồ ngọt", None, &["đồ ngọt"], None),
            (Intensity, "rất muốn", None, &[], None),
            (Intensity, "mê", None, &[], None),
            (Negation, "không", None, &[], None),
            (Negation, "không thích", None, &[], None),
            (Negation, "ghét", None, &[], None),
            (Stopword, "dạo này", None, &[], None),
            (Stopword, "quá", None, &[], None),
            (Stopword, "muốn", None, &[], None),
            (Stopword, "có", None, &[], None),
            (Stopword, "hộp", None, &[], None),
            (Stopword, "tầm", None, &[], None),
            (Stopword, "mình", None, &[], None),
            (Alias, "mún", None, &[], Some("muốn")),
            (Alias, "ko", None, &[], Some("không")),
            (Alias, "k", None, &[], Some("không")),
            (Alias, "ny", None, &[], Some("người yêu")),
            (Alias, "dc", None, &[], Some("được")),
            (Alias, "đc", None, &[], Some("được")),
            (Context, "người yêu", None, &["lãng mạn"], None),
        ];
        specs
            .into_iter()
            .enumerate()
            .map(|(i, (kind, phrase, name, tags, repl))| kw(i, kind, phrase, name, tags, repl))
            .collect()
    }

    fn dict() -> Dictionary {
        Dictionary::new(entries())
    }

    fn dict_with(extra: Vec<Keyword>) -> Dictionary {
        let mut all = entries();
        all.extend(extra);
        Dictionary::new(all)
    }

    fn names(a: &WishAnalysis) -> Vec<&str> {
        a.items.iter().map(|i| i.gift_name.as_str()).collect()
    }

    fn set<const N: usize>(items: [&str; N]) -> BTreeSet<String> {
        items.into_iter().map(str::to_owned).collect()
    }

    #[test]
    fn spec_example_wish() {
        // spec §6.4
        let d = dict();
        let a = analyze_wish(&d, "Dạo này mệt quá, rất muốn có hộp nến thơm tầm 300k");
        assert_eq!(names(&a), ["Nến thơm"]);
        assert!(a.very_wanted);
        assert_eq!(a.price_vnd, Some(300_000));
        assert!(a.context_tags.contains("thư giãn"));
        assert_eq!(a.items[0].tags, set(["thư giãn", "mùi hương"]));
    }

    #[test]
    fn unaccented_and_teencode_give_same_result() {
        let d = dict();
        let expected = analyze_wish(&d, "muốn nến thơm tầm 300k");
        assert_eq!(names(&expected), ["Nến thơm"]);
        assert_eq!(expected.price_vnd, Some(300_000));
        assert_eq!(analyze_wish(&d, "mun nen thom tam 300k"), expected);
        assert_eq!(analyze_wish(&d, "mún nến thơm tầm 300k"), expected);
    }

    #[test]
    fn mixed_accents_match_per_phrase() {
        // Review Focus 2
        let d = dict();
        assert_eq!(
            analyze_wish(&d, "mún nen thom tam 300k"),
            analyze_wish(&d, "muốn nến thơm tầm 300k")
        );
    }

    #[test]
    fn nfd_input_gives_same_result() {
        let d = dict();
        assert_eq!(
            analyze_wish(
                &d,
                "muo\u{0302}\u{0301}n ne\u{0302}\u{0301}n tho\u{031b}m ta\u{0302}\u{0300}m 300k"
            ),
            analyze_wish(&d, "muốn nến thơm tầm 300k")
        );
    }

    #[test]
    fn stopword_and_price_between_negation_and_gift_are_skipped() {
        let d = dict();
        for text in [
            "không có son",
            "ko muốn son 300k",
            "không 300k son",
            "không muốn tầm 300k có son",
        ] {
            let a = analyze_wish(&d, text);
            assert!(a.items.is_empty(), "{text}: {:?}", names(&a));
        }
        let n = analyze_note(&d, "không có son");
        assert_eq!(n.disliked_tags, set(["làm đẹp"]));
        assert!(n.liked_tags.is_empty());
    }

    #[test]
    fn alias_expanding_to_two_syllables_keeps_price() {
        let d = dict();
        let a = analyze_wish(&d, "ny thích son 300k");
        assert!(a.context_tags.contains("lãng mạn"));
        assert_eq!(names(&a), ["Son"]);
        assert_eq!(a.price_vnd, Some(300_000));
    }

    #[test]
    fn phrases_colliding_without_accents_apply_all_entries() {
        let d = dict();
        // `dc` and `đc` share the unaccented form `dc`; both become `được`.
        assert_eq!(unrecognized_phrases(&d, "dc"), set(["được"]));
        assert_eq!(unrecognized_phrases(&d, "đc"), set(["được"]));

        // One phrase in two kinds, and two accented phrases with one
        // unaccented form: every entry applies.
        let d = dict_with(vec![
            kw(100, Gift, "tranh", Some("Tranh"), &["nghệ thuật"], None),
            kw(101, Context, "tranh", None, &["trang trí"], None),
            kw(102, Gift, "dù", Some("Dù"), &["che mưa"], None),
            kw(103, Context, "du", None, &["du lịch"], None),
        ]);
        let a = analyze_wish(&d, "muốn tranh");
        assert_eq!(names(&a), ["Tranh"]);
        assert_eq!(a.context_tags, set(["trang trí"]));

        let plain = analyze_wish(&d, "muốn du");
        assert_eq!(names(&plain), ["Dù"]);
        assert_eq!(plain.context_tags, set(["du lịch"]));

        let accented = analyze_wish(&d, "muốn dù");
        assert_eq!(names(&accented), ["Dù"]);
        assert!(accented.context_tags.is_empty());
    }

    #[test]
    fn accented_me_is_intensity_but_unaccented_mode_still_matches() {
        let d = dict();
        let a = analyze_wish(&d, "mê son");
        assert!(a.very_wanted);
        assert_eq!(names(&a), ["Son"]);
        let b = analyze_wish(&d, "me son");
        assert!(b.very_wanted);
        assert_eq!(names(&b), ["Son"]);
    }

    #[test]
    fn accented_text_does_not_match_unaccented_lookalike() {
        let d = dict();
        let a = analyze_wish(&d, "muốn sơn tường");
        assert!(a.items.is_empty(), "{:?}", names(&a));
        // `mế` has marks, so it is not compared with the unaccented `me`.
        assert!(!analyze_wish(&d, "mế son").very_wanted);
    }

    #[test]
    fn two_gifts_become_two_items() {
        let d = dict();
        assert_eq!(
            names(&analyze_wish(&d, "muốn son hoặc nước hoa")),
            ["Son", "Nước hoa"]
        );
    }

    #[test]
    fn same_gift_name_is_merged_in_order_of_appearance() {
        let d = dict_with(vec![kw(
            100,
            Gift,
            "son môi",
            Some("Son"),
            &["trang điểm"],
            None,
        )]);
        let a = analyze_wish(&d, "nước hoa hoặc son môi hoặc son");
        assert_eq!(names(&a), ["Nước hoa", "Son"]);
        assert_eq!(a.items[1].tags, set(["làm đẹp", "trang điểm"]));
    }

    #[test]
    fn negated_gift_is_not_a_wish() {
        let d = dict();
        assert_eq!(
            names(&analyze_wish(&d, "muốn son chứ không thích nước hoa")),
            ["Son"]
        );
    }

    #[test]
    fn negation_only_counts_immediately_before() {
        let d = dict();
        let a = analyze_wish(&d, "không phải mệt mà muốn son");
        assert!(a.context_tags.contains("thư giãn"));
        assert_eq!(names(&a), ["Son"]);
        // A keyword between the negation and the gift also ends it.
        let b = analyze_wish(&d, "không son nước hoa");
        assert_eq!(names(&b), ["Nước hoa"]);
        // A negated intensity does not make the wish "very wanted", and the
        // negation carries on to the gift after it.
        let c = analyze_wish(&d, "không mê son");
        assert!(!c.very_wanted);
        assert!(c.items.is_empty(), "{:?}", names(&c));
    }

    #[test]
    fn negation_carries_through_intensity_to_the_next_gift() {
        let d = dict_with(vec![
            kw(100, Intensity, "thèm", None, &[], None),
            kw(101, Negation, "chẳng", None, &[], None),
            kw(102, Gift, "hoa", Some("Hoa"), &["lãng mạn"], None),
        ]);
        for text in [
            "không mê son",
            "không thèm son",
            "chẳng thèm hoa",
            "ko thèm có hoa",
            "khong them son",
        ] {
            let a = analyze_wish(&d, text);
            assert!(!a.very_wanted, "{text}");
            assert!(a.items.is_empty(), "{text}: {:?}", names(&a));
        }
        let n = analyze_note(&d, "chẳng thèm hoa");
        assert_eq!(n.disliked_tags, set(["lãng mạn"]));
        assert!(n.liked_tags.is_empty());
        let n = analyze_note(&d, "không mê nến thơm");
        assert_eq!(n.disliked_tags, set(["thư giãn", "mùi hương"]));

        // Without a negation, an intensity before a gift changes nothing.
        let a = analyze_wish(&d, "thèm hoa");
        assert!(a.very_wanted);
        assert_eq!(names(&a), ["Hoa"]);
        // An intensity after a gift does not bring the negation back.
        let b = analyze_wish(&d, "không son mê nước hoa");
        assert_eq!(names(&b), ["Nước hoa"]);
        assert!(b.very_wanted);
        // An unmatched word still ends the negation.
        assert_eq!(names(&analyze_wish(&d, "không mê lắm son")), ["Son"]);
    }

    #[test]
    fn alias_with_unaccented_syllables_forms_a_multi_syllable_negation() {
        // `ko` → `không` (accented, from the alias) + typed `thich` (no
        // marks): the typed syllables decide the accent mode, so the run is
        // looked up unaccented and finds `không thích`.
        let d = dict();
        for text in [
            "ko thich nuoc hoa",
            "ko thích nước hoa",
            "không thích nước hoa",
        ] {
            let a = analyze_wish(&d, text);
            assert!(a.items.is_empty(), "{text}: {:?}", names(&a));
            let n = analyze_note(&d, text);
            assert_eq!(n.disliked_tags, set(["làm đẹp", "mùi hương"]), "{text}");
        }
    }

    #[test]
    fn alias_with_unaccented_syllable_forms_a_multi_syllable_intensity() {
        let d = dict_with(vec![kw(100, Intensity, "muốn lắm", None, &[], None)]);
        let expected = analyze_wish(&d, "muốn lắm son");
        assert!(expected.very_wanted);
        assert_eq!(names(&expected), ["Son"]);
        for text in ["mun lam son", "muon lam son", "mún lắm son", "mun lắm son"] {
            assert_eq!(analyze_wish(&d, text), expected, "{text}");
        }
        // A typed syllable with marks still forces the accented table.
        assert!(!analyze_wish(&d, "mún lấm son").very_wanted);
    }

    #[test]
    fn alias_only_run_uses_accented_table() {
        let d = dict();
        // `ny` → `người yêu`: every syllable comes from the alias.
        assert!(analyze_wish(&d, "ny").context_tags.contains("lãng mạn"));
    }

    #[test]
    fn nfc_and_nfd_gift_names_merge_into_one_item() {
        let d = dict_with(vec![kw(
            100,
            Gift,
            "nến sáp",
            Some("Ne\u{0302}\u{0301}n tho\u{031b}m"),
            &["handmade"],
            None,
        )]);
        let a = analyze_wish(&d, "muốn nến thơm hoặc nến sáp");
        assert_eq!(names(&a), ["Nến thơm"]);
        assert_eq!(a.items[0].tags, set(["thư giãn", "mùi hương", "handmade"]));
    }

    #[test]
    fn longest_match_wins() {
        let d = dict_with(vec![kw(100, Gift, "nước", Some("Nước"), &[], None)]);
        assert_eq!(names(&analyze_wish(&d, "muốn nước hoa")), ["Nước hoa"]);
        assert_eq!(names(&analyze_wish(&d, "muốn nước")), ["Nước"]);
        // `không thích` is one negation, not `không` + an unknown `thích`.
        assert!(analyze_wish(&d, "không thích nước").items.is_empty());
    }

    #[test]
    fn price_k_is_not_turned_into_khong() {
        let d = dict();
        let a = analyze_wish(&d, "son 300 k");
        assert_eq!(a.price_vnd, Some(300_000));
        assert_eq!(names(&a), ["Son"]);
        // Outside a price, `k` is the teencode for `không`.
        assert!(analyze_wish(&d, "k son").items.is_empty());
        // `k quá 500k` is a bound word of the price, not a negation.
        let b = analyze_wish(&d, "k quá 500k son");
        assert_eq!(b.price_vnd, Some(500_000));
        assert_eq!(names(&b), ["Son"]);
    }

    #[test]
    fn missing_price_is_none() {
        let d = dict();
        assert_eq!(analyze_wish(&d, "muốn son").price_vnd, None);
        assert_eq!(analyze_wish(&d, "son số 7").price_vnd, None);
    }

    #[test]
    fn sentence_without_gift_has_no_items() {
        let d = dict();
        let a = analyze_wish(&d, "dạo này mệt quá");
        assert!(a.items.is_empty());
        assert_eq!(a.context_tags, set(["thư giãn"]));
        assert!(!a.very_wanted);
        assert_eq!(analyze_wish(&d, ""), WishAnalysis::default());
    }

    #[test]
    fn note_dislike_becomes_disliked_tag() {
        let d = dict();
        let n = analyze_note(&d, "ghét nến thơm, mê đồ ngọt");
        assert_eq!(n.disliked_tags, set(["thư giãn", "mùi hương"]));
        assert_eq!(n.liked_tags, set(["đồ ngọt"]));
    }

    #[test]
    fn note_tag_both_liked_and_disliked_is_only_disliked() {
        let d = dict();
        let n = analyze_note(&d, "thích nước hoa nhưng ghét nến thơm");
        assert_eq!(n.disliked_tags, set(["thư giãn", "mùi hương"]));
        assert_eq!(n.liked_tags, set(["làm đẹp"]));
    }

    #[test]
    fn unrecognized_keeps_runs_of_one_to_three_syllables() {
        let d = dict();
        assert_eq!(
            unrecognized_phrases(&d, "muốn nến sáp ong"),
            set(["nến sáp ong"])
        );
        assert_eq!(
            unrecognized_phrases(&d, "Muốn NẾN sáp ong, son và len"),
            set(["nến sáp ong", "và len"])
        );
    }

    #[test]
    fn unrecognized_drops_long_runs_numbers_and_stopwords() {
        let d = dict();
        assert!(unrecognized_phrases(&d, "mình bị đau dạ dày").is_empty());
        assert_eq!(unrecognized_phrases(&d, "số 7"), set(["số"]));
        assert_eq!(
            unrecognized_phrases(&d, "mình bị trầm cảm"),
            set(["bị trầm cảm"])
        );
        assert!(unrecognized_phrases(&d, "son tầm 300k").is_empty());
        assert!(unrecognized_phrases(&d, "a son iphone15").is_empty());
        assert!(unrecognized_phrases(&d, "").is_empty());
        // A run longer than 60 characters cannot be stored, so it is dropped.
        let long = format!("{} {}", "a".repeat(40), "b".repeat(40));
        assert!(unrecognized_phrases(&d, &long).is_empty());
    }
}
