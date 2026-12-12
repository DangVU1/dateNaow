//! The fixed list of areas with their approximate centres (plan 3
//! Appendix A, P33, P39): the "Chọn quận" fallback location, the partner's
//! area of a surprise plan and the usual district names of places.
//!
//! TP.HCM abolished its districts on 2025-07-01, but people still name
//! places by the old districts, so the app uses them as area names. The
//! centres were checked on 2026-12-02 against the centres of the bounding
//! boxes of the former districts in OpenStreetMap (`boundary=historic`,
//! `end_date=2025-06-30`): every centre is within about 1 km of it, and
//! Quận 8 and Bình Tân were moved to it. Thủ Đức and Nhà Bè use the centre
//! of their populated part instead, because their bounding-box centres fall
//! in sparsely settled land (`docs/DECISIONS.md` #42). They only feed the
//! recommendation midpoint.

use std::fmt;

use crate::modules::places::domain::GeoPoint;

/// One area and its approximate centre.
///
/// `Debug` is written by hand and hides the name: a person's area is never
/// logged (P43).
#[derive(Clone, Copy, PartialEq)]
pub struct Area {
    name: &'static str,
    centre: GeoPoint,
}

impl Area {
    const fn new(name: &'static str, lat: f64, lng: f64) -> Self {
        Self {
            name,
            centre: GeoPoint { lat, lng },
        }
    }

    /// The name shown and stored, e.g. `Quận 3`.
    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn centre(&self) -> GeoPoint {
        self.centre
    }
}

impl fmt::Debug for Area {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Area(..)")
    }
}

/// The list itself.
pub struct Areas;

impl Areas {
    /// In the order of the "Chọn quận" list.
    pub const ALL: [Area; 18] = [
        Area::new("Quận 1", 10.776, 106.700),
        Area::new("Quận 3", 10.784, 106.684),
        Area::new("Quận 4", 10.759, 106.704),
        Area::new("Quận 5", 10.756, 106.667),
        Area::new("Quận 6", 10.748, 106.635),
        Area::new("Quận 7", 10.734, 106.722),
        Area::new("Quận 8", 10.721, 106.644),
        Area::new("Quận 10", 10.773, 106.668),
        Area::new("Quận 11", 10.763, 106.650),
        Area::new("Quận 12", 10.867, 106.654),
        Area::new("Bình Thạnh", 10.810, 106.709),
        Area::new("Phú Nhuận", 10.800, 106.680),
        Area::new("Gò Vấp", 10.839, 106.665),
        Area::new("Tân Bình", 10.802, 106.652),
        Area::new("Tân Phú", 10.791, 106.628),
        Area::new("Bình Tân", 10.770, 106.592),
        Area::new("Thủ Đức", 10.850, 106.770),
        Area::new("Nhà Bè", 10.695, 106.740),
    ];

    /// The area with exactly this name.
    pub fn find(name: &str) -> Option<Area> {
        Self::ALL.iter().copied().find(|area| area.name == name)
    }

    /// The centre of the area with exactly this name.
    pub fn centre(name: &str) -> Option<GeoPoint> {
        Self::find(name).map(|area| area.centre)
    }

    /// Every name, in list order.
    pub fn names() -> impl Iterator<Item = &'static str> {
        Self::ALL.iter().map(|area| area.name)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::modules::places::domain::{MAX_AREA_CHARS, haversine_km};

    #[test]
    fn every_area_centre_is_inside_the_saigon_box() {
        for area in Areas::ALL {
            let centre = area.centre();
            assert_eq!(
                GeoPoint::new(centre.lat, centre.lng).ok(),
                Some(centre),
                "{}",
                area.name()
            );
        }
    }

    #[test]
    fn names_are_unique_and_fit_the_area_column() {
        let names: BTreeSet<&str> = Areas::names().collect();
        assert_eq!(names.len(), Areas::ALL.len());
        for name in names {
            let chars = name.chars().count();
            assert!((1..=MAX_AREA_CHARS).contains(&chars), "{name}");
            assert_eq!(name, name.trim());
        }
    }

    #[test]
    fn centres_are_distinct_places_inside_the_city() {
        // No two areas share a centre (a copy-paste slip would), and every
        // centre is within 25 km of Quận 1.
        let q1 = Areas::centre("Quận 1").expect("Quận 1");
        for (i, a) in Areas::ALL.iter().enumerate() {
            assert!(haversine_km(q1, a.centre()) < 25.0, "{}", a.name());
            for b in &Areas::ALL[i + 1..] {
                assert!(
                    haversine_km(a.centre(), b.centre()) > 1.0,
                    "{} / {}",
                    a.name(),
                    b.name()
                );
            }
        }
    }

    #[test]
    fn lookup_is_exact() {
        let q3 = Areas::find("Quận 3").expect("known");
        assert_eq!(q3.name(), "Quận 3");
        assert_eq!(Areas::centre("Quận 3"), Some(q3.centre()));
        for unknown in ["quận 3", "Quận  3", " Quận 3", "Quận 2", "Hà Nội", ""] {
            assert_eq!(Areas::find(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn debug_hides_the_name() {
        let debug = format!("{:?}", Areas::find("Gò Vấp").expect("known"));
        assert_eq!(debug, "Area(..)");
    }
}
