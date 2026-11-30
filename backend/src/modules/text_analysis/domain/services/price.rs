//! Price reader for the free-text analyser (P18, plan 2 Task 1).
//!
//! Works on the syllables of a normalised sentence (see
//! [`normalize`](super::normalize::normalize)), accented or not, with the
//! per-syllable accent mode of P18: a syllable typed with marks must be the
//! accented price word exactly (`dòng` is not `đồng`, `tủ` is not `từ`), one
//! typed without marks is compared with the unaccented word, so `300 nghìn`
//! and `300 nghin` read the same. The price words (`k`, `nghìn`, `triệu`, `củ`,
//! `rưỡi`, `dưới`, `tầm`, `khoảng`…) are recognised here, not by the keyword
//! dictionary, so the analyser can find prices before it expands teencode
//! (`k` → `không` must not break `300 k`).
//!
//! Forms read (amounts in VND):
//! - a number with a unit, attached or separate: `300k`, `300 nghìn`,
//!   `300000đ`, `300.000 đồng`, `300,000 vnd`, `1tr`, `1 triệu`, `1 củ`;
//! - `.`/`,` followed by 1-2 digits is a decimal point (`1.5tr`, `1,5 triệu`);
//!   followed by groups of 3 digits it is a thousands separator (`300.000`);
//! - a part after a `k` or million unit: `1tr5` (1 500 000), `1 triệu rưỡi`,
//!   `2 triệu 3` (2 300 000), `1 triệu 300 nghìn`;
//! - bound and approximation words before the amount belong to the match and
//!   do not change it: `dưới`, `tối đa`, `không quá` (also `ko`/`k`/`hông`/
//!   `hok`/`kh quá`), `tầm`, `khoảng`, `từ`;
//! - a range of two amounts of the same magnitude gives its midpoint:
//!   `từ 200k đến 400k`, `200k 400k` (what `200k - 400k` normalises to),
//!   `200 400k` (from `200-400k`: the first number borrows the unit of the
//!   second), `từ 200k đến 400`.
//!
//! A number without a unit is not a price. Amounts below [`MIN_PRICE_VND`],
//! above [`MAX_PRICE_VND`] and amounts that would overflow are not prices
//! either.

use super::normalize::has_vietnamese_marks;

/// Smallest amount read as a price: `300 vnđ` or `15 dong` is not a gift
/// budget, and the floor keeps such lookalikes out.
pub const MIN_PRICE_VND: i64 = 1_000;
/// Largest amount read as a price; anything bigger is ignored.
pub const MAX_PRICE_VND: i64 = 1_000_000_000_000;

const THOUSAND: i64 = 1_000;
const MILLION: i64 = 1_000_000;

/// A price found in a sentence. `start` and `len` count syllables and cover
/// the whole price phrase, bound words included (`tầm 300 k` is 3 syllables).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriceMatch {
    pub amount_vnd: i64,
    pub start: usize,
    pub len: usize,
}

/// Every price in the sentence, left to right, without overlaps.
pub fn find_prices(syllables: &[&str]) -> Vec<PriceMatch> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < syllables.len() {
        match read_price_at(syllables, i) {
            Some((amount_vnd, end)) => {
                found.push(PriceMatch {
                    amount_vnd,
                    start: i,
                    len: end - i,
                });
                i = end;
            }
            None => i += 1,
        }
    }
    found
}

/// Estimated price of the whole sentence: the first price found, or `None`.
pub fn estimate(syllables: &[&str]) -> Option<i64> {
    find_prices(syllables).first().map(|m| m.amount_vnd)
}

/// A number as written: `mantissa / scale` (`1.5` is 15 / 10).
#[derive(Debug, Clone, Copy)]
struct Num {
    mantissa: i64,
    scale: i64,
    /// Written without a decimal part (thousands separators allowed).
    integer: bool,
}

impl Num {
    fn times(self, mult: i64) -> Option<i64> {
        self.mantissa.checked_mul(mult)?.checked_div(self.scale)
    }
}

/// A number with its unit (attached, `300k`, `1tr5`, or the next word,
/// `300 nghìn`), or a bare number.
enum Base<'a> {
    /// `extendable`: an integer amount in thousands or millions with nothing
    /// attached after the unit, so `rưỡi` or a trailing part may follow.
    Priced {
        amount: i64,
        mult: i64,
        end: usize,
        extendable: bool,
    },
    /// `short_digits`: the token when it is 1-3 plain digits, usable as the
    /// trailing part of `2 triệu 3`.
    Bare {
        num: Num,
        short_digits: Option<&'a str>,
        end: usize,
    },
}

/// One side of a price: a full amount with a unit, or a bare number that
/// only counts as one end of a range such as `200-400k`.
#[derive(Clone, Copy)]
enum Operand {
    Priced { amount: i64, mult: i64, end: usize },
    Bare { num: Num, end: usize },
}

/// Reads a price starting at `start` (bound words first), returning the
/// amount and the index just past it.
///
/// Two amounts form a range only when they are of the same magnitude (the
/// larger is at most 10 times the smaller), so `mua 2 300k` is 300 000, not a
/// range from 2 000. Without `đến`/`tới` between them, two priced amounts
/// must also share a unit (`200k 400k`, but not `1tr 2000k`). A bare number
/// borrows the unit of the other end: forwards always (`200-400k`),
/// backwards only in an explicit `từ X đến Y` (`từ 200k đến 400`).
fn read_price_at(words: &[&str], start: usize) -> Option<(i64, usize)> {
    let mut j = start;
    let mut has_from = false;
    while let Some((n, is_from)) = bound_word_len(words, j) {
        j += n;
        has_from |= is_from;
    }

    let first = read_operand(words, j)?;
    let first_end = match first {
        Operand::Priced { end, .. } | Operand::Bare { end, .. } => end,
    };
    let connector = words.get(first_end).is_some_and(|w| is_range_connector(w));
    let second_at = if connector { first_end + 1 } else { first_end };

    let range = match (first, read_operand(words, second_at)) {
        (
            Operand::Priced {
                amount: lo,
                mult: lo_mult,
                ..
            },
            Some(Operand::Priced {
                amount: hi,
                mult: hi_mult,
                end,
            }),
        ) if connector || lo_mult == hi_mult => Some((lo, hi, end)),
        (
            Operand::Bare { num, .. },
            Some(Operand::Priced {
                amount: hi,
                mult,
                end,
            }),
        ) => num
            .times(mult)
            .and_then(checked_amount)
            .map(|lo| (lo, hi, end)),
        (
            Operand::Priced {
                amount: lo, mult, ..
            },
            Some(Operand::Bare { num, end }),
        ) if connector && has_from => num
            .times(mult)
            .and_then(checked_amount)
            .map(|hi| (lo, hi, end)),
        _ => None,
    };
    if let Some((lo, hi, end)) = range.filter(|&(lo, hi, _)| same_magnitude(lo, hi)) {
        return Some((midpoint(lo, hi)?, end));
    }

    match first {
        Operand::Priced { amount, end, .. } => Some((amount, end)),
        Operand::Bare { .. } => None,
    }
}

/// The larger amount is at most 10 times the smaller.
fn same_magnitude(a: i64, b: i64) -> bool {
    let (small, large) = if a <= b { (a, b) } else { (b, a) };
    small.checked_mul(10).is_some_and(|limit| limit >= large)
}

/// An amount with everything that may follow its unit: `rưỡi`, a trailing
/// part (`2 triệu 3`, `1 triệu 300 nghìn`) and a currency word
/// (`300 nghìn đồng`).
fn read_operand(words: &[&str], j: usize) -> Option<Operand> {
    let (mut amount, mult, mut end, extendable) = match read_base(words, j)? {
        Base::Priced {
            amount,
            mult,
            end,
            extendable,
        } => (amount, mult, end, extendable),
        Base::Bare { num, end, .. } => return Some(Operand::Bare { num, end }),
    };

    if extendable {
        if words.get(end).is_some_and(|w| is_word(w, "rưỡi", "ruoi")) {
            amount = amount.checked_add(mult / 2)?;
            end += 1;
        } else if mult == MILLION {
            match read_base(words, end) {
                Some(Base::Priced {
                    amount: extra,
                    mult: THOUSAND,
                    end: extra_end,
                    ..
                }) if extra < MILLION => {
                    amount = amount.checked_add(extra)?;
                    end = extra_end;
                }
                Some(Base::Bare {
                    short_digits: Some(digits),
                    end: part_end,
                    ..
                }) => {
                    amount = amount.checked_add(trailing_part(digits, mult)?)?;
                    end = part_end;
                }
                _ => {}
            }
        }
    }

    if mult > 1 && words.get(end).and_then(|w| unit_multiplier(w)) == Some(1) {
        end += 1;
    }

    Some(Operand::Priced {
        amount: checked_amount(amount)?,
        mult,
        end,
    })
}

fn read_base<'a>(words: &[&'a str], j: usize) -> Option<Base<'a>> {
    let token = *words.get(j)?;
    let split = token
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
        .unwrap_or(token.len());
    let (number, rest) = token.split_at(split);
    let num = parse_num(number)?;

    if rest.is_empty() {
        if let Some(mult) = words.get(j + 1).and_then(|w| unit_multiplier(w)) {
            return Some(Base::Priced {
                amount: checked_amount(num.times(mult)?)?,
                mult,
                end: j + 2,
                extendable: num.integer && mult >= THOUSAND,
            });
        }
        let short_digits = (num.integer && (1..=3).contains(&number.len())).then_some(number);
        return Some(Base::Bare {
            num,
            short_digits,
            end: j + 1,
        });
    }

    let letters_end = rest
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(rest.len());
    let (unit, trailing) = rest.split_at(letters_end);
    let mult = unit_multiplier(unit)?;
    let mut amount = num.times(mult)?;
    if !trailing.is_empty() {
        if !(num.integer && mult >= THOUSAND) {
            return None;
        }
        amount = amount.checked_add(trailing_part(trailing, mult)?)?;
    }
    Some(Base::Priced {
        amount: checked_amount(amount)?,
        mult,
        end: j + 1,
        extendable: num.integer && mult >= THOUSAND && trailing.is_empty(),
    })
}

/// Parses `300`, `300.000`, `300,000` (thousands separators: every group
/// after the first has 3 digits) and `1.5`, `1,25` (decimal: one separator,
/// then 1-2 digits). Anything else, or a value that overflows, is `None`.
fn parse_num(s: &str) -> Option<Num> {
    let groups: Vec<&str> = s.split(['.', ',']).collect();
    if groups
        .iter()
        .any(|g| g.is_empty() || !g.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let (scale, integer) = match groups.as_slice() {
        [_] => (1, true),
        [_, fraction] if fraction.len() <= 2 => (10_i64.checked_pow(fraction.len() as u32)?, false),
        [_, rest @ ..] if rest.iter().all(|g| g.len() == 3) => (1, true),
        _ => return None,
    };
    let mut mantissa: i64 = 0;
    for b in groups.iter().flat_map(|g| g.bytes()) {
        mantissa = mantissa.checked_mul(10)?.checked_add(i64::from(b - b'0'))?;
    }
    Some(Num {
        mantissa,
        scale,
        integer,
    })
}

/// Digits written after a unit continue the amount below it: after `tr`,
/// `5`, `50` and `500` are all 500 000.
fn trailing_part(digits: &str, mult: i64) -> Option<i64> {
    if digits.is_empty() || digits.len() > 3 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value: i64 = digits.parse().ok()?;
    let place = mult.checked_div(10_i64.checked_pow(digits.len() as u32)?)?;
    value.checked_mul(place)
}

/// Per-syllable accent mode (P18): a syllable with Vietnamese marks must be
/// the accented spelling exactly (`dòng` is not `đồng`, `tủ` is not `từ`); a
/// syllable without marks is compared with the unaccented spelling. Both
/// spellings are lower-case NFC, like the output of `normalize`.
fn is_word(syllable: &str, accented: &str, plain: &str) -> bool {
    if has_vietnamese_marks(syllable) {
        syllable == accented
    } else {
        syllable == plain
    }
}

fn is_any(syllable: &str, words: &[(&str, &str)]) -> bool {
    words
        .iter()
        .any(|&(accented, plain)| is_word(syllable, accented, plain))
}

/// Unit words: accented spelling, unaccented spelling, multiplier.
const UNITS: &[(&str, &str, i64)] = &[
    ("k", "k", THOUSAND),
    ("nghìn", "nghin", THOUSAND),
    ("ngàn", "ngan", THOUSAND),
    ("tr", "tr", MILLION),
    ("triệu", "trieu", MILLION),
    ("củ", "cu", MILLION),
    ("đ", "d", 1),
    ("đồng", "dong", 1),
    ("vnđ", "vnd", 1),
    ("vnd", "vnd", 1),
];

/// First syllable of `không quá`, teencode spellings included, so a
/// following `quá` makes the whole bound part of the price and the analyser
/// never reads its `ko`/`k` as a negation.
const NOT_WORDS: &[(&str, &str)] = &[
    ("không", "khong"),
    ("hông", "hong"),
    ("ko", "ko"),
    ("k", "k"),
    ("hok", "hok"),
    ("kh", "kh"),
];

/// One-syllable bound and approximation words.
const SINGLE_BOUND_WORDS: &[(&str, &str)] =
    &[("dưới", "duoi"), ("tầm", "tam"), ("khoảng", "khoang")];

/// Multiplier of a unit word.
fn unit_multiplier(word: &str) -> Option<i64> {
    UNITS
        .iter()
        .find(|&&(accented, plain, _)| is_word(word, accented, plain))
        .map(|&(_, _, mult)| mult)
}

/// Length in syllables of a bound or approximation word at `j`, if any
/// (`dưới`, `tối đa`, `không quá` and its teencode forms, `tầm`, `khoảng`,
/// `từ`), and whether it is `từ`.
fn bound_word_len(words: &[&str], j: usize) -> Option<(usize, bool)> {
    let first = *words.get(j)?;
    let second = words.get(j + 1).copied();
    let second_is =
        |accented: &str, plain: &str| second.is_some_and(|w| is_word(w, accented, plain));

    if (is_word(first, "tối", "toi") && second_is("đa", "da"))
        || (is_any(first, NOT_WORDS) && second_is("quá", "qua"))
    {
        Some((2, false))
    } else if is_any(first, SINGLE_BOUND_WORDS) {
        Some((1, false))
    } else if is_word(first, "từ", "tu") {
        Some((1, true))
    } else {
        None
    }
}

/// `đến` or `tới` between the two ends of a range.
fn is_range_connector(word: &str) -> bool {
    is_any(word, &[("đến", "den"), ("tới", "toi")])
}

fn midpoint(lo: i64, hi: i64) -> Option<i64> {
    checked_amount(lo.checked_add(hi)? / 2)
}

/// Keeps only amounts that can be a price: from [`MIN_PRICE_VND`] to
/// [`MAX_PRICE_VND`].
fn checked_amount(amount: i64) -> Option<i64> {
    (MIN_PRICE_VND..=MAX_PRICE_VND)
        .contains(&amount)
        .then_some(amount)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::text_analysis::domain::services::normalize::{
        normalize, strip_accents, syllables,
    };

    /// Estimate for a raw sentence, checked both as typed and without accents.
    fn est(text: &str) -> Option<i64> {
        let normalized = normalize(text);
        let accented = estimate(&syllables(&normalized));
        let stripped_text = strip_accents(&normalized);
        let unaccented = estimate(&syllables(&stripped_text));
        assert_eq!(accented, unaccented, "accented vs unaccented: {text}");
        accented
    }

    #[test]
    fn reads_k_and_nghin_forms() {
        for text in [
            "300k",
            "300 k",
            "300 nghìn",
            "300 ngàn",
            "300 ngan",
            "300000đ",
            "300.000 đồng",
            "300,000 vnd",
        ] {
            assert_eq!(est(text), Some(300_000), "{text}");
        }
    }

    #[test]
    fn reads_trieu_and_cu() {
        for text in ["1tr", "1 tr", "1 triệu", "1 trieu", "1 củ"] {
            assert_eq!(est(text), Some(1_000_000), "{text}");
        }
    }

    #[test]
    fn reads_one_and_a_half_million_forms() {
        for text in ["1tr5", "1.5tr", "1,5 triệu", "1 triệu rưỡi", "1 trieu ruoi"] {
            assert_eq!(est(text), Some(1_500_000), "{text}");
        }
    }

    #[test]
    fn reads_million_with_trailing_hundreds() {
        assert_eq!(est("2 triệu 3"), Some(2_300_000));
    }

    #[test]
    fn upper_bound_words_give_the_bound() {
        for text in ["dưới 500k", "tối đa 500k", "không quá 500k"] {
            assert_eq!(est(text), Some(500_000), "{text}");
        }
    }

    #[test]
    fn range_gives_midpoint() {
        for text in [
            "từ 200k đến 400k",
            "200k - 400k",
            "200-400k",
            "từ 200 tới 400 nghìn",
        ] {
            assert_eq!(est(text), Some(300_000), "{text}");
        }
    }

    #[test]
    fn approximate_words_give_the_amount() {
        for text in ["tầm 300k", "khoảng 300k"] {
            assert_eq!(est(text), Some(300_000), "{text}");
        }
    }

    #[test]
    fn first_of_two_prices_wins() {
        assert_eq!(est("son 300k và hoa 200k"), Some(300_000));
    }

    #[test]
    fn bare_number_is_not_a_price() {
        for text in ["300", "1000 năm", "số 7"] {
            assert_eq!(est(text), None, "{text}");
        }
    }

    #[test]
    fn huge_number_is_ignored_without_overflow() {
        for text in [
            "1000000000001đ",
            "2000000 triệu",
            "99999999999999999999999999999k",
            "9.999.999.999.999.999.999 tr",
        ] {
            assert_eq!(est(text), None, "{text}");
        }
    }

    #[test]
    fn reads_compound_amounts_and_currency_words() {
        assert_eq!(est("1 triệu 300 nghìn"), Some(1_300_000));
        assert_eq!(est("1tr 300k"), Some(1_300_000));
        assert_eq!(est("300 nghìn đồng"), Some(300_000));
        assert_eq!(est("1k5"), Some(1_500));
    }

    #[test]
    fn zero_and_malformed_numbers_are_not_prices() {
        for text in ["0k", "1.5.3k", "1tr5555", "1.5tr5"] {
            assert_eq!(est(text), None, "{text}");
        }
    }

    /// Prices of a sentence as typed (no unaccented cross-check).
    fn matches(text: &str) -> Vec<PriceMatch> {
        let normalized = normalize(text);
        find_prices(&syllables(&normalized))
    }

    fn one(amount_vnd: i64, start: usize, len: usize) -> Vec<PriceMatch> {
        vec![PriceMatch {
            amount_vnd,
            start,
            len,
        }]
    }

    #[test]
    fn bare_number_of_another_magnitude_does_not_form_a_range() {
        assert_eq!(est("mua 2 300k"), Some(300_000));
        assert_eq!(est("số 7 300k"), Some(300_000));
        assert_eq!(matches("mua 2 300k"), one(300_000, 2, 1));
    }

    #[test]
    fn adjacent_amounts_with_different_units_are_not_a_range() {
        assert_eq!(est("1tr 2000k"), Some(1_000_000));
    }

    #[test]
    fn same_magnitude_ranges_still_read() {
        assert_eq!(est("1-2tr"), Some(1_500_000));
        assert_eq!(est("50-100k"), Some(75_000));
    }

    #[test]
    fn explicit_range_borrows_unit_backwards() {
        assert_eq!(est("từ 200k đến 400"), Some(300_000));
        assert_eq!(est("từ 200k đến 4000"), Some(200_000));
    }

    #[test]
    fn accented_lookalikes_are_not_price_words() {
        assert!(matches("iphone 15 dòng pro max").is_empty());
        assert_eq!(matches("muốn cái tủ 300k"), one(300_000, 3, 1));
        assert_eq!(matches("tôi đã 300k"), one(300_000, 2, 1));
        assert_eq!(matches("tám 300k"), one(300_000, 1, 1));
        assert_eq!(matches("1 triệu ruồi"), one(1_000_000, 0, 2));
    }

    #[test]
    fn amounts_below_one_thousand_are_not_prices() {
        for text in ["300 vnđ", "15 dong", "500đ"] {
            assert_eq!(est(text), None, "{text}");
        }
    }

    #[test]
    fn bound_words_including_teencode_start_the_match() {
        for text in [
            "không quá 500k",
            "ko quá 500k",
            "k quá 500k",
            "hông quá 500k",
        ] {
            assert_eq!(matches(text), one(500_000, 0, 3), "{text}");
        }
        for text in ["hok quá 500k", "kh quá 500k", "ko qua 500k"] {
            assert_eq!(matches(text), one(500_000, 0, 3), "{text}");
        }
        assert_eq!(matches("dưới 500k"), one(500_000, 0, 2));
        assert_eq!(matches("tầm 300k"), one(300_000, 0, 2));
    }

    #[test]
    fn match_len_covers_ranges_and_compound_amounts() {
        assert_eq!(matches("từ 200k đến 400k nhé"), one(300_000, 0, 4));
        assert_eq!(matches("son 1 triệu 300 nghìn"), one(1_300_000, 1, 4));
    }

    #[test]
    fn nfd_unit_word_reads_after_normalize() {
        assert_eq!(matches("300 nghi\u{0300}n"), one(300_000, 0, 2));
        assert_eq!(matches("1 trie\u{0323}\u{0302}u"), one(1_000_000, 0, 2));
    }

    #[test]
    fn match_positions_cover_prefix_and_unit_in_syllables() {
        let normalized = normalize("muốn son tầm 300 k nhé");
        let s = syllables(&normalized);
        assert_eq!(
            find_prices(&s),
            [PriceMatch {
                amount_vnd: 300_000,
                start: 2,
                len: 3
            }]
        );
    }
}
