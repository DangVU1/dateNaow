//! Place recommendation (spec §7.1, P34, DECISIONS #33). Pure: the caller
//! computes the origin (step 1, the midpoint) and converts the start time to
//! Vietnam time.
//!
//! Order: drop hidden places → within 5 km → budget → open at the start
//! time → if fewer than 3 remain, redo from a 10 km radius → rating
//! threshold → score → sort (score desc, then nearer, then name, then id) →
//! top 10.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use chrono::NaiveDateTime;
use uuid::Uuid;

use crate::modules::places::domain::entities::place::Place;
use crate::modules::places::domain::value_objects::geo::{GeoPoint, haversine_km};

/// First search radius.
pub const DEFAULT_RADIUS_KM: f64 = 5.0;
/// Radius used when fewer than [`MIN_CANDIDATES`] places pass every filter.
pub const WIDE_RADIUS_KM: f64 = 10.0;
/// Fewer survivors than this widens the radius; this many good places
/// trigger the rating threshold.
pub const MIN_CANDIDATES: usize = 3;
/// A "good" rating: 4.0★, stored ×10.
pub const GOOD_RATING_X10: i16 = 40;
/// Most places returned.
pub const MAX_RESULTS: usize = 10;

/// Weights of the score components (env-configurable in the application).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weights {
    pub rating: f64,
    pub tags: f64,
    pub distance: f64,
    pub price: f64,
    pub dislike: f64,
}

impl Default for Weights {
    /// Rating 4, tags 3, distance 2, price 1, dislike 3 (P34, #33).
    fn default() -> Self {
        Self {
            rating: 4.0,
            tags: 3.0,
            distance: 2.0,
            price: 1.0,
            dislike: 3.0,
        }
    }
}

/// What the recommendation needs besides the catalogue. Tags must be in the
/// normalised [`Phrase`](crate::modules::text_analysis::domain::Phrase) form,
/// the same form place tags are stored in.
pub struct RecommendInput<'a> {
    /// The midpoint, already computed (step 1 lives in the application).
    pub origin: GeoPoint,
    pub outing_budget_vnd: i64,
    /// Start of the date, Vietnam time.
    pub starts_at_local: NaiveDateTime,
    /// The viewer's own liked tags, never the partner's.
    pub liked_tags: &'a BTreeSet<String>,
    pub disliked_tags: &'a BTreeSet<String>,
    pub weights: Weights,
}

/// One recommended place. `distance_km` is internal only and never sent to
/// clients.
#[derive(Clone, Copy, PartialEq)]
pub struct Ranked {
    pub place_id: Uuid,
    pub score: f64,
    pub distance_km: f64,
}

/// Hides `distance_km`: distances from the midpoint could help locate the
/// partner if they reached the logs (P33, P43).
impl std::fmt::Debug for Ranked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ranked")
            .field("place_id", &self.place_id)
            .field("score", &self.score)
            .finish_non_exhaustive()
    }
}

/// Up to [`MAX_RESULTS`] places, best first.
pub fn recommend(places: &[Place], input: &RecommendInput) -> Vec<Ranked> {
    let visible: Vec<&Place> = places.iter().filter(|p| !p.hidden).collect();
    let filter = |radius_km: f64| -> Vec<(&Place, f64)> {
        within_radius(visible.iter().copied(), input.origin, radius_km)
            .into_iter()
            .filter(|(p, _)| fits_budget(p, input.outing_budget_vnd))
            .filter(|(p, _)| open_at(p, input.starts_at_local))
            .collect()
    };

    let mut radius_km = DEFAULT_RADIUS_KM;
    let mut candidates = filter(radius_km);
    if candidates.len() < MIN_CANDIDATES {
        radius_km = WIDE_RADIUS_KM;
        candidates = filter(radius_km);
    }

    let mut ranked: Vec<(&Place, Ranked)> = apply_rating_threshold(candidates)
        .into_iter()
        .map(|(place, distance_km)| {
            let ranked = Ranked {
                place_id: place.id,
                score: score(place, distance_km, radius_km, input),
                distance_km,
            };
            (place, ranked)
        })
        .collect();
    ranked.sort_by(|(pa, a), (pb, b)| compare(pa, a, pb, b));
    ranked.truncate(MAX_RESULTS);
    ranked.into_iter().map(|(_, r)| r).collect()
}

/// Score descending, then nearer, then name, then id.
fn compare(pa: &Place, a: &Ranked, pb: &Place, b: &Ranked) -> Ordering {
    b.score
        .total_cmp(&a.score)
        .then_with(|| a.distance_km.total_cmp(&b.distance_km))
        .then_with(|| pa.fields.name.cmp(&pb.fields.name))
        .then_with(|| pa.id.cmp(&pb.id))
}

/// Places within `km` of `origin` (inclusive), with their distance.
pub fn within_radius<'a>(
    places: impl IntoIterator<Item = &'a Place>,
    origin: GeoPoint,
    km: f64,
) -> Vec<(&'a Place, f64)> {
    places
        .into_iter()
        .map(|p| (p, haversine_km(origin, p.fields.location)))
        .filter(|(_, d)| *d <= km)
        .collect()
}

/// `min price × 2 ≤ budget`; overflow counts as over budget.
pub fn fits_budget(place: &Place, budget_vnd: i64) -> bool {
    place
        .fields
        .price_min_vnd
        .checked_mul(2)
        .is_some_and(|twice| twice <= budget_vnd)
}

/// Open at `local` (Vietnam time); unknown hours count as open.
pub fn open_at(place: &Place, local: NaiveDateTime) -> bool {
    place.fields.hours.is_open_at(local).unwrap_or(true)
}

/// When at least [`MIN_CANDIDATES`] candidates are rated 4.0★ or more, only
/// those are kept; otherwise all are.
pub fn apply_rating_threshold(candidates: Vec<(&Place, f64)>) -> Vec<(&Place, f64)> {
    let is_good = |p: &Place| p.fields.rating_x10 >= GOOD_RATING_X10;
    let good = candidates.iter().filter(|(p, _)| is_good(p)).count();
    if good >= MIN_CANDIDATES {
        candidates.into_iter().filter(|(p, _)| is_good(p)).collect()
    } else {
        candidates
    }
}

/// Weighted sum of rating, liked tags, nearness and price fit, minus the
/// disliked-tag term; each component is scaled to 0-1.
pub fn score(place: &Place, distance_km: f64, radius_km: f64, input: &RecommendInput) -> f64 {
    let fields = &place.fields;
    let w = &input.weights;

    let rating = clamp01((fields.rating() - 1.0) / 4.0);
    let liked = tag_share(&fields.tags, input.liked_tags);
    let disliked = tag_share(&fields.tags, input.disliked_tags);
    let nearness = if radius_km > 0.0 {
        clamp01(1.0 - distance_km / radius_km)
    } else {
        0.0
    };
    // In f64 so a large budget or price cannot overflow.
    let price = if input.outing_budget_vnd > 0 {
        let budget = input.outing_budget_vnd as f64;
        let pair = fields.price_min_vnd as f64 + fields.price_max_vnd as f64;
        clamp01(1.0 - (budget - pair).abs() / budget)
    } else {
        0.0
    };

    w.rating * rating + w.tags * liked + w.distance * nearness + w.price * price
        - w.dislike * disliked
}

/// Share of `wanted` that the place's tags contain; 0 when `wanted` is
/// empty.
fn tag_share(place_tags: &[String], wanted: &BTreeSet<String>) -> f64 {
    if wanted.is_empty() {
        return 0.0;
    }
    let matched = wanted.iter().filter(|t| place_tags.contains(t)).count();
    clamp01(matched as f64 / wanted.len() as f64)
}

/// `x` limited to 0..=1; NaN becomes 0.
fn clamp01(x: f64) -> f64 {
    if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) }
}

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, NaiveTime};

    use super::*;
    use crate::modules::places::domain::enums::category::Category;
    use crate::modules::places::domain::value_objects::geo::EARTH_RADIUS_KM;
    use crate::modules::places::domain::value_objects::opening_hours::{DayRange, OpeningHours};
    use crate::modules::places::domain::value_objects::place_fields::PlaceFields;

    /// Chợ Bến Thành.
    const ORIGIN: (f64, f64) = (10.7725, 106.6980);
    const BUDGET: i64 = 500_000;

    fn origin() -> GeoPoint {
        GeoPoint::new(ORIGIN.0, ORIGIN.1).expect("origin in box")
    }

    /// A point `km` due north of the origin: along a meridian the haversine
    /// distance is exactly `R × Δlat`.
    fn north(km: f64) -> GeoPoint {
        let dlat = (km / EARTH_RADIUS_KM).to_degrees();
        GeoPoint::new(ORIGIN.0 + dlat, ORIGIN.1).expect("point in box")
    }

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).expect("time")
    }

    /// Saturday 2026-12-12 19:00, Vietnam time (12:00 UTC).
    fn saturday_7pm() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 12)
            .expect("date")
            .and_time(t(19, 0))
    }

    /// 4.5★, 100k-200k per person, no tags, unknown hours.
    fn place(id: u128, name: &str, km: f64) -> Place {
        Place {
            id: Uuid::from_u128(id),
            fields: PlaceFields {
                name: name.to_owned(),
                address: "địa chỉ".to_owned(),
                area: "Quận 1".to_owned(),
                location: north(km),
                price_min_vnd: 100_000,
                price_max_vnd: 200_000,
                rating_x10: 45,
                category: Category::Food,
                tags: Vec::new(),
                hours: OpeningHours::default(),
            },
            photo_file: None,
            hidden: false,
        }
    }

    fn with_rating(mut p: Place, rating_x10: i16) -> Place {
        p.fields.rating_x10 = rating_x10;
        p
    }

    fn with_tags(mut p: Place, tags: &[&str]) -> Place {
        p.fields.tags = tags.iter().map(|t| (*t).to_owned()).collect();
        p
    }

    fn with_price(mut p: Place, min: i64, max: i64) -> Place {
        p.fields.price_min_vnd = min;
        p.fields.price_max_vnd = max;
        p
    }

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|t| (*t).to_owned()).collect()
    }

    fn input<'a>(
        liked: &'a BTreeSet<String>,
        disliked: &'a BTreeSet<String>,
    ) -> RecommendInput<'a> {
        RecommendInput {
            origin: origin(),
            outing_budget_vnd: BUDGET,
            starts_at_local: saturday_7pm(),
            liked_tags: liked,
            disliked_tags: disliked,
            weights: Weights::default(),
        }
    }

    fn ids(ranked: &[Ranked]) -> Vec<u128> {
        ranked.iter().map(|r| r.place_id.as_u128()).collect()
    }

    fn score_of(ranked: &[Ranked], id: u128) -> f64 {
        ranked
            .iter()
            .find(|r| r.place_id.as_u128() == id)
            .map(|r| r.score)
            .expect("place is ranked")
    }

    #[test]
    fn step2_keeps_only_places_within_5_km() {
        let places = [
            place(1, "a", 1.0),
            place(2, "b", 4.9),
            place(3, "c", 5.1),
            place(4, "d", 8.0),
            place(5, "e", 3.0),
        ];
        let kept = within_radius(&places, origin(), DEFAULT_RADIUS_KM);
        let kept_ids: Vec<_> = kept.iter().map(|(p, _)| p.id.as_u128()).collect();
        assert_eq!(kept_ids, [1, 2, 5]);
        assert!((kept[1].1 - 4.9).abs() < 1e-9, "distance {}", kept[1].1);

        // Three places survive inside 5 km, so 5.1 km and 8 km stay out.
        let (liked, disliked) = (set(&[]), set(&[]));
        let ranked = recommend(&places, &input(&liked, &disliked));
        let mut got = ids(&ranked);
        got.sort_unstable();
        assert_eq!(got, [1, 2, 5]);
    }

    #[test]
    fn step2_widens_to_10_km_when_fewer_than_3_survive_all_filters() {
        // Four places inside 5 km, but three of them are over budget: only
        // one survives every filter, so the search is redone at 10 km.
        let places = [
            place(1, "near cheap", 1.0),
            with_price(place(2, "near pricey 1", 2.0), 300_000, 400_000),
            with_price(place(3, "near pricey 2", 3.0), 300_000, 400_000),
            with_price(place(4, "near pricey 3", 4.0), 300_000, 400_000),
            place(5, "far 7", 7.0),
            place(6, "far 9", 9.0),
            place(7, "too far", 12.0),
        ];
        let (liked, disliked) = (set(&[]), set(&[]));
        let ranked = recommend(&places, &input(&liked, &disliked));
        let mut got = ids(&ranked);
        got.sort_unstable();
        assert_eq!(got, [1, 5, 6]);
        let far = ranked
            .iter()
            .find(|r| r.place_id.as_u128() == 5)
            .expect("far place ranked");
        assert!((far.distance_km - 7.0).abs() < 1e-9);
        // Nearness uses the widened 10 km radius: 4 × 0.875 (4.5★)
        // + 2 × (1 − 7/10) + 1 × (1 − |500k − 300k| / 500k) = 3.5 + 0.6 + 0.6.
        assert!((far.score - 4.7).abs() < 1e-9, "score {}", far.score);
    }

    #[test]
    fn step2_widens_to_10_km_when_opening_hours_leave_fewer_than_3() {
        // Open 08:00-17:00 on Saturday: closed at 19:00.
        let daytime = |p: Place| {
            let mut p = p;
            p.fields.hours = OpeningHours::new(vec![DayRange {
                weekday: 5,
                opens_at: t(8, 0),
                closes_at: t(17, 0),
            }])
            .expect("valid hours");
            p
        };
        let places = [
            daytime(place(1, "closed 1", 1.0)),
            daytime(place(2, "closed 2", 2.0)),
            daytime(place(3, "closed 3", 3.0)),
            place(4, "open near", 1.0),
            place(5, "open far", 7.0),
        ];
        let (liked, disliked) = (set(&[]), set(&[]));
        let mut got = ids(&recommend(&places, &input(&liked, &disliked)));
        got.sort_unstable();
        assert_eq!(got, [4, 5]);
    }

    #[test]
    fn ranked_debug_hides_distance() {
        let ranked = Ranked {
            place_id: Uuid::from_u128(1),
            score: 1.0,
            distance_km: 3.2718,
        };
        let debug = format!("{ranked:?}");
        assert!(!debug.contains("3.27"), "{debug}");
    }

    #[test]
    fn step3_keeps_place_when_twice_min_price_fits_budget() {
        let cheap = with_price(place(1, "a", 1.0), 200_000, 300_000);
        let pricey = with_price(place(2, "b", 1.0), 300_000, 400_000);
        let exact = with_price(place(3, "c", 1.0), 250_000, 250_000);
        assert!(fits_budget(&cheap, 500_000), "200k × 2 = 400k ≤ 500k");
        assert!(!fits_budget(&pricey, 500_000), "300k × 2 = 600k > 500k");
        assert!(fits_budget(&exact, 500_000), "250k × 2 = 500k ≤ 500k");
        let huge = with_price(place(4, "d", 1.0), i64::MAX, i64::MAX);
        assert!(!fits_budget(&huge, i64::MAX), "overflow is over budget");
    }

    #[test]
    fn step4_filters_by_opening_hours_at_start_time_in_vietnam_time() {
        let mut evening = place(1, "evening", 1.0);
        evening.fields.hours = OpeningHours::new(vec![DayRange {
            weekday: 5,
            opens_at: t(18, 0),
            closes_at: t(23, 0),
        }])
        .expect("hours");
        // Open at 12:00 on Saturday: the UTC time of a 19:00 Vietnam start.
        let daytime = {
            let mut p = place(2, "daytime", 1.0);
            p.fields.hours = OpeningHours::new(vec![DayRange {
                weekday: 5,
                opens_at: t(8, 0),
                closes_at: t(17, 0),
            }])
            .expect("hours");
            p
        };
        assert!(open_at(&evening, saturday_7pm()));
        assert!(!open_at(&daytime, saturday_7pm()));

        let (liked, disliked) = (set(&[]), set(&[]));
        let ranked = recommend(&[evening, daytime], &input(&liked, &disliked));
        assert_eq!(ids(&ranked), [1]);
    }

    #[test]
    fn step4_keeps_place_without_hours() {
        let unknown = place(1, "unknown hours", 1.0);
        assert!(open_at(&unknown, saturday_7pm()));
        let (liked, disliked) = (set(&[]), set(&[]));
        assert_eq!(ids(&recommend(&[unknown], &input(&liked, &disliked))), [1]);
    }

    #[test]
    fn step5_rating_threshold_applies_only_with_three_good_places() {
        let three_good = [
            with_rating(place(1, "a", 1.0), 45),
            with_rating(place(2, "b", 1.0), 40),
            with_rating(place(3, "c", 1.0), 41),
            with_rating(place(4, "d", 1.0), 39),
        ];
        let kept = apply_rating_threshold(three_good.iter().map(|p| (p, 1.0)).collect());
        let kept_ids: Vec<_> = kept.iter().map(|(p, _)| p.id.as_u128()).collect();
        assert_eq!(kept_ids, [1, 2, 3]);

        let two_good = [
            with_rating(place(1, "a", 1.0), 45),
            with_rating(place(2, "b", 1.0), 40),
            with_rating(place(3, "c", 1.0), 30),
            with_rating(place(4, "d", 1.0), 20),
        ];
        let kept = apply_rating_threshold(two_good.iter().map(|p| (p, 1.0)).collect());
        assert_eq!(kept.len(), 4);

        // Through `recommend` too.
        let (liked, disliked) = (set(&[]), set(&[]));
        let mut got = ids(&recommend(&three_good, &input(&liked, &disliked)));
        got.sort_unstable();
        assert_eq!(got, [1, 2, 3]);
    }

    #[test]
    fn step5_higher_rating_wins_over_one_tag_with_default_weights() {
        // Same distance and price, one liked tag. With weights 4/3/2/1:
        // A = 4.8★, no tag: 4 × 0.95 = 3.8 (the plan wrote 3.2, a slip: the
        //     order is the same).
        // B = 4.0★, 1/1 tag: 4 × 0.75 + 3 × 1 = 6.0.
        // C = 5.0★, no tag: 4 × 1 = 4.0.
        // So B > C > A.
        let places = [
            with_rating(place(1, "A", 1.0), 48),
            with_tags(with_rating(place(2, "B", 1.0), 40), &["lãng mạn"]),
            with_rating(place(3, "C", 1.0), 50),
        ];
        let (liked, disliked) = (set(&["lãng mạn"]), set(&[]));
        let ranked = recommend(&places, &input(&liked, &disliked));
        assert_eq!(ids(&ranked), [2, 3, 1]);
        // Distance and price parts are equal, so the gaps are exact.
        let a = score_of(&ranked, 1);
        assert!((score_of(&ranked, 2) - a - (6.0 - 3.8)).abs() < 1e-9);
        assert!((score_of(&ranked, 3) - a - (4.0 - 3.8)).abs() < 1e-9);
    }

    #[test]
    fn step5_scores_match_hand_computed_values() {
        let p = with_price(
            with_tags(
                with_rating(place(1, "a", 2.0), 43),
                &["lãng mạn", "yên tĩnh", "sân vườn"],
            ),
            150_000,
            250_000,
        );
        let liked = set(&["lãng mạn", "yên tĩnh", "rooftop"]);
        let disliked = set(&["sân vườn", "ồn ào"]);
        let inp = input(&liked, &disliked);
        // rating 4 × (4.3 − 1) / 4 = 3.3
        // tags   3 × 2/3            = 2.0
        // near   2 × (1 − 2/5)      = 1.2
        // price  1 × (1 − |500k − 400k| / 500k) = 0.8
        // dislike 3 × 1/2           = 1.5
        let expected = 3.3 + 2.0 + 1.2 + 0.8 - 1.5;
        let got = score(&p, 2.0, DEFAULT_RADIUS_KM, &inp);
        assert!((got - expected).abs() < 1e-9, "{got} vs {expected}");

        // Price far above the budget: the price part is clamped to 0, not
        // negative. 600k + 800k = 1.4M vs 500k.
        let pricey = with_price(with_rating(place(2, "b", 2.0), 43), 600_000, 800_000);
        let none = set(&[]);
        let plain = input(&none, &none);
        let got = score(&pricey, 2.0, DEFAULT_RADIUS_KM, &plain);
        assert!((got - (3.3 + 1.2)).abs() < 1e-9, "{got}");

        // Nearness at the edge of the radius is 0, never negative.
        let got = score(&pricey, 12.0, WIDE_RADIUS_KM, &plain);
        assert!((got - 3.3).abs() < 1e-9, "{got}");
    }

    #[test]
    fn step5_more_matching_tags_ranks_higher_at_equal_rating() {
        let places = [
            with_tags(place(1, "one tag", 1.0), &["lãng mạn"]),
            with_tags(place(2, "two tags", 1.0), &["lãng mạn", "yên tĩnh"]),
            place(3, "no tag", 1.0),
        ];
        let (liked, disliked) = (set(&["lãng mạn", "yên tĩnh"]), set(&[]));
        let ranked = recommend(&places, &input(&liked, &disliked));
        assert_eq!(ids(&ranked), [2, 1, 3]);
    }

    #[test]
    fn step5_disliked_tag_lowers_rank_but_does_not_exclude() {
        let places = [
            with_tags(place(1, "noisy", 1.0), &["ồn ào"]),
            place(2, "quiet", 1.0),
            place(3, "quiet too", 1.0),
        ];
        let (liked, disliked) = (set(&[]), set(&["ồn ào"]));
        let ranked = recommend(&places, &input(&liked, &disliked));
        assert_eq!(ids(&ranked), [2, 3, 1]);
        assert!((score_of(&ranked, 2) - score_of(&ranked, 1) - 3.0).abs() < 1e-9);
    }

    #[test]
    fn step5_price_closer_to_budget_ranks_higher_all_else_equal() {
        let places = [
            with_price(place(1, "cheap", 1.0), 50_000, 50_000),
            with_price(place(2, "fits", 1.0), 200_000, 300_000),
            with_price(place(3, "middle", 1.0), 100_000, 150_000),
        ];
        let (liked, disliked) = (set(&[]), set(&[]));
        let ranked = recommend(&places, &input(&liked, &disliked));
        assert_eq!(ids(&ranked), [2, 3, 1]);
    }

    #[test]
    fn ties_break_by_distance_then_name() {
        // Only the rating counts, so every place has the same score.
        let places = [
            place(1, "An", 2.0),
            place(2, "Cúc", 1.0),
            place(3, "Bình", 1.0),
            place(5, "Bình", 1.0),
            place(4, "Bình", 1.0),
        ];
        let (liked, disliked) = (set(&[]), set(&[]));
        let mut inp = input(&liked, &disliked);
        inp.weights = Weights {
            rating: 4.0,
            tags: 0.0,
            distance: 0.0,
            price: 0.0,
            dislike: 0.0,
        };
        let ranked = recommend(&places, &inp);
        // Nearer first; among the 1 km places by name, then by id.
        assert_eq!(ids(&ranked), [3, 4, 5, 2, 1]);
    }

    #[test]
    fn hidden_places_are_never_recommended() {
        let mut hidden = with_tags(with_rating(place(1, "hidden", 0.1), 50), &["lãng mạn"]);
        hidden.hidden = true;
        let places = [
            hidden.clone(),
            place(2, "a", 1.0),
            place(3, "b", 2.0),
            place(4, "c", 3.0),
        ];
        let (liked, disliked) = (set(&["lãng mạn"]), set(&[]));
        let ranked = recommend(&places, &input(&liked, &disliked));
        assert!(!ids(&ranked).contains(&1));
        assert_eq!(ranked.len(), 3);
        assert!(recommend(&[hidden], &input(&liked, &disliked)).is_empty());
    }

    #[test]
    fn returns_at_most_ten() {
        let places: Vec<_> = (1..=15)
            .map(|i| place(i, &format!("p{i:02}"), 0.2 * i as f64))
            .collect();
        let (liked, disliked) = (set(&[]), set(&[]));
        let ranked = recommend(&places, &input(&liked, &disliked));
        assert_eq!(ranked.len(), MAX_RESULTS);
        // Same rating, tags and price: the nearest ten win.
        assert_eq!(ids(&ranked), (1..=10).collect::<Vec<u128>>());
    }

    #[test]
    fn empty_catalogue_returns_empty() {
        let (liked, disliked) = (set(&[]), set(&[]));
        assert!(recommend(&[], &input(&liked, &disliked)).is_empty());
    }
}
