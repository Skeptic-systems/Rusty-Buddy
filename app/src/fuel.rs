//! Fuel prices around the user's place, for the "Fuel" app on the display.
//!
//! Prices: Tankerkönig, which passes on the official prices of the German
//! Markttransparenzstelle für Kraftstoffe (MTS-K, CC BY 4.0). Every user needs a
//! free personal API key from Tankerkönig. The app asks once (all fuels) every five
//! minutes, never on round times, as Tankerkönig asks of home displays.
//!
//! Addresses: Photon (komoot, OpenStreetMap data), which is made for search-as-you-type.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};
use serde_json::Value;

const LIST_URL: &str = "https://creativecommons.tankerkoenig.de/json/list.php";
/// Where people get their free API key.
pub const KEY_URL: &str = "https://onboarding.tankerkoenig.de/";
/// Shown wherever the prices are: the licence asks for the source.
pub const SOURCE: &str = "MTS-K via Tankerkönig (CC BY 4.0)";
const PLACES_URL: &str = "https://photon.komoot.io/api/";
/// Germany, roughly: MTS-K only covers German stations.
const DE_BBOX: &str = "5.8,47.2,15.1,55.1";

/// Most stations the display gets: about three screens of rows.
pub const MAX_STATIONS: usize = 10;
/// History sent to the display: 24 hours in half-hour steps.
pub const HISTORY_SLOTS: usize = 48;
pub const HISTORY_STEP: i64 = 1800;
/// History kept on disk.
const HISTORY_KEEP: i64 = 48 * 3600;

// ------------------------------------------------------------- addresses --

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// "Hauptstraße 10, 81249 München": what the settings show and save.
    pub label: String,
    /// Street line and town line for the suggestion list.
    pub main: String,
    pub sub: String,
    pub lat: f64,
    pub lng: f64,
}

/// Address suggestions for what the user typed so far (German places only).
pub fn search_places(http: &ureq::Agent, query: &str, lang: &str) -> anyhow::Result<Vec<Place>> {
    let mut resp = http
        .get(PLACES_URL)
        .query("q", query)
        .query("lang", lang)
        .query("limit", "8")
        .query("bbox", DE_BBOX)
        .call()?;
    if !resp.status().is_success() {
        anyhow::bail!("address search answered {}", resp.status());
    }
    let v: Value = resp.body_mut().read_json()?;
    Ok(parse_places(&v))
}

fn parse_places(v: &Value) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    for f in v["features"].as_array().into_iter().flatten() {
        let p = &f["properties"];
        if p["countrycode"].as_str().is_some_and(|c| c != "DE") {
            continue;
        }
        let (Some(lng), Some(lat)) = (f["geometry"]["coordinates"][0].as_f64(), f["geometry"]["coordinates"][1].as_f64())
        else {
            continue;
        };
        let s = |k: &str| p[k].as_str().unwrap_or("").trim().to_string();
        let (name, street, number, postcode) = (s("name"), s("street"), s("housenumber"), s("postcode"));
        let town = [s("city"), s("town"), s("village"), s("district"), s("county")]
            .into_iter()
            .find(|t| !t.is_empty())
            .unwrap_or_default();
        let main = match (street.is_empty(), number.is_empty()) {
            (false, false) => format!("{street} {number}"),
            (false, true) => street.clone(),
            _ if !name.is_empty() => name.clone(),
            _ => town.clone(),
        };
        if main.is_empty() {
            continue;
        }
        let sub = [postcode, if main == town { String::new() } else { town }]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let label = if sub.is_empty() { main.clone() } else { format!("{main}, {sub}") };
        if out.iter().any(|o| o.label == label) {
            continue;
        }
        out.push(Place { label, main, sub, lat, lng });
    }
    out
}

// -------------------------------------------------------------- stations --

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Station {
    pub id: String,
    /// Short name for the display: the brand ("ARAL", "Shell", "JET") or the station's own name.
    pub short: String,
    pub street: String,
    pub dist_km: f64,
    pub open: bool,
    pub diesel: Option<f64>,
    pub e5: Option<f64>,
    pub e10: Option<f64>,
    #[serde(default)]
    pub lat: f64,
    #[serde(default)]
    pub lng: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FuelError {
    /// Too many requests from this IP for now; try again later.
    Busy,
    /// No API key entered yet, or not in Tankerkönig's format.
    NoKey,
    /// Tankerkönig does not know the key (its own message).
    BadKey(String),
    Other(String),
}

impl std::error::Error for FuelError {}

impl std::fmt::Display for FuelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FuelError::Busy => f.write_str("price service busy"),
            FuelError::NoKey => f.write_str("no API key"),
            FuelError::BadKey(e) => f.write_str(e),
            FuelError::Other(e) => f.write_str(e),
        }
    }
}

/// Tankerkönig keys look like a UUID: 8-4-4-4-12 hex digits.
pub fn valid_key(key: &str) -> bool {
    let key = key.trim();
    key.len() == 36
        && key.char_indices().all(|(i, c)| if matches!(i, 8 | 13 | 18 | 23) { c == '-' } else { c.is_ascii_hexdigit() })
}

/// Every station within `radius_km` with its current diesel, E5 and E10 prices,
/// nearest first. A missing or malformed key is not sent at all.
pub fn stations(http: &ureq::Agent, key: &str, lat: f64, lng: f64, radius_km: f64) -> Result<Vec<Station>, FuelError> {
    let key = key.trim();
    if !valid_key(key) {
        return Err(FuelError::NoKey);
    }
    let resp = http
        .get(LIST_URL)
        .query("lat", format!("{lat:.5}"))
        .query("lng", format!("{lng:.5}"))
        .query("rad", format!("{:.1}", radius_km.clamp(1.0, 25.0)))
        .query("sort", "dist")
        .query("type", "all")
        .query("apikey", key)
        .call();
    let mut resp = resp.map_err(|e| FuelError::Other(format!("offline ({e})")))?;
    match resp.status().as_u16() {
        200..=299 => {}
        429 | 503 => return Err(FuelError::Busy),
        code => return Err(FuelError::Other(format!("price service answered {code}"))),
    }
    let v: Value = resp.body_mut().read_json().map_err(|e| FuelError::Other(format!("bad answer ({e})")))?;
    parse_stations(&v)
}

/// Tankerkönig's `list.php` answer. Errors come with status 200 and `"ok": false`.
fn parse_stations(v: &Value) -> Result<Vec<Station>, FuelError> {
    if v["ok"].as_bool() != Some(true) {
        let msg = v["message"].as_str().unwrap_or("bad answer").trim().to_string();
        let lower = msg.to_lowercase();
        return Err(if lower.contains("key") { FuelError::BadKey(msg) } else { FuelError::Other(msg) });
    }
    // Prices come in euros; a fuel the station does not sell is `false` or `null`.
    let price = |p: &Value| p.as_f64().filter(|p| *p > 0.3 && *p < 9.0);
    let mut out: Vec<Station> = Vec::new();
    for s in v["stations"].as_array().into_iter().flatten() {
        let Some(id) = s["id"].as_str() else { continue };
        if out.iter().any(|x| x.id == id) {
            continue;
        }
        let street = s["street"].as_str().unwrap_or("").trim();
        let number = s["houseNumber"].as_str().unwrap_or("").trim();
        let street = if number.is_empty() || street.ends_with(number) { street.to_string() } else { format!("{street} {number}") };
        out.push(Station {
            id: id.to_string(),
            short: short_name(
                s["brand"].as_str().unwrap_or(""),
                s["name"].as_str().unwrap_or(""),
                s["place"].as_str().unwrap_or(""),
            ),
            street: street_line(&street),
            dist_km: s["dist"].as_f64().unwrap_or(0.0),
            open: s["isOpen"].as_bool().unwrap_or(false),
            diesel: price(&s["diesel"]),
            e5: price(&s["e5"]),
            e10: price(&s["e10"]),
            lat: s["lat"].as_f64().unwrap_or(0.0),
            lng: s["lng"].as_f64().unwrap_or(0.0),
        });
    }
    out.sort_by(|a, b| a.dist_km.total_cmp(&b.dist_km));
    Ok(out)
}

/// "Aral", "Shell", "Total", or the station's own name for independents
/// ("BayWa", "ELO"); "Freie Tankstelle" when that name is only a place.
pub fn short_name(brand: &str, name: &str, city: &str) -> String {
    let brand = brand.trim();
    let independent = brand.is_empty() || brand.eq_ignore_ascii_case("freie tankstelle") || brand == "-";
    let pick = if independent { name.trim() } else { brand };
    let lower = pick.to_lowercase();
    let known = [
        ("totalenergies", "Total"),
        ("raiffeisen", "Raiffeisen"),
        ("agip", "Eni"),
        ("eni", "Eni"),
        ("star", "star"),
        ("orlen", "ORLEN"),
        ("westfalen", "Westfalen"),
        ("hem", "HEM"),
        ("avia", "AVIA"),
        ("bft", "bft"),
        ("globus", "Globus"),
        ("v-markt", "V-Markt"),
        ("baywa", "BayWa"),
    ];
    for (prefix, short) in known {
        if lower.starts_with(prefix) {
            return short.to_string();
        }
    }
    if !independent {
        return truncate_chars(pick, 16);
    }
    // Independents: drop the town, "Tankstelle", company forms and "SB".
    let city = city.trim().to_lowercase();
    let noise = ["tankstelle", "gmbh", "kg", "co.", "&", "e.k.", "sb", "-", "station"];
    let words: Vec<&str> = pick
        .split_whitespace()
        .filter(|w| {
            let w = w.to_lowercase();
            !noise.contains(&w.as_str()) && (city.is_empty() || w != city)
        })
        .collect();
    let looks_like_street = words.iter().any(|w| w.chars().any(|c| c.is_ascii_digit()))
        || words.iter().any(|w| {
            let w = w.to_lowercase();
            w.ends_with("str.") || w.ends_with("straße") || w.ends_with("strasse")
        });
    if words.is_empty() || looks_like_street {
        return "Freie Tankstelle".into();
    }
    // Only shouted names get tidied ("ELO Erlangen" keeps its "ELO").
    let joined = words.join(" ");
    let name = if pick.chars().any(|c| c.is_lowercase()) { joined } else { tidy_caps(&joined) };
    truncate_chars(&name, 16)
}

/// "GEBBERTSTR. 86" -> "Gebbertstr. 86"; mixed case stays as it is.
fn tidy_caps(s: &str) -> String {
    if s.chars().any(|c| c.is_lowercase()) {
        return s.to_string();
    }
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "Holzmarktstraße 12" -> "Holzmarktstr. 12"
fn street_line(street: &str) -> String {
    let words: Vec<String> = tidy_caps(street.trim())
        .split_whitespace()
        .map(|w| {
            for (long, short) in [("straße", "str."), ("Straße", "Str."), ("strasse", "str."), ("Strasse", "Str.")] {
                if let Some(stem) = w.strip_suffix(long) {
                    return format!("{stem}{short}");
                }
            }
            w.to_string()
        })
        .collect();
    truncate_chars(&words.join(" "), 24)
}

fn truncate_chars(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n - 1).collect::<String>() + "." }
}

/// Which stations make it onto the display: open ones with prices first, the
/// cheapest by the worse of their two ranks (a station cheap for both fuels beats
/// one that is cheap for one and dear for the other), nearer ones on ties.
/// The result is sorted by distance; the display sorts by price itself.
pub fn pick(stations: &[Station], petrol: fn(&Station) -> Option<f64>) -> Vec<Station> {
    let diesel_rank = ranks(stations, |s| s.diesel);
    let petrol_rank = ranks(stations, petrol);
    let mut scored: Vec<(bool, usize, usize, f64, usize)> = stations
        .iter()
        .enumerate()
        .filter(|(_, s)| s.diesel.is_some() || petrol(s).is_some())
        .map(|(i, s)| {
            let (a, b) = (diesel_rank[i], petrol_rank[i]);
            (!s.open, a.max(b), a.min(b), s.dist_km, i)
        })
        .collect();
    scored.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)).then(x.3.total_cmp(&y.3)));
    let mut out: Vec<Station> = scored.into_iter().take(MAX_STATIONS).map(|t| stations[t.4].clone()).collect();
    out.sort_by(|a, b| a.dist_km.total_cmp(&b.dist_km));
    out
}

/// Each station's place in the price order of the open stations (0 = cheapest);
/// stations without that fuel come last.
fn ranks(stations: &[Station], f: fn(&Station) -> Option<f64>) -> Vec<usize> {
    let mut prices: Vec<f64> = stations.iter().filter(|s| s.open).filter_map(f).collect();
    prices.sort_by(f64::total_cmp);
    stations.iter().map(|s| f(s).map_or(usize::MAX / 2, |p| prices.partition_point(|x| *x < p))).collect()
}

/// Euros to the display's integer tenths of a cent (1.789 -> 1789).
pub fn milli(p: Option<f64>) -> i64 {
    p.map(|p| (p * 1000.0).round() as i64).unwrap_or(0)
}

// --------------------------------------------------------------- history --

/// Cheapest open price around, per reading; kept for two days so the display can
/// draw how prices moved over the last 24 hours (they change many times a day).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct History {
    /// Where the readings were taken; a new place starts a new history.
    pub place: String,
    pub points: VecDeque<Point>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub at: i64,
    pub diesel: Option<f64>,
    pub e5: Option<f64>,
    pub e10: Option<f64>,
}

impl History {
    fn path() -> std::path::PathBuf {
        crate::paths::data_dir().join("fuel-history.json")
    }

    pub fn load() -> Self {
        std::fs::read(Self::path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(bytes) = serde_json::to_vec(self) {
            let _ = crate::paths::write_atomic(&Self::path(), &bytes);
        }
    }

    /// Adds a reading (the cheapest open price of each fuel) and forgets old ones.
    pub fn record(&mut self, place: &str, at: i64, stations: &[Station]) {
        if self.place != place {
            self.place = place.to_string();
            self.points.clear();
        }
        let cheapest = |f: fn(&Station) -> Option<f64>| {
            stations.iter().filter(|s| s.open).filter_map(f).min_by(f64::total_cmp)
        };
        let p = Point { at, diesel: cheapest(|s| s.diesel), e5: cheapest(|s| s.e5), e10: cheapest(|s| s.e10) };
        if p.diesel.is_none() && p.e5.is_none() && p.e10.is_none() {
            return;
        }
        self.points.push_back(p);
        while self.points.front().is_some_and(|p| p.at < at - HISTORY_KEEP) {
            self.points.pop_front();
        }
    }

    /// Lowest price per half hour over the last 24 hours, oldest first, in tenths of a
    /// cent; 0 where nothing was read. A slot without a reading takes the price
    /// that was valid then (the last one before it), so short app breaks do not leave gaps.
    pub fn slots(&self, now: i64, f: fn(&Point) -> Option<f64>) -> Vec<i64> {
        let start = now - HISTORY_STEP * HISTORY_SLOTS as i64;
        let mut out = vec![0i64; HISTORY_SLOTS];
        let mut carry: Option<f64> = None;
        let mut iter = self.points.iter().peekable();
        for (i, slot) in out.iter_mut().enumerate() {
            let (from, to) = (start + i as i64 * HISTORY_STEP, start + (i as i64 + 1) * HISTORY_STEP);
            // Readings before this slot only set the carried price.
            while let Some(p) = iter.peek().filter(|p| p.at < from) {
                carry = f(p).or(carry);
                iter.next();
            }
            let mut low: Option<f64> = None;
            while let Some(p) = iter.peek().filter(|p| p.at < to) {
                if let Some(v) = f(p) {
                    low = Some(low.map_or(v, |l: f64| l.min(v)));
                    carry = Some(v);
                }
                iter.next();
            }
            // Carry a price over at most three hours of silence.
            let fresh = self.points.iter().rev().find(|p| p.at < to).is_some_and(|p| to - p.at <= 3 * 3600);
            *slot = milli(low.or(if fresh { carry } else { None }));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(id: &str, dist: f64, open: bool, diesel: f64, e5: f64) -> Station {
        Station {
            id: id.into(),
            short: id.into(),
            street: String::new(),
            dist_km: dist,
            open,
            diesel: Some(diesel),
            e5: Some(e5),
            e10: None,
            lat: 0.0,
            lng: 0.0,
        }
    }

    #[test]
    fn short_names() {
        assert_eq!(short_name("TotalEnergies", "TotalEnergies Berlin", "Berlin"), "Total");
        assert_eq!(short_name("Aral", "Aral Tankstelle", "Erlangen"), "Aral");
        assert_eq!(short_name("Freie Tankstelle", "BayWa Tankstelle Erlangen ", "Erlangen"), "BayWa");
        assert_eq!(short_name("Freie Tankstelle", "ELO Erlangen", "Erlangen"), "ELO");
        assert_eq!(short_name("Freie Tankstelle", "ERLANGEN - SCHENKSTRASSE 39", "Erlangen"), "Freie Tankstelle");
        assert_eq!(short_name("Freie Tankstelle", "SB Erlangen Bunsenstr. 41", "Erlangen"), "Freie Tankstelle");
        assert_eq!(short_name("", "Tankstelle Müller GmbH", "Hof"), "Müller");
        assert_eq!(street_line("Holzmarktstraße 12/14"), "Holzmarktstr. 12/14");
        assert_eq!(street_line("GEBBERTSTR. 86"), "Gebbertstr. 86");
        assert_eq!(street_line("Schenkstrasse 39"), "Schenkstr. 39");
    }

    #[test]
    fn reads_tankerkoenig_answers() {
        let v: Value = serde_json::from_str(
            r#"{"ok":true,"license":"CC BY 4.0","data":"MTS-K","status":"ok","stations":[
              {"id":"b","name":"ELO Erlangen","brand":"ELO","street":"Rathenaustraße","place":"Erlangen","lat":49.58,"lng":11.0,"dist":2.3,"diesel":2.169,"e5":false,"e10":null,"isOpen":false,"houseNumber":"17a","postCode":91052},
              {"id":"a","name":"Aral Tankstelle","brand":"ARAL","street":"Am Europakanal 26","place":"Erlangen","lat":49.6,"lng":11.0,"dist":1.5,"diesel":2.079,"e5":2.149,"e10":2.089,"isOpen":true,"houseNumber":"26","postCode":91056}]}"#,
        )
        .unwrap();
        let out = parse_stations(&v).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].id, "a");
        assert_eq!(out[0].street, "Am Europakanal 26");
        assert_eq!(milli(out[0].diesel), 2079);
        assert_eq!(milli(out[0].e5), 2149);
        assert_eq!(milli(out[0].e10), 2089);
        assert!(out[0].open);
        assert_eq!(out[1].short, "ELO");
        assert_eq!(out[1].street, "Rathenaustr. 17a");
        assert_eq!(out[1].e5, None);
        assert_eq!(out[1].e10, None);
        assert!(!out[1].open);
    }

    #[test]
    fn key_errors() {
        let bad: Value = serde_json::from_str(r#"{"status":"error","ok":false,"message":"Key existiert nicht oder ist deaktiviert"}"#).unwrap();
        assert_eq!(parse_stations(&bad), Err(FuelError::BadKey("Key existiert nicht oder ist deaktiviert".into())));
        let other: Value = serde_json::from_str(r#"{"status":"error","ok":false,"message":"Wartung"}"#).unwrap();
        assert_eq!(parse_stations(&other), Err(FuelError::Other("Wartung".into())));
        assert!(valid_key("00000000-0000-0000-0000-000000000002"));
        assert!(valid_key(" 6c324c4c-A644-4a12-ab01-18ebf7c6088a "));
        assert!(!valid_key("00000000-0000-0000-0000-00000000000"));
        assert!(!valid_key("00000000x0000-0000-0000-000000000002"));
        assert!(!valid_key(""));
        let http = ureq::Agent::new_with_defaults();
        assert_eq!(stations(&http, "nope", 49.6, 11.0, 5.0), Err(FuelError::NoKey));
    }

    #[test]
    fn pick_prefers_open_and_cheap() {
        let mut all: Vec<Station> = (0..14).map(|i| st(&format!("s{i}"), i as f64, true, 1.70 + i as f64 * 0.01, 1.80)).collect();
        all.push(st("closed", 0.1, false, 1.50, 1.50));
        let picked = pick(&all, |s| s.e5);
        assert_eq!(picked.len(), MAX_STATIONS);
        assert!(picked.iter().all(|s| s.open));
        assert!(picked.windows(2).all(|w| w[0].dist_km <= w[1].dist_km));
        assert_eq!(picked[0].id, "s0");
    }

    #[test]
    fn history_slots_take_the_lowest_and_carry_short_gaps() {
        let now = 100 * HISTORY_STEP;
        let mut h = History::default();
        let at = |slot: i64| now - HISTORY_STEP * HISTORY_SLOTS as i64 + slot * HISTORY_STEP;
        h.record("x", at(40), &[st("a", 1.0, true, 1.70, 1.80)]);
        h.record("x", at(40) + 600, &[st("a", 1.0, true, 1.65, 1.80)]);
        h.record("x", at(45), &[st("a", 1.0, true, 1.75, 1.80)]);
        let d = h.slots(now, |p| p.diesel);
        assert_eq!(d[39], 0);
        assert_eq!(d[40], 1650);
        assert_eq!(d[41], 1650); // carried
        assert_eq!(d[45], 1750);
        assert_eq!(d[47], 1750);
        h.record("y", at(46), &[st("a", 1.0, true, 1.60, 1.80)]);
        assert_eq!(h.points.len(), 1);
    }

    #[test]
    fn places_from_photon() {
        let v: Value = serde_json::from_str(
            r#"{"features":[
              {"properties":{"countrycode":"CH","street":"Hauptstrasse","housenumber":"10","city":"Basel"},"geometry":{"coordinates":[7.6,47.5]}},
              {"properties":{"countrycode":"DE","street":"Langwieder Hauptstraße","housenumber":"10","city":"München","postcode":"81249"},"geometry":{"coordinates":[11.4,48.1]}},
              {"properties":{"countrycode":"DE","name":"Berlin","city":"Berlin","postcode":"10117"},"geometry":{"coordinates":[13.4,52.5]}}
            ]}"#,
        )
        .unwrap();
        let p = parse_places(&v);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].label, "Langwieder Hauptstraße 10, 81249 München");
        assert_eq!(p[1].label, "Berlin, 10117");
    }
}
