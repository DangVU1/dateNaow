//! Coordinates inside the Saigon bounding box (P39), great-circle distance
//! and the midpoint used as the recommendation origin (P34).

use std::fmt;

/// Mean Earth radius in kilometres (IUGG).
pub const EARTH_RADIUS_KM: f64 = 6371.0088;
/// Latitude bounds of the box around TP.HCM (P39).
pub const MIN_LAT: f64 = 10.3;
pub const MAX_LAT: f64 = 11.2;
/// Longitude bounds of the box around TP.HCM (P39).
pub const MIN_LNG: f64 = 106.3;
pub const MAX_LNG: f64 = 107.1;

/// A point inside the Saigon box: both values finite and within bounds.
///
/// `Debug` is written by hand and hides the coordinates, because a user's
/// location must never reach the logs.
#[derive(Clone, Copy, PartialEq)]
pub struct GeoPoint {
    pub lat: f64,
    pub lng: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GeoError {
    #[error("latitude is not a number inside the Saigon box")]
    LatOutOfRange,
    #[error("longitude is not a number inside the Saigon box")]
    LngOutOfRange,
}

/// `true` when `lat` is finite and inside the box.
pub fn valid_lat(lat: f64) -> bool {
    lat.is_finite() && (MIN_LAT..=MAX_LAT).contains(&lat)
}

/// `true` when `lng` is finite and inside the box.
pub fn valid_lng(lng: f64) -> bool {
    lng.is_finite() && (MIN_LNG..=MAX_LNG).contains(&lng)
}

impl GeoPoint {
    /// Checks the latitude first, then the longitude.
    pub fn new(lat: f64, lng: f64) -> Result<Self, GeoError> {
        if !valid_lat(lat) {
            return Err(GeoError::LatOutOfRange);
        }
        if !valid_lng(lng) {
            return Err(GeoError::LngOutOfRange);
        }
        Ok(Self { lat, lng })
    }

    /// Rounded to two decimals (about 1.1 km), the precision locations are
    /// stored at (P33).
    pub fn rounded_2dp(self) -> GeoPoint {
        GeoPoint {
            lat: (self.lat * 100.0).round() / 100.0,
            lng: (self.lng * 100.0).round() / 100.0,
        }
    }
}

impl fmt::Debug for GeoPoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GeoPoint(..)")
    }
}

/// Great-circle distance in kilometres (haversine formula).
pub fn haversine_km(a: GeoPoint, b: GeoPoint) -> f64 {
    let (lat1, lat2) = (a.lat.to_radians(), b.lat.to_radians());
    let half_dlat = (lat2 - lat1) / 2.0;
    let half_dlng = (b.lng - a.lng).to_radians() / 2.0;
    let h = half_dlat.sin().powi(2) + lat1.cos() * lat2.cos() * half_dlng.sin().powi(2);
    // Rounding can push `h` a hair above 1 for antipodal points.
    2.0 * EARTH_RADIUS_KM * h.sqrt().min(1.0).asin()
}

/// Arithmetic mean of the points; `None` for an empty slice. Accurate
/// enough inside one city (P34).
pub fn midpoint(points: &[GeoPoint]) -> Option<GeoPoint> {
    if points.is_empty() {
        return None;
    }
    // Exact for any realistic count (two or three points).
    let n = points.len() as f64;
    let lat = points.iter().map(|p| p.lat).sum::<f64>() / n;
    let lng = points.iter().map(|p| p.lng).sum::<f64>() / n;
    Some(GeoPoint { lat, lng })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(lat: f64, lng: f64) -> GeoPoint {
        GeoPoint::new(lat, lng).expect("point inside the Saigon box")
    }

    /// Chợ Bến Thành (main entrance) and Nhà thờ Đức Bà, real coordinates.
    const BEN_THANH: (f64, f64) = (10.7725, 106.6980);
    const NOTRE_DAME: (f64, f64) = (10.7798, 106.6990);

    #[test]
    fn haversine_ben_thanh_to_notre_dame_is_about_0_8_km() {
        // The plan said "about 1.2 km"; the straight-line distance between
        // the real coordinates is 0.819 km (1.2 km is closer to the walking
        // route), so the expectation follows the coordinates.
        let d = haversine_km(
            point(BEN_THANH.0, BEN_THANH.1),
            point(NOTRE_DAME.0, NOTRE_DAME.1),
        );
        assert!((d - 0.82).abs() <= 0.1, "distance was {d}");
        // Symmetric.
        let back = haversine_km(
            point(NOTRE_DAME.0, NOTRE_DAME.1),
            point(BEN_THANH.0, BEN_THANH.1),
        );
        assert!((d - back).abs() < 1e-12);
    }

    #[test]
    fn haversine_matches_arc_length_along_a_meridian() {
        // 0.9° of latitude on the same meridian = R × 0.9 × π / 180.
        let d = haversine_km(point(MIN_LAT, 106.5), point(MAX_LAT, 106.5));
        let expected = EARTH_RADIUS_KM * 0.9_f64.to_radians();
        assert!((d - expected).abs() < 1e-6, "{d} vs {expected}");
    }

    #[test]
    fn haversine_is_zero_for_same_point() {
        let p = point(BEN_THANH.0, BEN_THANH.1);
        assert_eq!(haversine_km(p, p), 0.0);
    }

    #[test]
    fn rejects_points_outside_saigon_box_and_nan() {
        assert_eq!(GeoPoint::new(10.29, 106.7), Err(GeoError::LatOutOfRange));
        assert_eq!(GeoPoint::new(11.21, 106.7), Err(GeoError::LatOutOfRange));
        assert_eq!(GeoPoint::new(10.8, 106.29), Err(GeoError::LngOutOfRange));
        assert_eq!(GeoPoint::new(10.8, 107.11), Err(GeoError::LngOutOfRange));
        assert_eq!(GeoPoint::new(f64::NAN, 106.7), Err(GeoError::LatOutOfRange));
        assert_eq!(GeoPoint::new(10.8, f64::NAN), Err(GeoError::LngOutOfRange));
        assert_eq!(
            GeoPoint::new(f64::INFINITY, 106.7),
            Err(GeoError::LatOutOfRange)
        );
        assert_eq!(
            GeoPoint::new(10.8, f64::NEG_INFINITY),
            Err(GeoError::LngOutOfRange)
        );
        // Hà Nội.
        assert!(GeoPoint::new(21.0285, 105.8542).is_err());
        // The bounds themselves are inside.
        assert!(GeoPoint::new(MIN_LAT, MIN_LNG).is_ok());
        assert!(GeoPoint::new(MAX_LAT, MAX_LNG).is_ok());
    }

    #[test]
    fn rounds_to_two_decimals() {
        let rounded = point(10.77249, 106.69851).rounded_2dp();
        assert!((rounded.lat - 10.77).abs() < 1e-12, "{}", rounded.lat);
        assert!((rounded.lng - 106.70).abs() < 1e-12, "{}", rounded.lng);
        let down = point(10.8049, 106.6012).rounded_2dp();
        assert!((down.lat - 10.80).abs() < 1e-12, "{}", down.lat);
        assert!((down.lng - 106.60).abs() < 1e-12, "{}", down.lng);
    }

    #[test]
    fn midpoint_of_two_points_is_their_average() {
        let m = midpoint(&[point(10.70, 106.60), point(10.80, 106.70)]).expect("midpoint");
        assert!((m.lat - 10.75).abs() < 1e-12);
        assert!((m.lng - 106.65).abs() < 1e-12);
        let single = point(10.7725, 106.6980);
        assert_eq!(midpoint(&[single]), Some(single));
        assert_eq!(midpoint(&[]), None);
    }

    #[test]
    fn debug_hides_coordinates() {
        let debug = format!("{:?}", point(10.7725, 106.6980));
        assert!(!debug.contains("10.77"), "{debug}");
        assert!(!debug.contains("106.69"), "{debug}");
    }
}
