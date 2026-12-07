//! Where a location is on the map, and what follows from it: sunrise and
//! sunset (worked out offline), and reading the answers of the optional
//! online lookups (OpenStreetMap addresses and hospitals, US weather). The
//! app itself makes the requests; this module only builds and reads them.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A latitude and longitude in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

impl LatLon {
    fn new(lat: f64, lon: f64) -> Option<Self> {
        ((-90.0..=90.0).contains(&lat)
            && (-180.0..=180.0).contains(&lon)
            && (lat, lon) != (0.0, 0.0))
            .then_some(LatLon { lat, lon })
    }

    /// Written the way people paste them: "45.5231, -122.6765".
    pub fn text(self) -> String {
        format!("{:.5}, {:.5}", self.lat, self.lon)
    }

    /// Kilometers between two points, along the ground.
    pub fn km_to(self, o: LatLon) -> f64 {
        let (a, b) = (self.lat.to_radians(), o.lat.to_radians());
        let dl = (o.lon - self.lon).to_radians();
        let h = ((b - a) / 2.0).sin().powi(2) + a.cos() * b.cos() * (dl / 2.0).sin().powi(2);
        2.0 * 6371.0 * h.sqrt().asin()
    }

    /// A link to the spot on OpenStreetMap.
    pub fn map_link(self) -> String {
        format!(
            "https://www.openstreetmap.org/?mlat={:.5}&mlon={:.5}#map=17/{:.5}/{:.5}",
            self.lat, self.lon, self.lat, self.lon
        )
    }
}

fn pair(a: &str, b: &str) -> Option<LatLon> {
    let num = |s: &str| {
        let s: String = s
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))
            .collect();
        s.parse::<f64>().ok()
    };
    LatLon::new(num(a)?, num(b)?)
}

/// Reads "45.5231, -122.6765" (or with a space instead of the comma).
pub fn parse_position(s: &str) -> Option<LatLon> {
    let s = s.trim();
    let (a, b) = s
        .split_once(',')
        .or_else(|| s.split_once(char::is_whitespace))?;
    let (a, b) = (a.trim(), b.trim());
    // Both halves must be plain numbers, so "12 Elm St" is not a position.
    let plain = |x: &str| {
        !x.is_empty()
            && x.chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))
    };
    (plain(a) && plain(b)).then(|| pair(a, b)).flatten()
}

/// Finds the position in a map link from Google Maps, OpenStreetMap, Apple
/// Maps, or a geo: link, without going online.
pub fn position_from_link(link: &str) -> Option<LatLon> {
    let l = link.trim();
    if let Some(rest) = l.strip_prefix("geo:") {
        let (a, b) = rest.split_once(',')?;
        return pair(a, b);
    }
    // OpenStreetMap: ?mlat=..&mlon=.. or #map=zoom/lat/lon
    let param = |name: &str| {
        l.split(['?', '&', '#'])
            .find_map(|p| p.strip_prefix(name).and_then(|v| v.strip_prefix('=')))
    };
    if let (Some(a), Some(b)) = (param("mlat"), param("mlon")) {
        return pair(a, b);
    }
    if let Some(m) = param("map") {
        let parts: Vec<&str> = m.split('/').collect();
        if parts.len() >= 3 {
            return pair(parts[1], parts[2]);
        }
    }
    // Google and Apple: ?q=lat,lon, ll=, query=, destination=, or /@lat,lon,zoom
    for name in ["q", "ll", "query", "destination", "daddr", "sll"] {
        if let Some(v) = param(name) {
            let v = v.replace("%2C", ",").replace("%2c", ",");
            if let Some(p) = v.split_once(',').and_then(|(a, b)| pair(a, b)) {
                return Some(p);
            }
        }
    }
    if let Some(i) = l.find("/@") {
        let rest = &l[i + 2..];
        let (a, b) = rest.split_once(',')?;
        return pair(a, b);
    }
    // Google's place data: !3d<lat>!4d<lon>
    if let (Some(i), Some(j)) = (l.find("!3d"), l.find("!4d")) {
        return pair(&l[i + 3..], &l[j + 3..]);
    }
    None
}

/// Sunrise and sunset in minutes after midnight UTC on `date` (YYYY-MM-DD),
/// using NOAA's simplified formulas (good to a minute or two). None when the
/// sun doesn't rise or doesn't set that day, or the date can't be read.
/// Sunset can be past 1440 or sunrise below 0 far from Greenwich; callers
/// turn them into local time.
pub fn sun_utc(date: &str, at: LatLon) -> Option<(f64, f64)> {
    use chrono::Datelike;
    let d = chrono::NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d").ok()?;
    let days = if d.leap_year() { 366.0 } else { 365.0 };
    let g = 2.0 * std::f64::consts::PI / days * (d.ordinal0() as f64);
    let eqtime = 229.18
        * (0.000075 + 0.001868 * g.cos()
            - 0.032077 * g.sin()
            - 0.014615 * (2.0 * g).cos()
            - 0.040849 * (2.0 * g).sin());
    let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos()
        + 0.000907 * (2.0 * g).sin()
        - 0.002697 * (3.0 * g).cos()
        + 0.00148 * (3.0 * g).sin();
    let lat = at.lat.to_radians();
    let cos_ha = 90.833_f64.to_radians().cos() / (lat.cos() * decl.cos()) - lat.tan() * decl.tan();
    if !(-1.0..=1.0).contains(&cos_ha) {
        return None;
    }
    let ha = cos_ha.acos().to_degrees();
    let rise = 720.0 - 4.0 * (at.lon + ha) - eqtime;
    let set = 720.0 - 4.0 * (at.lon - ha) - eqtime;
    Some((rise, set))
}

/// Minutes from UTC on `date` in the IANA time zone `zone` ("America/Los_Angeles"),
/// daylight saving included. Without a zone that the computer knows, a rough
/// guess from the longitude (one hour per 15 degrees).
pub fn utc_offset(date: &str, zone: &str, at: LatLon) -> i32 {
    let rough = ((at.lon / 15.0).round() * 60.0) as i32;
    if zone.trim().is_empty() {
        return rough;
    }
    let Ok(tz) = jiff::tz::TimeZone::get(zone.trim()) else {
        return rough;
    };
    let Ok(d) = date.trim().parse::<jiff::civil::Date>() else {
        return rough;
    };
    match d.at(12, 0, 0, 0).to_zoned_datetime(tz) {
        Ok(z) => z.offset().seconds() / 60,
        Err(_) => rough,
    }
}

// --- Online lookups (opt-in; the app makes the requests) ----------------------

/// A place an address lookup found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub label: String,
    pub position: LatLon,
}

/// Encodes text for a URL query or a form body.
pub fn url_encode(text: &str) -> String {
    text.trim()
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// OpenStreetMap's address search, for an address someone typed.
pub fn nominatim_url(address: &str) -> String {
    let q = url_encode(address);
    format!("https://nominatim.openstreetmap.org/search?q={q}&format=jsonv2&limit=5")
}

pub fn parse_nominatim(json: &str) -> Vec<Place> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let num = |v: &Value| match v {
        Value::String(s) => s.parse::<f64>().ok(),
        Value::Number(n) => n.as_f64(),
        _ => None,
    };
    items
        .iter()
        .filter_map(|it| {
            let position = LatLon::new(num(&it["lat"])?, num(&it["lon"])?)?;
            let label = it["display_name"].as_str()?.to_owned();
            Some(Place { label, position })
        })
        .collect()
}

/// A hospital near a location.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hospital {
    pub name: String,
    pub address: String,
    pub phone: String,
    pub km: f64,
    /// Whether OpenStreetMap says it has an emergency room; None if unknown.
    pub emergency: Option<bool>,
}

/// Public Overpass servers, tried in order: the main one is often busy.
pub const OVERPASS_URLS: [&str; 3] = [
    "https://overpass-api.de/api/interpreter",
    "https://overpass.private.coffee/api/interpreter",
    "https://overpass.kumi.systems/api/interpreter",
];

/// The Overpass query for hospitals within 30 km.
pub fn hospitals_query(at: LatLon) -> String {
    format!(
        "[out:json][timeout:15];nwr[\"amenity\"=\"hospital\"](around:30000,{:.5},{:.5});out center tags 40;",
        at.lat, at.lon
    )
}

/// Hospitals from an Overpass answer: those with an emergency room first,
/// then nearest first. At most six.
pub fn parse_hospitals(json: &str, from: LatLon) -> Vec<Hospital> {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(items) = v["elements"].as_array() else {
        return Vec::new();
    };
    let mut out: Vec<Hospital> = items
        .iter()
        .filter_map(|e| {
            let tags = &e["tags"];
            let name = tags["name"].as_str()?.trim().to_owned();
            if name.is_empty() {
                return None;
            }
            let (lat, lon) = match (e["lat"].as_f64(), e["lon"].as_f64()) {
                (Some(a), Some(b)) => (a, b),
                _ => (e["center"]["lat"].as_f64()?, e["center"]["lon"].as_f64()?),
            };
            let t = |k: &str| tags[k].as_str().unwrap_or("").trim().to_owned();
            let street = [t("addr:housenumber"), t("addr:street")]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let address = [street, t("addr:city")]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            let phone = [t("phone"), t("contact:phone")]
                .into_iter()
                .find(|s| !s.is_empty())
                .unwrap_or_default();
            let emergency = match t("emergency").as_str() {
                "yes" => Some(true),
                "no" => Some(false),
                _ => None,
            };
            Some(Hospital {
                name,
                address,
                phone,
                km: from.km_to(LatLon { lat, lon }),
                emergency,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        (a.emergency == Some(false))
            .cmp(&(b.emergency == Some(false)))
            .then(a.km.total_cmp(&b.km))
    });
    out.dedup_by(|a, b| a.name == b.name);
    out.truncate(6);
    out
}

/// The US National Weather Service's lookup for a point; its answer names
/// the forecast to fetch next. Outside the US it answers with an error.
pub fn nws_points_url(at: LatLon) -> String {
    format!("https://api.weather.gov/points/{:.4},{:.4}", at.lat, at.lon)
}

pub fn parse_nws_points(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    v["properties"]["forecast"].as_str().map(str::to_owned)
}

/// The day's forecast in call sheet form: "Chance Rain, high 48°F, low 39°F".
/// None when the forecast doesn't reach that date (it covers about a week).
pub fn parse_nws_forecast(json: &str, date: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    let periods = v["properties"]["periods"].as_array()?;
    let on_day = |p: &&Value| {
        p["startTime"]
            .as_str()
            .is_some_and(|s| s.starts_with(date.trim()))
    };
    let temp = |p: &Value| {
        Some(format!(
            "{}°{}",
            p["temperature"].as_i64()?,
            p["temperatureUnit"].as_str().unwrap_or("F")
        ))
    };
    let day = periods
        .iter()
        .filter(on_day)
        .find(|p| p["isDaytime"].as_bool() == Some(true));
    let night = periods
        .iter()
        .filter(on_day)
        .find(|p| p["isDaytime"].as_bool() == Some(false));
    let main = day.or(night)?;
    let mut s = main["shortForecast"].as_str().unwrap_or("").to_owned();
    if let Some(h) = day.and_then(temp) {
        s.push_str(&format!(", high {h}"));
    }
    if let Some(l) = night.and_then(temp) {
        s.push_str(&format!(", low {l}"));
    }
    Some(s.trim_start_matches(", ").to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_positions_and_links() {
        let p = parse_position("45.5231, -122.6765").unwrap();
        assert!((p.lat - 45.5231).abs() < 1e-9 && (p.lon + 122.6765).abs() < 1e-9);
        assert_eq!(parse_position("45.5 -122.6").map(|p| p.lat), Some(45.5));
        assert_eq!(parse_position("12 Elm St, Portland"), None);
        assert_eq!(parse_position("95, 10"), None);
        let at = |l: &str| position_from_link(l).map(|p| (p.lat, p.lon));
        assert_eq!(
            at("https://www.google.com/maps/place/Diner/@45.52,-122.68,17z/data=x"),
            Some((45.52, -122.68))
        );
        assert_eq!(
            at("https://maps.google.com/?q=45.52,-122.68"),
            Some((45.52, -122.68))
        );
        assert_eq!(
            at("https://www.openstreetmap.org/?mlat=45.52&mlon=-122.68#map=17/45.52/-122.68"),
            Some((45.52, -122.68))
        );
        assert_eq!(
            at("https://www.openstreetmap.org/#map=15/51.5/-0.12"),
            Some((51.5, -0.12))
        );
        assert_eq!(
            at("https://maps.apple.com/?ll=45.52,-122.68&q=Diner"),
            Some((45.52, -122.68))
        );
        assert_eq!(at("geo:45.52,-122.68"), Some((45.52, -122.68)));
        assert_eq!(at("https://maps.app.goo.gl/abc123"), None);
        let back = position_from_link(
            &LatLon {
                lat: 45.52,
                lon: -122.68,
            }
            .map_link(),
        )
        .unwrap();
        assert!((back.lat - 45.52).abs() < 1e-9);
    }

    #[test]
    fn works_out_sunrise_and_sunset() {
        // New York on the longest day: sunrise 5:25 AM, sunset 8:31 PM daylight time.
        let ny = LatLon {
            lat: 40.7128,
            lon: -74.006,
        };
        let (rise, set) = sun_utc("2024-06-21", ny).unwrap();
        let off = utc_offset("2024-06-21", "America/New_York", ny) as f64;
        assert_eq!(off, -240.0);
        assert!(
            ((rise + off) - (5.0 * 60.0 + 25.0)).abs() <= 2.0,
            "{}",
            rise + off
        );
        assert!(
            ((set + off) - (20.0 * 60.0 + 31.0)).abs() <= 2.0,
            "{}",
            set + off
        );
        // Portland in January (standard time): about 7:51 AM and 4:42 PM.
        let pdx = LatLon {
            lat: 45.5231,
            lon: -122.6765,
        };
        let (rise, set) = sun_utc("2027-01-04", pdx).unwrap();
        let off = utc_offset("2027-01-04", "America/Los_Angeles", pdx) as f64;
        assert_eq!(off, -480.0);
        assert!(
            ((rise + off) - (7.0 * 60.0 + 51.0)).abs() <= 3.0,
            "{}",
            rise + off
        );
        assert!(
            ((set + off) - (16.0 * 60.0 + 42.0)).abs() <= 3.0,
            "{}",
            set + off
        );
        // No zone: a guess from the longitude.
        assert_eq!(utc_offset("2027-01-04", "", pdx), -480);
        // Midnight sun.
        assert_eq!(
            sun_utc(
                "2024-06-21",
                LatLon {
                    lat: 78.2,
                    lon: 15.6
                }
            ),
            None
        );
        assert_eq!(sun_utc("not a date", pdx), None);
    }

    #[test]
    fn reads_lookup_answers() {
        assert_eq!(
            nominatim_url("12 Elm St, Portland"),
            "https://nominatim.openstreetmap.org/search?q=12+Elm+St%2C+Portland&format=jsonv2&limit=5"
        );
        let places = parse_nominatim(
            r#"[{"display_name":"12, Elm Street, Portland, Oregon","lat":"45.52","lon":"-122.68"},{"display_name":"bad"}]"#,
        );
        assert_eq!(places.len(), 1);
        assert_eq!(
            places[0].position,
            LatLon {
                lat: 45.52,
                lon: -122.68
            }
        );
        assert!(parse_nominatim("not json").is_empty());

        let from = LatLon {
            lat: 45.52,
            lon: -122.68,
        };
        let h = parse_hospitals(
            r#"{"elements":[
                {"type":"node","lat":45.53,"lon":-122.68,"tags":{"name":"Clinic Hospital","emergency":"no"}},
                {"type":"way","center":{"lat":45.60,"lon":-122.68},"tags":{"name":"St. Mary's","emergency":"yes","addr:housenumber":"100","addr:street":"Main St","addr:city":"Portland","phone":"555-0100"}},
                {"type":"node","lat":45.55,"lon":-122.68,"tags":{"name":"General"}},
                {"type":"node","lat":45.55,"lon":-122.68,"tags":{}}
            ]}"#,
            from,
        );
        let names: Vec<_> = h.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["General", "St. Mary's", "Clinic Hospital"]);
        assert_eq!(h[1].address, "100 Main St, Portland");
        assert_eq!(h[1].phone, "555-0100");
        assert!((h[1].km - 8.9).abs() < 0.1, "{}", h[1].km);
        assert!(hospitals_query(from).contains("around:30000,45.52000,-122.68000"));

        assert_eq!(
            parse_nws_points(r#"{"properties":{"forecast":"https://api.weather.gov/gridpoints/PQR/112,103/forecast"}}"#).as_deref(),
            Some("https://api.weather.gov/gridpoints/PQR/112,103/forecast")
        );
        let f = r#"{"properties":{"periods":[
            {"startTime":"2027-01-04T06:00:00-08:00","isDaytime":true,"temperature":48,"temperatureUnit":"F","shortForecast":"Chance Rain"},
            {"startTime":"2027-01-04T18:00:00-08:00","isDaytime":false,"temperature":39,"temperatureUnit":"F","shortForecast":"Rain"},
            {"startTime":"2027-01-05T06:00:00-08:00","isDaytime":true,"temperature":50,"temperatureUnit":"F","shortForecast":"Sunny"}
        ]}}"#;
        assert_eq!(
            parse_nws_forecast(f, "2027-01-04").as_deref(),
            Some("Chance Rain, high 48°F, low 39°F")
        );
        assert_eq!(
            parse_nws_forecast(f, "2027-01-05").as_deref(),
            Some("Sunny, high 50°F")
        );
        assert_eq!(parse_nws_forecast(f, "2027-01-09"), None);
    }
}
