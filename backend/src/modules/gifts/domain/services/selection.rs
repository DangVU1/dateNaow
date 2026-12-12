//! Rule-based gift selection (spec §7.4, P54, P55).
//!
//! Wish candidates first: one per item of each analysed wish of the linked
//! partner, priced from the wish or, failing that, from the catalogue
//! average of that gift type (spec §7.2 step 5); no price → dropped. Step 1
//! keeps prices within the budget, then a disliked tag excludes. Score:
//! very wanted, each liked tag, occasion fit, price ≥ 80 % of the budget,
//! minus the repeat penalty when chosen at another occasion. Ideas of the
//! catalogue are ranked the same way (never "very wanted") and always
//! follow the wishes, so "Gợi ý khác" continues into the catalogue.
//!
//! Integer arithmetic only: scores are `i32`, money is `i64` VND.

use std::collections::BTreeSet;

use crate::modules::gifts::domain::{GiftIdea, GiftKey, OccasionTag, ReasonKind};
use crate::modules::text_analysis::domain::WishAnalysis;

/// Most gifts shown for one occasion in one round (O13).
pub const MAX_SHOWN: usize = 10;

/// Points of each criterion (spec §7.4). `repeat` is subtracted. Task 6
/// reads them from `GIFT_WEIGHT_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GiftWeights {
    pub very_wanted: i32,
    pub tag: i32,
    pub occasion: i32,
    pub price_fit: i32,
    pub repeat: i32,
}

impl Default for GiftWeights {
    /// 3 / 2 / 1 / 1 / 3 (spec §7.4).
    fn default() -> Self {
        Self {
            very_wanted: 3,
            tag: 2,
            occasion: 1,
            price_fit: 1,
            repeat: 3,
        }
    }
}

/// One wished gift: an item of an analysed wish.
/// Never log it: it holds gift names, tags and prices (plan 4 Global
/// Constraints).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WishCandidate {
    /// The dictionary gift type name.
    pub gift_name: String,
    /// The item's tags and the sentence's context tags.
    pub tags: BTreeSet<String>,
    pub very_wanted: bool,
    /// The price read in the sentence, if any.
    pub price_vnd: Option<i64>,
}

impl WishCandidate {
    /// One candidate per item: tags = item tags ∪ context tags; very wanted
    /// and price from the whole sentence.
    pub fn from_analysis(analysis: &WishAnalysis) -> Vec<WishCandidate> {
        analysis
            .items
            .iter()
            .map(|item| WishCandidate {
                gift_name: item.gift_name.clone(),
                tags: item.tags.union(&analysis.context_tags).cloned().collect(),
                very_wanted: analysis.very_wanted,
                price_vnd: analysis.price_vnd,
            })
            .collect()
    }
}

/// Everything selection needs, already read and permission-checked by the
/// application layer.
/// Never log it: it holds gift names, tags and prices (plan 4 Global
/// Constraints).
#[derive(Debug, Clone)]
pub struct SelectionInput<'a> {
    pub budget_vnd: i64,
    /// The occasion's tag; `None` for a casual date (no occasion criterion).
    pub occasion: Option<OccasionTag>,
    /// Tags the giver noted the partner likes.
    pub liked: &'a BTreeSet<String>,
    /// Tags the giver noted the partner dislikes.
    pub disliked: &'a BTreeSet<String>,
    /// Empty when not linked.
    pub wishes: &'a [WishCandidate],
    /// Visible ideas (hidden ones are skipped here too).
    pub ideas: &'a [GiftIdea],
    /// Keys chosen by the same giver in the same couple at other occasions.
    pub chosen_before: &'a BTreeSet<GiftKey>,
    pub weights: GiftWeights,
}

/// A ranked gift.
/// Never log it: it holds gift names, tags and prices (plan 4 Global
/// Constraints).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scored {
    pub key: GiftKey,
    /// The gift type name of a wish, or the idea's name.
    pub gift_name: String,
    /// A wish: its price. An idea: its min price.
    pub price_min_vnd: i64,
    /// A wish: its price. An idea: min(max price, budget).
    pub price_max_vnd: i64,
    pub score: i32,
    pub reason: Reason,
    /// Whether the gift comes from a wish. Internal only: never leaves the
    /// application layer, so no response tells wishes from ideas by a
    /// field (P59).
    pub from_wish: bool,
}

/// The main reason of a suggestion (P55).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    pub kind: ReasonKind,
    /// The liked tag, for [`ReasonKind::LikedTag`] only.
    pub tag: Option<String>,
}

/// The full ranking: wishes first (if any survive), then the catalogue
/// (P54). Empty when the budget is 0 or less.
pub fn rank(input: &SelectionInput) -> Vec<Scored> {
    let budget = input.budget_vnd;
    if budget <= 0 {
        return Vec::new();
    }

    let mut wishes: Vec<Scored> = input
        .wishes
        .iter()
        .filter_map(|wish| {
            let price = wish
                .price_vnd
                .or_else(|| estimated_price(&wish.gift_name, input.ideas))?;
            if price > budget || wish.tags.iter().any(|t| input.disliked.contains(t)) {
                return None;
            }
            let fits = input
                .occasion
                .is_some_and(|occasion| fits_occasion(&wish.gift_name, occasion, input.ideas));
            Some(score(
                input,
                Candidate {
                    key: GiftKey::of_type(&wish.gift_name),
                    gift_name: wish.gift_name.clone(),
                    price_min_vnd: price,
                    price_vnd: price,
                    has_tag: &|tag| wish.tags.contains(tag),
                    very_wanted: wish.very_wanted,
                    fits_occasion: fits,
                    from_wish: true,
                },
            ))
        })
        .collect();
    sort_ranked(&mut wishes, budget);
    // Two items with the same key: keep the best, the first after sorting.
    let mut seen = BTreeSet::new();
    wishes.retain(|scored| seen.insert(scored.key.clone()));

    let mut ideas: Vec<Scored> = input
        .ideas
        .iter()
        .filter(|idea| {
            !idea.hidden
                && idea.fields.price_min_vnd <= budget
                && !idea.fields.tags.iter().any(|t| input.disliked.contains(t))
        })
        .map(|idea| {
            let fields = &idea.fields;
            let key = match fields.gift_type.as_deref() {
                Some(gift_type) => GiftKey::of_type(gift_type),
                None => GiftKey::Idea(idea.id),
            };
            score(
                input,
                Candidate {
                    key,
                    gift_name: fields.name.clone(),
                    price_min_vnd: fields.price_min_vnd,
                    price_vnd: fields.price_max_vnd.min(budget),
                    has_tag: &|tag| fields.tags.iter().any(|t| t == tag),
                    very_wanted: false,
                    fits_occasion: input
                        .occasion
                        .is_some_and(|occasion| fields.occasions.contains(&occasion)),
                    from_wish: false,
                },
            )
        })
        .collect();
    sort_ranked(&mut ideas, budget);

    wishes.extend(ideas);
    wishes
}

/// One wish item or idea, ready to score.
struct Candidate<'a> {
    key: GiftKey,
    gift_name: String,
    price_min_vnd: i64,
    /// The price used for the price point and the sort.
    price_vnd: i64,
    has_tag: &'a dyn Fn(&str) -> bool,
    very_wanted: bool,
    fits_occasion: bool,
    from_wish: bool,
}

/// Scores a candidate and picks its main reason (P55).
fn score(input: &SelectionInput, candidate: Candidate) -> Scored {
    let weights = input.weights;
    let matched: Vec<&String> = input
        .liked
        .iter()
        .filter(|tag| (candidate.has_tag)(tag))
        .collect();

    let very_wanted = if candidate.very_wanted {
        weights.very_wanted
    } else {
        0
    };
    let tag = i32::try_from(matched.len())
        .unwrap_or(i32::MAX)
        .saturating_mul(weights.tag);
    let occasion = if candidate.fits_occasion {
        weights.occasion
    } else {
        0
    };
    // price ≥ 80 % of the budget, in integers: price × 5 ≥ budget × 4.
    let price_fit = if candidate.price_vnd.saturating_mul(5) >= input.budget_vnd.saturating_mul(4) {
        weights.price_fit
    } else {
        0
    };
    let repeat = if input.chosen_before.contains(&candidate.key) {
        weights.repeat
    } else {
        0
    };

    // Most points wins; on a tie the earlier criterion of this list wins.
    let criteria = [
        (very_wanted, ReasonKind::VeryWanted),
        (tag, ReasonKind::LikedTag),
        (occasion, ReasonKind::Occasion),
        (price_fit, ReasonKind::BudgetFit),
    ];
    let mut main: Option<(i32, ReasonKind)> = None;
    for (points, kind) in criteria {
        if points > 0 && main.is_none_or(|(best, _)| points > best) {
            main = Some((points, kind));
        }
    }
    let reason = match main {
        Some((_, ReasonKind::LikedTag)) => Reason {
            kind: ReasonKind::LikedTag,
            tag: matched.first().map(|tag| (*tag).clone()),
        },
        Some((_, kind)) => Reason { kind, tag: None },
        None => Reason {
            kind: ReasonKind::BudgetFit,
            tag: None,
        },
    };

    Scored {
        key: candidate.key,
        gift_name: candidate.gift_name,
        price_min_vnd: candidate.price_min_vnd,
        price_max_vnd: candidate.price_vnd,
        score: very_wanted
            .saturating_add(tag)
            .saturating_add(occasion)
            .saturating_add(price_fit)
            .saturating_sub(repeat),
        reason,
        from_wish: candidate.from_wish,
    }
}

/// Score descending, then price closer to the budget, then name, then key.
fn sort_ranked(ranked: &mut [Scored], budget: i64) {
    ranked.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| {
                budget
                    .abs_diff(a.price_max_vnd)
                    .cmp(&budget.abs_diff(b.price_max_vnd))
            })
            .then_with(|| a.gift_name.cmp(&b.gift_name))
            .then_with(|| a.key.cmp(&b.key))
    });
}

/// Visible ideas whose gift type is `gift_name` (case-insensitive, NFC).
fn visible_of_type<'a>(
    gift_name: &str,
    ideas: &'a [GiftIdea],
) -> impl Iterator<Item = &'a GiftIdea> {
    let key = GiftKey::of_type(gift_name);
    ideas.iter().filter(move |idea| {
        !idea.hidden
            && idea
                .fields
                .gift_type
                .as_deref()
                .is_some_and(|gift_type| GiftKey::of_type(gift_type) == key)
    })
}

/// The next gift not shown yet; `None` when none is left or `MAX_SHOWN`
/// gifts were shown already (O13).
pub fn next<'a>(ranked: &'a [Scored], shown: &[GiftKey]) -> Option<&'a Scored> {
    if shown.len() >= MAX_SHOWN {
        return None;
    }
    ranked.iter().find(|scored| !shown.contains(&scored.key))
}

/// The catalogue price of a gift type (spec §7.2 step 5): the average of
/// `(min + max) / 2` over visible ideas of that type (case-insensitive),
/// rounded to the nearest 1 000 VND, half up. `None` without such an idea.
pub fn estimated_price(gift_name: &str, ideas: &[GiftIdea]) -> Option<i64> {
    let (count, sum) =
        visible_of_type(gift_name, ideas).fold((0_i128, 0_i128), |(n, sum), idea| {
            let fields = &idea.fields;
            (
                n + 1,
                sum + i128::from(fields.price_min_vnd) + i128::from(fields.price_max_vnd),
            )
        });
    if count == 0 {
        return None;
    }
    // avg((min + max) / 2) = sum / (2n); to the nearest 1 000, half up:
    // (sum + 1 000 n) / (2 000 n) × 1 000.
    i64::try_from((sum + count * 1_000) / (count * 2_000) * 1_000).ok()
}

/// Whether a gift type suits the occasion: some visible idea of that type
/// (case-insensitive) lists it.
pub fn fits_occasion(gift_name: &str, occasion: OccasionTag, ideas: &[GiftIdea]) -> bool {
    visible_of_type(gift_name, ideas).any(|idea| idea.fields.occasions.contains(&occasion))
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::modules::gifts::domain::{GiftIdeaFields, Holiday};
    use crate::modules::text_analysis::domain::WishItem;

    const VALENTINE: OccasionTag = OccasionTag::Holiday(Holiday::Valentine);
    const CHRISTMAS: OccasionTag = OccasionTag::Holiday(Holiday::Christmas);

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    /// A deterministic id from the name, so ideas with different names have
    /// different ids.
    fn id_of(name: &str) -> Uuid {
        let n = name.bytes().fold(17_u128, |acc, b| {
            acc.wrapping_mul(131).wrapping_add(u128::from(b))
        });
        Uuid::from_u128(n)
    }

    fn idea(
        name: &str,
        gift_type: Option<&str>,
        min: i64,
        max: i64,
        tags: &[&str],
        occasions: &[OccasionTag],
    ) -> GiftIdea {
        GiftIdea {
            id: id_of(name),
            fields: GiftIdeaFields {
                name: name.to_owned(),
                gift_type: gift_type.map(str::to_owned),
                price_min_vnd: min,
                price_max_vnd: max,
                tags: tags.iter().map(|t| (*t).to_owned()).collect(),
                occasions: occasions.to_vec(),
            },
            hidden: false,
        }
    }

    fn hidden(mut idea: GiftIdea) -> GiftIdea {
        idea.hidden = true;
        idea
    }

    fn wish(
        gift_name: &str,
        tags: &[&str],
        very_wanted: bool,
        price: Option<i64>,
    ) -> WishCandidate {
        WishCandidate {
            gift_name: gift_name.to_owned(),
            tags: set(tags),
            very_wanted,
            price_vnd: price,
        }
    }

    /// Owns the data a `SelectionInput` borrows.
    struct Case {
        budget: i64,
        occasion: Option<OccasionTag>,
        liked: BTreeSet<String>,
        disliked: BTreeSet<String>,
        wishes: Vec<WishCandidate>,
        ideas: Vec<GiftIdea>,
        chosen: BTreeSet<GiftKey>,
        weights: GiftWeights,
    }

    impl Case {
        fn new(budget: i64) -> Self {
            Self {
                budget,
                occasion: None,
                liked: BTreeSet::new(),
                disliked: BTreeSet::new(),
                wishes: Vec::new(),
                ideas: Vec::new(),
                chosen: BTreeSet::new(),
                weights: GiftWeights::default(),
            }
        }

        fn rank(&self) -> Vec<Scored> {
            rank(&SelectionInput {
                budget_vnd: self.budget,
                occasion: self.occasion,
                liked: &self.liked,
                disliked: &self.disliked,
                wishes: &self.wishes,
                ideas: &self.ideas,
                chosen_before: &self.chosen,
                weights: self.weights,
            })
        }
    }

    fn names(ranked: &[Scored]) -> Vec<&str> {
        ranked.iter().map(|s| s.gift_name.as_str()).collect()
    }

    fn find<'a>(ranked: &'a [Scored], name: &str) -> &'a Scored {
        ranked
            .iter()
            .find(|s| s.gift_name == name)
            .unwrap_or_else(|| panic!("{name} should be ranked"))
    }

    fn reason(kind: ReasonKind) -> Reason {
        Reason { kind, tag: None }
    }

    fn liked_tag(tag: &str) -> Reason {
        Reason {
            kind: ReasonKind::LikedTag,
            tag: Some(tag.to_owned()),
        }
    }

    #[test]
    fn default_weights_are_3_2_1_1_3() {
        assert_eq!(
            GiftWeights::default(),
            GiftWeights {
                very_wanted: 3,
                tag: 2,
                occasion: 1,
                price_fit: 1,
                repeat: 3,
            }
        );
    }

    #[test]
    fn step1_drops_wishes_over_budget() {
        let mut case = Case::new(500_000);
        case.wishes = vec![
            wish("Son", &[], false, Some(500_000)),
            wish("Nước hoa", &[], false, Some(500_001)),
            wish("Nến thơm", &[], false, Some(300_000)),
        ];
        let ranked = case.rank();
        // Son: 500 000 ≤ 500 000 kept; 500 000 × 5 = 2 500 000 ≥ 500 000 × 4
        // = 2 000 000 → +1 = 1. Nến thơm: 300 000 × 5 = 1 500 000 < 2 000 000
        // → 0. Nước hoa: 500 001 > 500 000 → dropped.
        assert_eq!(names(&ranked), ["Son", "Nến thơm"]);
        assert_eq!(find(&ranked, "Son").score, 1);
        assert_eq!(find(&ranked, "Nến thơm").score, 0);
        assert!(ranked.iter().all(|s| s.from_wish));
        let son = find(&ranked, "Son");
        assert_eq!(son.key, GiftKey::of_type("Son"));
        assert_eq!((son.price_min_vnd, son.price_max_vnd), (500_000, 500_000));
    }

    #[test]
    fn wish_without_price_uses_catalogue_average_rounded_to_1000() {
        let ideas = vec![
            idea("Hộp nến A", Some("Nến thơm"), 200_000, 400_000, &[], &[]),
            idea("Hộp nến B", Some("nến thơm"), 300_000, 500_000, &[], &[]),
            hidden(idea(
                "Hộp nến C",
                Some("Nến thơm"),
                1_000_000,
                2_000_000,
                &[],
                &[],
            )),
            idea("Son đỏ", Some("Son"), 100_000, 200_000, &[], &[]),
        ];
        // Visible "Nến thơm" ideas (case-insensitive): (200k + 400k) / 2 =
        // 300k and (300k + 500k) / 2 = 400k → average 350 000. Hidden C
        // does not count.
        assert_eq!(estimated_price("Nến thơm", &ideas), Some(350_000));
        assert_eq!(estimated_price("NẾN THƠM", &ideas), Some(350_000));
        assert_eq!(estimated_price("Ví", &ideas), None);
        assert_eq!(estimated_price("Nến thơm", &[]), None);

        // Rounding to 1 000, half up: (200 000 + 401 000) / 2 = 300 500 →
        // 301 000; (200 000 + 400 998) / 2 = 300 499 → 300 000.
        let half = [idea("Nến X", Some("Nến thơm"), 200_000, 401_000, &[], &[])];
        assert_eq!(estimated_price("Nến thơm", &half), Some(301_000));
        let below = [idea("Nến Y", Some("Nến thơm"), 200_000, 400_998, &[], &[])];
        assert_eq!(estimated_price("Nến thơm", &below), Some(300_000));

        // The wish takes 350 000 ≤ 400 000; 350 000 × 5 = 1 750 000 ≥
        // 400 000 × 4 = 1 600 000 → +1 = 1. The ideas follow it.
        let mut case = Case::new(400_000);
        case.ideas = ideas;
        case.wishes = vec![wish("Nến thơm", &[], false, None)];
        let ranked = case.rank();
        let first = &ranked[0];
        assert_eq!(first.gift_name, "Nến thơm");
        assert!(first.from_wish);
        assert_eq!(first.key, GiftKey::of_type("Nến thơm"));
        assert_eq!(
            (first.price_min_vnd, first.price_max_vnd),
            (350_000, 350_000)
        );
        assert_eq!(first.score, 1);
        assert_eq!(ranked.iter().filter(|s| s.from_wish).count(), 1);
    }

    #[test]
    fn wish_without_any_price_is_dropped() {
        let mut case = Case::new(500_000);
        case.wishes = vec![wish("Son", &[], true, None)];
        case.ideas = vec![
            idea("Hộp nến", Some("Nến thơm"), 100_000, 200_000, &[], &[]),
            hidden(idea("Son ẩn", Some("Son"), 100_000, 200_000, &[], &[])),
        ];
        let ranked = case.rank();
        // No price in the sentence and no visible "Son" idea → dropped; only
        // the catalogue is left.
        assert_eq!(names(&ranked), ["Hộp nến"]);
        assert!(ranked.iter().all(|s| !s.from_wish));
    }

    #[test]
    fn very_wanted_adds_3() {
        let mut case = Case::new(1_000_000);
        case.wishes = vec![
            wish("Son", &[], true, Some(100_000)),
            wish("Nến thơm", &[], false, Some(100_000)),
        ];
        // 100 000 × 5 = 500 000 < 1 000 000 × 4 → no price point.
        // Son: +3 = 3. Nến thơm: 0.
        let ranked = case.rank();
        assert_eq!(names(&ranked), ["Son", "Nến thơm"]);
        assert_eq!(find(&ranked, "Son").score, 3);
        assert_eq!(find(&ranked, "Son").reason, reason(ReasonKind::VeryWanted));
        assert_eq!(find(&ranked, "Nến thơm").score, 0);

        // The weight is read from the input: 5 instead of 3.
        case.weights.very_wanted = 5;
        assert_eq!(find(&case.rank(), "Son").score, 5);
    }

    #[test]
    fn each_liked_tag_adds_2_using_item_and_context_tags() {
        let analysis = WishAnalysis {
            items: vec![
                WishItem {
                    gift_name: "Nến thơm".to_owned(),
                    tags: set(&["thư giãn"]),
                },
                WishItem {
                    gift_name: "Son".to_owned(),
                    tags: BTreeSet::new(),
                },
            ],
            context_tags: set(&["lãng mạn"]),
            very_wanted: false,
            price_vnd: Some(100_000),
        };
        let candidates = WishCandidate::from_analysis(&analysis);
        assert_eq!(
            candidates,
            [
                wish("Nến thơm", &["lãng mạn", "thư giãn"], false, Some(100_000)),
                wish("Son", &["lãng mạn"], false, Some(100_000)),
            ]
        );

        let mut case = Case::new(1_000_000);
        case.liked = set(&["thư giãn", "lãng mạn", "du lịch"]);
        case.wishes = candidates;
        let ranked = case.rank();
        // Nến thơm: {lãng mạn, thư giãn} ∩ liked = 2 tags × 2 = 4. Son:
        // {lãng mạn} → 1 × 2 = 2. 100 000 × 5 < 1 000 000 × 4 → no price
        // point. The reason tag is the first matched tag in set order.
        assert_eq!(names(&ranked), ["Nến thơm", "Son"]);
        assert_eq!(find(&ranked, "Nến thơm").score, 4);
        assert_eq!(find(&ranked, "Nến thơm").reason, liked_tag("lãng mạn"));
        assert_eq!(find(&ranked, "Son").score, 2);
        assert_eq!(find(&ranked, "Son").reason, liked_tag("lãng mạn"));
    }

    #[test]
    fn occasion_fit_adds_1_through_gift_type_and_is_skipped_for_casual() {
        // Ideas cost more than the budget, so only the wishes are ranked;
        // the ideas still decide the occasion fit of the wishes.
        let ideas = vec![
            idea(
                "Hộp nến",
                Some("Nến thơm"),
                900_000,
                1_000_000,
                &[],
                &[VALENTINE, OccasionTag::Birthday],
            ),
            idea(
                "Son môi đỏ",
                Some("Son"),
                900_000,
                1_000_000,
                &[],
                &[CHRISTMAS],
            ),
            hidden(idea(
                "Son ẩn",
                Some("Son"),
                900_000,
                1_000_000,
                &[],
                &[VALENTINE],
            )),
        ];
        assert!(fits_occasion("Nến thơm", VALENTINE, &ideas));
        assert!(fits_occasion("nến thơm", OccasionTag::Birthday, &ideas));
        assert!(!fits_occasion("Nến thơm", CHRISTMAS, &ideas));
        assert!(fits_occasion("Son", CHRISTMAS, &ideas));
        assert!(
            !fits_occasion("Son", VALENTINE, &ideas),
            "hidden idea ignored"
        );
        assert!(!fits_occasion("Ví", VALENTINE, &ideas));

        let mut case = Case::new(500_000);
        case.ideas = ideas;
        case.wishes = vec![
            wish("Nến thơm", &[], false, Some(100_000)),
            wish("Son", &[], false, Some(100_000)),
        ];
        // 100 000 × 5 < 500 000 × 4 → no price point.
        // Valentine: Nến thơm +1 = 1; Son 0.
        case.occasion = Some(VALENTINE);
        let ranked = case.rank();
        assert_eq!(names(&ranked), ["Nến thơm", "Son"]);
        assert_eq!(find(&ranked, "Nến thơm").score, 1);
        assert_eq!(
            find(&ranked, "Nến thơm").reason,
            reason(ReasonKind::Occasion)
        );
        assert_eq!(find(&ranked, "Son").score, 0);

        // Casual date: no occasion criterion → both 0.
        case.occasion = None;
        let ranked = case.rank();
        assert_eq!(find(&ranked, "Nến thơm").score, 0);
        assert_eq!(
            find(&ranked, "Nến thơm").reason,
            reason(ReasonKind::BudgetFit)
        );
        assert_eq!(find(&ranked, "Son").score, 0);
    }

    #[test]
    fn price_at_least_80_percent_adds_1() {
        let mut case = Case::new(500_000);
        case.wishes = vec![
            wish("Son", &[], false, Some(400_000)),
            wish("Nến thơm", &[], false, Some(399_000)),
            wish("Ví", &[], false, Some(500_000)),
        ];
        let ranked = case.rank();
        // 80 % of 500 000 is 400 000 (compared as price × 5 ≥ budget × 4 =
        // 2 000 000). Son: 2 000 000 → +1. Nến thơm: 1 995 000 → 0.
        // Ví: 2 500 000 → +1.
        assert_eq!(find(&ranked, "Son").score, 1);
        assert_eq!(find(&ranked, "Son").reason, reason(ReasonKind::BudgetFit));
        assert_eq!(find(&ranked, "Nến thơm").score, 0);
        assert_eq!(find(&ranked, "Ví").score, 1);

        // A budget that is not a round number: 80 % of 333 333 is
        // 266 666.4. Budget × 4 = 1 333 332. 266 667 × 5 = 1 333 335 → +1;
        // 266 666 × 5 = 1 333 330 → 0.
        let mut odd = Case::new(333_333);
        odd.wishes = vec![
            wish("Son", &[], false, Some(266_667)),
            wish("Nến thơm", &[], false, Some(266_666)),
        ];
        let ranked = odd.rank();
        assert_eq!(find(&ranked, "Son").score, 1);
        assert_eq!(find(&ranked, "Nến thơm").score, 0);
    }

    #[test]
    fn chosen_at_previous_occasion_subtracts_3() {
        let mut case = Case::new(1_000_000);
        case.wishes = vec![wish("Nến thơm", &[], true, Some(100_000))];
        case.ideas = vec![
            idea("Hộp nến", Some("Nến thơm"), 100_000, 200_000, &[], &[]),
            idea("Sổ tay", None, 100_000, 200_000, &[], &[]),
            idea("Bút", None, 100_000, 200_000, &[], &[]),
        ];
        case.chosen = [GiftKey::of_type("nến THƠM"), GiftKey::Idea(id_of("Sổ tay"))].into();
        let ranked = case.rank();
        // No price points: 100 000 × 5 and 200 000 × 5 < 4 000 000.
        // Wish Nến thơm: +3 − 3 = 0, still "very wanted" as its reason.
        let wish_item = ranked.iter().find(|s| s.from_wish).expect("wish ranked");
        assert_eq!(wish_item.gift_name, "Nến thơm");
        assert_eq!(wish_item.score, 0);
        assert_eq!(wish_item.reason, reason(ReasonKind::VeryWanted));
        // Idea "Hộp nến" has the same type key → 0 − 3 = −3. "Sổ tay" by
        // its idea key → −3. "Bút" → 0.
        assert_eq!(find(&ranked, "Hộp nến").score, -3);
        assert_eq!(
            find(&ranked, "Hộp nến").reason,
            reason(ReasonKind::BudgetFit)
        );
        assert_eq!(find(&ranked, "Sổ tay").score, -3);
        assert_eq!(find(&ranked, "Bút").score, 0);
        // Ideas: Bút (0), then Hộp nến and Sổ tay (−3, same distance
        // 800 000, by name: "H" < "S").
        assert_eq!(names(&ranked), ["Nến thơm", "Bút", "Hộp nến", "Sổ tay"]);
    }

    #[test]
    fn disliked_tag_excludes() {
        let mut case = Case::new(500_000);
        case.disliked = set(&["ngọt"]);
        case.liked = set(&["thư giãn"]);
        case.wishes = vec![
            // Excluded even though it would score 3 + 2 = 5.
            wish("Kẹo", &["ngọt", "thư giãn"], true, Some(100_000)),
            wish("Son", &[], false, Some(100_000)),
        ];
        case.ideas = vec![
            idea("Hộp socola", None, 100_000, 200_000, &["ngọt"], &[]),
            idea("Sổ tay", None, 100_000, 200_000, &[], &[]),
        ];
        assert_eq!(names(&case.rank()), ["Son", "Sổ tay"]);
    }

    #[test]
    fn tie_goes_to_price_closer_to_budget_then_name() {
        let mut case = Case::new(1_000_000);
        case.wishes = vec![
            wish("Bánh", &[], false, Some(300_000)),
            wish("Áo", &[], false, Some(200_000)),
            wish("Cài tóc", &[], false, Some(300_000)),
            wish("Đèn", &[], true, Some(100_000)),
        ];
        // Đèn: 3. The others: 0 (all below 800 000). Distance to the
        // budget: Bánh 700 000, Cài tóc 700 000, Áo 800 000. Bánh and Cài
        // tóc tie on distance → by name ("B" < "C").
        assert_eq!(names(&case.rank()), ["Đèn", "Bánh", "Cài tóc", "Áo"]);

        // Same score, price and name → by key (types before ideas).
        case.wishes.clear();
        case.ideas = vec![
            idea("Sổ tay", None, 100_000, 200_000, &[], &[]),
            idea("Sổ tay", Some("Sổ"), 100_000, 200_000, &[], &[]),
        ];
        let ranked = case.rank();
        assert_eq!(names(&ranked), ["Sổ tay", "Sổ tay"]);
        assert!(ranked[0].key < ranked[1].key);
        assert_eq!(ranked[0].key, GiftKey::of_type("Sổ"));
    }

    #[test]
    fn item_without_any_criterion_gets_the_budget_fit_reason() {
        let mut case = Case::new(1_000_000);
        case.occasion = Some(VALENTINE);
        case.wishes = vec![
            // 100 000 × 5 < 4 000 000; no idea of its type → 0.
            wish("Son", &[], false, Some(100_000)),
            // Only −3.
            wish("Nến thơm", &[], false, Some(100_000)),
        ];
        case.chosen = [GiftKey::of_type("Nến thơm")].into();
        case.ideas = vec![idea("Sổ tay", None, 100_000, 200_000, &[], &[])];
        let ranked = case.rank();
        for name in ["Son", "Nến thơm", "Sổ tay"] {
            assert_eq!(
                find(&ranked, name).reason,
                reason(ReasonKind::BudgetFit),
                "{name}"
            );
        }
        assert_eq!(find(&ranked, "Son").score, 0);
        assert_eq!(find(&ranked, "Nến thơm").score, -3);
        assert_eq!(find(&ranked, "Sổ tay").score, 0);

        // Casual date: no criterion at all.
        case.occasion = None;
        case.chosen.clear();
        assert_eq!(
            find(&case.rank(), "Son").reason,
            reason(ReasonKind::BudgetFit)
        );
    }

    #[test]
    fn idea_occasion_fit_uses_its_own_occasions_column() {
        let mut case = Case::new(500_000);
        case.occasion = Some(VALENTINE);
        case.ideas = vec![
            idea(
                "Hộp nến A",
                Some("Nến thơm"),
                100_000,
                200_000,
                &[],
                &[VALENTINE],
            ),
            // Same type as A, but its own column has no Valentine → 0.
            idea(
                "Hộp nến B",
                Some("Nến thơm"),
                100_000,
                200_000,
                &[],
                &[CHRISTMAS],
            ),
            idea("Sổ tay", None, 100_000, 200_000, &[], &[VALENTINE]),
        ];
        // Price 200 000 × 5 = 1 000 000 < 2 000 000 → no price point.
        let ranked = case.rank();
        assert_eq!(find(&ranked, "Hộp nến A").score, 1);
        assert_eq!(
            find(&ranked, "Hộp nến A").reason,
            reason(ReasonKind::Occasion)
        );
        assert_eq!(find(&ranked, "Hộp nến B").score, 0);
        assert_eq!(find(&ranked, "Sổ tay").score, 1);
        assert_eq!(names(&ranked), ["Hộp nến A", "Sổ tay", "Hộp nến B"]);

        case.occasion = None;
        assert!(case.rank().iter().all(|s| s.score == 0));
    }

    #[test]
    fn falls_back_to_ideas_when_not_linked() {
        let mut case = Case::new(500_000);
        case.liked = set(&["thư giãn"]);
        case.ideas = vec![
            idea("Sổ tay", None, 100_000, 200_000, &["thư giãn"], &[]),
            idea("Đồng hồ", None, 300_000, 600_000, &[], &[]),
        ];
        let ranked = case.rank();
        // Sổ tay: 1 liked tag × 2 = 2; price 200 000 × 5 < 2 000 000.
        // Đồng hồ: price min(600 000, 500 000) = 500 000 → +1 = 1.
        assert_eq!(names(&ranked), ["Sổ tay", "Đồng hồ"]);
        assert_eq!(find(&ranked, "Sổ tay").score, 2);
        assert_eq!(find(&ranked, "Sổ tay").reason, liked_tag("thư giãn"));
        assert_eq!(find(&ranked, "Đồng hồ").score, 1);
        assert!(ranked.iter().all(|s| !s.from_wish));
    }

    #[test]
    fn falls_back_to_ideas_when_no_wish_survives_step_1_or_dislikes() {
        let mut case = Case::new(500_000);
        case.disliked = set(&["ngọt"]);
        case.wishes = vec![
            wish("Nước hoa", &[], true, Some(2_000_000)),
            wish("Kẹo", &["ngọt"], true, Some(100_000)),
        ];
        case.ideas = vec![idea("Sổ tay", None, 100_000, 200_000, &[], &[])];
        let ranked = case.rank();
        assert_eq!(names(&ranked), ["Sổ tay"]);
        assert!(!ranked[0].from_wish);
    }

    #[test]
    fn ideas_never_get_very_wanted_and_hidden_ideas_never_appear() {
        let mut case = Case::new(1_000_000);
        case.liked = set(&["thư giãn"]);
        case.ideas = vec![
            idea("Sổ tay", None, 100_000, 200_000, &["thư giãn"], &[]),
            hidden(idea("Đồng hồ", None, 100_000, 200_000, &["thư giãn"], &[])),
        ];
        let ranked = case.rank();
        // Sổ tay: 2 (tag) only, never +3; price 200 000 × 5 < 4 000 000.
        assert_eq!(names(&ranked), ["Sổ tay"]);
        assert_eq!(ranked[0].score, 2);
        assert_eq!(ranked[0].reason, liked_tag("thư giãn"));
        assert_eq!(ranked[0].key, GiftKey::Idea(id_of("Sổ tay")));
        assert!(!ranked[0].from_wish);
    }

    #[test]
    fn idea_fits_when_min_price_fits_and_uses_min_of_max_and_budget() {
        let mut case = Case::new(500_000);
        case.ideas = vec![
            idea("Đồng hồ", None, 450_000, 900_000, &[], &[]),
            idea("Nhẫn", None, 500_000, 600_000, &[], &[]),
            idea("Vòng tay", None, 500_001, 600_000, &[], &[]),
            idea("Sổ tay", None, 100_000, 300_000, &[], &[]),
        ];
        let ranked = case.rank();
        // Vòng tay: min 500 001 > 500 000 → out. Đồng hồ: price min(900 000,
        // 500 000) = 500 000 → +1, distance 0. Nhẫn: min(600 000, 500 000)
        // = 500 000 → +1, distance 0 → by name ("N" < "Đ" in byte order).
        // Sổ tay: 300 000 × 5 = 1 500 000 < 2 000 000 → 0.
        assert_eq!(names(&ranked), ["Nhẫn", "Đồng hồ", "Sổ tay"]);
        let watch = find(&ranked, "Đồng hồ");
        assert_eq!(
            (watch.price_min_vnd, watch.price_max_vnd),
            (450_000, 500_000)
        );
        assert_eq!(watch.score, 1);
        let ring = find(&ranked, "Nhẫn");
        assert_eq!((ring.price_min_vnd, ring.price_max_vnd), (500_000, 500_000));
        let notebook = find(&ranked, "Sổ tay");
        assert_eq!(
            (notebook.price_min_vnd, notebook.price_max_vnd),
            (100_000, 300_000)
        );
        assert_eq!(notebook.score, 0);
    }

    #[test]
    fn next_skips_shown_continues_into_ideas_and_stops_after_ten() {
        let mut case = Case::new(500_000);
        case.wishes = vec![
            wish("Son", &[], false, Some(300_000)),
            wish("Nến thơm", &[], false, Some(200_000)),
        ];
        case.ideas = (1..=12)
            .map(|i| idea(&format!("Ý tưởng {i:02}"), None, 100_000, 100_000, &[], &[]))
            .collect();
        let ranked = case.rank();
        // All score 0. Wishes: Son (distance 200 000) then Nến thơm
        // (300 000). Ideas: all distance 400 000 → by name 01..12.
        assert_eq!(ranked.len(), 14);
        assert_eq!(&names(&ranked)[..3], ["Son", "Nến thơm", "Ý tưởng 01"]);

        let key = |name: &str| find(&ranked, name).key.clone();
        let name_of = |s: Option<&Scored>| s.map(|s| s.gift_name.clone());
        assert_eq!(name_of(next(&ranked, &[])).as_deref(), Some("Son"));
        // Shown keys match case-insensitively.
        assert_eq!(
            name_of(next(&ranked, &[GiftKey::of_type("son")])).as_deref(),
            Some("Nến thơm")
        );
        let mut shown = vec![key("Son"), key("Nến thơm")];
        assert_eq!(
            name_of(next(&ranked, &shown)).as_deref(),
            Some("Ý tưởng 01"),
            "continues into the catalogue"
        );
        for i in 1..=7 {
            shown.push(key(&format!("Ý tưởng {i:02}")));
        }
        assert_eq!(shown.len(), 9);
        assert_eq!(
            name_of(next(&ranked, &shown)).as_deref(),
            Some("Ý tưởng 08")
        );
        shown.push(key("Ý tưởng 08"));
        assert_eq!(shown.len(), MAX_SHOWN);
        assert_eq!(next(&ranked, &shown), None, "ten shown: stop");

        // Everything shown → None.
        assert_eq!(next(&ranked[..1], &[key("Son")]), None);
        assert_eq!(next(&[], &[]), None);
    }

    #[test]
    fn next_skips_ideas_that_share_a_shown_type_key() {
        let mut case = Case::new(500_000);
        case.wishes = vec![wish("Nến thơm", &[], false, Some(300_000))];
        case.ideas = vec![
            idea("Hộp nến A", Some("nến thơm"), 100_000, 200_000, &[], &[]),
            idea("Hộp nến B", Some("Nến thơm"), 100_000, 200_000, &[], &[]),
            idea("Sổ tay", None, 100_000, 200_000, &[], &[]),
        ];
        let ranked = case.rank();
        // All score 0 (200 000 × 5 = 1 000 000 < 2 000 000; 300 000 × 5 =
        // 1 500 000 < 2 000 000). Ideas tie on distance 300 000 → by name.
        assert_eq!(
            names(&ranked),
            ["Nến thơm", "Hộp nến A", "Hộp nến B", "Sổ tay"]
        );
        // Once the wish "Nến thơm" is shown, both ideas of that type share
        // its key and are skipped.
        let shown = [GiftKey::of_type("Nến thơm")];
        assert_eq!(
            next(&ranked, &shown).map(|s| s.gift_name.as_str()),
            Some("Sổ tay")
        );
    }

    #[test]
    fn main_reason_prefers_largest_points_then_very_wanted_tag_occasion_price() {
        // Default weights 3/2/1/1/3, budget 500 000, casual date.
        let mut case = Case::new(500_000);
        case.liked = set(&["lãng mạn", "thư giãn"]);
        case.wishes = vec![
            // very wanted 3 > tag 2 → very wanted.
            wish("Kẹo", &["thư giãn"], true, Some(100_000)),
            // very wanted 3 < tags 2 × 2 = 4 → liked tag, first in set order.
            wish("Hoa", &["lãng mạn", "thư giãn"], true, Some(100_000)),
        ];
        let ranked = case.rank();
        assert_eq!(find(&ranked, "Kẹo").reason, reason(ReasonKind::VeryWanted));
        assert_eq!(find(&ranked, "Hoa").reason, liked_tag("lãng mạn"));

        // Every weight 1, Valentine: ties go very wanted > tag > occasion >
        // price. Ideas cost more than the budget: they only give the types
        // their Valentine fit.
        let mut case = Case::new(500_000);
        case.weights = GiftWeights {
            very_wanted: 1,
            tag: 1,
            occasion: 1,
            price_fit: 1,
            repeat: 3,
        };
        case.occasion = Some(VALENTINE);
        case.liked = set(&["lãng mạn", "thư giãn"]);
        case.ideas = vec![
            idea(
                "Hộp nến",
                Some("Nến thơm"),
                900_000,
                1_000_000,
                &[],
                &[VALENTINE],
            ),
            idea(
                "Hộp son",
                Some("Son"),
                900_000,
                1_000_000,
                &[],
                &[VALENTINE],
            ),
            idea("Hộp ví", Some("Ví"), 900_000, 1_000_000, &[], &[VALENTINE]),
        ];
        // 450 000 × 5 = 2 250 000 ≥ 2 000 000 → price point.
        case.wishes = vec![
            // 1 + 1 + 1 + 1 = 4, all tied → very wanted.
            wish("Nến thơm", &["thư giãn"], true, Some(450_000)),
            // tag 1, occasion 1, price 1 = 3, tied → liked tag.
            wish("Son", &["thư giãn"], false, Some(450_000)),
            // occasion 1, price 1 = 2, tied → occasion.
            wish("Ví", &[], false, Some(450_000)),
            // price 1 → budget fit.
            wish("Bút", &[], false, Some(450_000)),
            // very wanted 1 < tags 2 × 1 = 2 → liked tag; 100 000 → no
            // price point; no idea of type "Gấu bông" → no occasion. 3.
            wish("Gấu bông", &["lãng mạn", "thư giãn"], true, Some(100_000)),
        ];
        let ranked = case.rank();
        assert_eq!(find(&ranked, "Nến thơm").score, 4);
        assert_eq!(
            find(&ranked, "Nến thơm").reason,
            reason(ReasonKind::VeryWanted)
        );
        assert_eq!(find(&ranked, "Son").score, 3);
        assert_eq!(find(&ranked, "Son").reason, liked_tag("thư giãn"));
        assert_eq!(find(&ranked, "Ví").score, 2);
        assert_eq!(find(&ranked, "Ví").reason, reason(ReasonKind::Occasion));
        assert_eq!(find(&ranked, "Bút").score, 1);
        assert_eq!(find(&ranked, "Bút").reason, reason(ReasonKind::BudgetFit));
        assert_eq!(find(&ranked, "Gấu bông").score, 3);
        assert_eq!(find(&ranked, "Gấu bông").reason, liked_tag("lãng mạn"));

        // Price 2 > occasion 1 → budget fit wins for Ví (1 + 2 = 3).
        case.weights.price_fit = 2;
        let ranked = case.rank();
        assert_eq!(find(&ranked, "Ví").score, 3);
        assert_eq!(find(&ranked, "Ví").reason, reason(ReasonKind::BudgetFit));
    }

    #[test]
    fn worked_example_of_p54() {
        let candle = WishAnalysis {
            items: vec![WishItem {
                gift_name: "Nến thơm".to_owned(),
                tags: set(&["thư giãn"]),
            }],
            context_tags: BTreeSet::new(),
            very_wanted: true,
            price_vnd: Some(300_000),
        };
        let lipstick = WishAnalysis {
            items: vec![WishItem {
                gift_name: "Son".to_owned(),
                tags: BTreeSet::new(),
            }],
            context_tags: BTreeSet::new(),
            very_wanted: false,
            price_vnd: Some(450_000),
        };
        let mut case = Case::new(500_000);
        case.occasion = Some(OccasionTag::Birthday);
        case.liked = set(&["thư giãn"]);
        case.wishes = [&candle, &lipstick]
            .into_iter()
            .flat_map(WishCandidate::from_analysis)
            .collect();
        let ranked = case.rank();
        // Nến thơm: +3 (very wanted) +2 (thư giãn); 300 000 × 5 = 1 500 000
        // < 2 000 000 → 5. Son: 450 000 × 5 = 2 250 000 ≥ 2 000 000 → 1.
        // No ideas → no occasion point.
        assert_eq!(names(&ranked), ["Nến thơm", "Son"]);
        assert_eq!(find(&ranked, "Nến thơm").score, 5);
        assert_eq!(
            find(&ranked, "Nến thơm").reason,
            reason(ReasonKind::VeryWanted)
        );
        assert_eq!(find(&ranked, "Son").score, 1);

        // A third wish worth 3 (very wanted, 100 000 → no price point).
        case.wishes.push(wish("Đồng hồ", &[], true, Some(100_000)));
        assert_eq!(names(&case.rank()), ["Nến thơm", "Đồng hồ", "Son"]);

        // Valentine, after Nến thơm was chosen for the birthday: 5 − 3 = 2.
        // Son (1) still comes after it, but the 3-point gift goes first.
        case.occasion = Some(VALENTINE);
        case.chosen = [GiftKey::of_type("Nến thơm")].into();
        let ranked = case.rank();
        assert_eq!(find(&ranked, "Nến thơm").score, 2);
        assert_eq!(names(&ranked), ["Đồng hồ", "Nến thơm", "Son"]);
    }

    #[test]
    fn zero_budget_returns_nothing() {
        for budget in [0, -1] {
            let mut case = Case::new(budget);
            case.wishes = vec![wish("Thiệp", &[], true, Some(0))];
            case.ideas = vec![idea("Thiệp tay", None, 0, 0, &[], &[])];
            assert!(case.rank().is_empty(), "budget {budget}");
        }
    }

    #[test]
    fn duplicate_gift_keys_from_two_wishes_keep_the_best() {
        let mut case = Case::new(500_000);
        case.wishes = vec![
            // 450 000 × 5 = 2 250 000 ≥ 2 000 000 → 1.
            wish("Son", &[], false, Some(450_000)),
            // +3; 200 000 × 5 < 2 000 000 → 3.
            wish("son", &[], true, Some(200_000)),
            // 0.
            wish("Nến thơm", &[], false, Some(100_000)),
        ];
        let ranked = case.rank();
        let lipsticks: Vec<&Scored> = ranked
            .iter()
            .filter(|s| s.key == GiftKey::of_type("Son"))
            .collect();
        assert_eq!(lipsticks.len(), 1);
        assert_eq!(lipsticks[0].gift_name, "son");
        assert_eq!(lipsticks[0].score, 3);
        assert_eq!(lipsticks[0].price_max_vnd, 200_000);
        assert_eq!(names(&ranked), ["son", "Nến thơm"]);
    }
}
