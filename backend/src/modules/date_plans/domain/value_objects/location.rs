//! A person's latest location for one plan (P33): either from the browser
//! (rounded to two decimals, about 1.1 km) or the centre of a chosen area.

use uuid::Uuid;

use crate::modules::date_plans::domain::value_objects::areas::Areas;
use crate::modules::places::domain::GeoPoint;

code_enum! {
    /// Where a stored location came from.
    pub enum LocationSource / ParseLocationSourceError ("location source") {
        /// "Dùng vị trí hiện tại".
        Gps => "gps",
        /// "Chọn quận": the area centre of plan 3 Appendix A.
        Area => "area",
    }
}

/// A location as it is stored. [`PlanLocation::gps`] rounds GPS points;
/// `from_stored` (repository read path only) takes a row as it is, and the
/// repository rounds GPS points again before writing, so an unrounded point
/// can never be stored (P33).
///
/// `Debug` never prints coordinates (`GeoPoint` hides them).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanLocation {
    point: GeoPoint,
    source: LocationSource,
}

impl PlanLocation {
    /// A browser location, rounded to two decimals (P33).
    pub fn gps(point: GeoPoint) -> Self {
        Self {
            point: point.rounded_2dp(),
            source: LocationSource::Gps,
        }
    }

    /// The centre of a known area; `None` for a name outside the list.
    pub fn area(name: &str) -> Option<Self> {
        Areas::centre(name).map(|point| Self {
            point,
            source: LocationSource::Area,
        })
    }

    /// A row read back from storage, taken as stored. Only for the
    /// repository's read path: use `gps` or `area` for new locations.
    pub fn from_stored(point: GeoPoint, source: LocationSource) -> Self {
        Self { point, source }
    }

    pub fn point(&self) -> GeoPoint {
        self.point
    }

    pub fn source(&self) -> LocationSource {
        self.source
    }
}

/// Whose location it is. Only ever used inside the server: no API returns
/// the partner's location (P33).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UserLocation {
    pub user_id: Uuid,
    pub location: PlanLocation,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gps_locations_are_rounded_to_two_decimals() {
        let raw = GeoPoint::new(10.77249, 106.69851).expect("inside");
        let location = PlanLocation::gps(raw);
        assert_eq!(location.source(), LocationSource::Gps);
        assert!((location.point().lat - 10.77).abs() < 1e-12);
        assert!((location.point().lng - 106.70).abs() < 1e-12);
    }

    #[test]
    fn area_locations_use_the_area_centre() {
        let location = PlanLocation::area("Quận 3").expect("known area");
        assert_eq!(location.source(), LocationSource::Area);
        assert_eq!(Some(location.point()), Areas::centre("Quận 3"));
        assert_eq!(PlanLocation::area("Hà Nội"), None);
    }

    #[test]
    fn source_codes_round_trip() {
        for source in LocationSource::ALL {
            assert_eq!(source.as_str().parse::<LocationSource>(), Ok(*source));
        }
    }

    #[test]
    fn debug_hides_coordinates() {
        let location = PlanLocation::gps(GeoPoint::new(10.7725, 106.6980).expect("inside"));
        let debug = format!("{location:?}");
        assert!(!debug.contains("10.77"), "{debug}");
        assert!(!debug.contains("106."), "{debug}");
    }
}
