//! Sketch map for one fuel station: your place, the station and the roads, rivers
//! and parks between them, cut to the display's map area and sent as a compact
//! string the display draws with a pen.
//!
//! Map data: OpenFreeMap vector tiles (OpenStreetMap data, OpenMapTiles schema), free
//! and without a key. Tiles are cached on disk; the URL carries the data version.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

const TILEJSON_URL: &str = "https://tiles.openfreemap.org/planet";
/// Most points the display gets (4 characters each on the wire).
const POINT_BUDGET: usize = 1800;
/// The map always shows at least this much, so a station next door still has streets around it.
const MIN_SPAN_M: f64 = 700.0;
/// Room around the two markers, in pixels.
const MARGIN_X: f64 = 40.0;
const MARGIN_Y: f64 = 30.0;
/// Offset that keeps slightly off-screen points positive on the wire.
const WIRE_OFFSET: i64 = 64;

/// What a line is; the display picks pen and colour by it. Lower draws later (on top).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Motorway = 0,
    Main = 1,
    Tertiary = 2,
    Minor = 3,
    Rail = 4,
    Water = 5,
    Park = 6,
}

#[derive(Debug, Clone)]
struct Line {
    kind: Kind,
    pts: Vec<(f64, f64)>,
}

// ------------------------------------------------------------------ tiles --

/// Where the tiles come from, and a disk cache for them.
pub struct Tiles {
    template: Option<(String, Instant)>,
    dir: PathBuf,
}

impl Tiles {
    pub fn new() -> Self {
        let dir = crate::paths::data_dir().join("map-tiles");
        let _ = std::fs::create_dir_all(&dir);
        prune(&dir, 300);
        Self { template: None, dir }
    }

    /// "https://tiles.openfreemap.org/planet/<version>/{z}/{x}/{y}.pbf", refreshed daily.
    fn template(&mut self, http: &ureq::Agent) -> anyhow::Result<String> {
        if let Some((t, at)) = &self.template
            && at.elapsed() < Duration::from_secs(24 * 3600)
        {
            return Ok(t.clone());
        }
        let mut resp = http.get(TILEJSON_URL).call()?;
        if !resp.status().is_success() {
            anyhow::bail!("map service answered {}", resp.status());
        }
        let v: Value = resp.body_mut().read_json()?;
        let t = v["tiles"][0].as_str().ok_or_else(|| anyhow::anyhow!("no tile address"))?.to_string();
        self.template = Some((t.clone(), Instant::now()));
        Ok(t)
    }

    fn get(&mut self, http: &ureq::Agent, z: u32, x: u32, y: u32) -> anyhow::Result<Vec<u8>> {
        let template = self.template(http)?;
        let url = template.replace("{z}", &z.to_string()).replace("{x}", &x.to_string()).replace("{y}", &y.to_string());
        // The version segment is part of the name, so a new data release never mixes with old tiles.
        let version: String = url.split('/').rev().nth(3).unwrap_or("v").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        let file = self.dir.join(format!("{version}-{z}-{x}-{y}.pbf"));
        if let Ok(bytes) = std::fs::read(&file) {
            return Ok(bytes);
        }
        let mut resp = http.get(&url).call()?;
        match resp.status().as_u16() {
            200 => {}
            204 | 404 => return Ok(Vec::new()), // empty sea or desert
            code => anyhow::bail!("map tile answered {code}"),
        }
        let bytes = resp.body_mut().with_config().limit(8 << 20).read_to_vec()?;
        if bytes.starts_with(&[0x1f, 0x8b]) {
            anyhow::bail!("compressed map tile");
        }
        let _ = crate::paths::write_atomic(&file, &bytes);
        Ok(bytes)
    }
}

/// Keeps the tile cache small: drops the oldest files beyond `keep`.
fn prune(dir: &std::path::Path, keep: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() <= keep {
        return;
    }
    files.sort();
    for (_, p) in files.iter().take(files.len() - keep) {
        let _ = std::fs::remove_file(p);
    }
}

// ------------------------------------------------------------- projection --

/// Web Mercator, 0..1 over the world.
fn merc(lat: f64, lng: f64) -> (f64, f64) {
    let lat = lat.clamp(-85.0, 85.0).to_radians();
    ((lng + 180.0) / 360.0, (1.0 - (lat.tan().asinh()) / std::f64::consts::PI) / 2.0)
}

struct View {
    cx: f64,
    cy: f64,
    /// pixels per world unit
    s: f64,
    w: f64,
    h: f64,
}

impl View {
    fn px(&self, p: (f64, f64)) -> (f64, f64) {
        ((p.0 - self.cx) * self.s + self.w / 2.0, (p.1 - self.cy) * self.s + self.h / 2.0)
    }
}

/// Builds the `map` message body for a station: pixel positions of home and station,
/// metres per 100 pixels for the scale bar, and the lines.
pub fn render(tiles: &mut Tiles, http: &ureq::Agent, home: (f64, f64), station: (f64, f64), w: u32, h: u32) -> anyhow::Result<Value> {
    let (w, h) = (w.clamp(80, 480) as f64, h.clamp(60, 480) as f64);
    let hm = merc(home.0, home.1);
    let sm = merc(station.0, station.1);
    // metres per world unit at this latitude
    let mpu = 40_075_016.686 * home.0.to_radians().cos();
    let (dx, dy) = ((sm.0 - hm.0).abs().max(1e-12), (sm.1 - hm.1).abs().max(1e-12));
    let s_fit = ((w - 2.0 * MARGIN_X) / dx).min((h - 2.0 * MARGIN_Y) / dy);
    let s_max = w.min(h) * mpu / MIN_SPAN_M;
    let s = s_fit.min(s_max);
    let view = View { cx: (hm.0 + sm.0) / 2.0, cy: (hm.1 + sm.1) / 2.0, s, w, h };

    // Zoom: tiles of about 300-600 px; never more than 9 tiles.
    let mut z = ((s / 400.0).log2().round() as i32).clamp(4, 14) as u32;
    let (x0, y0) = (view.cx - w / 2.0 / s, view.cy - h / 2.0 / s);
    let (x1, y1) = (view.cx + w / 2.0 / s, view.cy + h / 2.0 / s);
    let range = |z: u32| {
        let n = (1u64 << z) as f64;
        let t = |v: f64| (v * n).floor().clamp(0.0, n - 1.0) as u32;
        (t(x0), t(y0), t(x1), t(y1))
    };
    let mut r = range(z);
    while z > 4 && (r.2 - r.0 + 1) * (r.3 - r.1 + 1) > 9 {
        z -= 1;
        r = range(z);
    }

    let mut lines: Vec<Line> = Vec::new();
    for ty in r.1..=r.3 {
        for tx in r.0..=r.2 {
            let bytes = tiles.get(http, z, tx, ty)?;
            decode_tile(&bytes, z, tx, ty, &view, &mut lines);
        }
    }

    // Clip, simplify, and keep the most telling lines within the budget.
    let bounds = (-12.0, -12.0, w + 12.0, h + 12.0);
    let mut parts: Vec<Line> = Vec::new();
    for l in lines {
        for piece in clip(&l.pts, bounds) {
            let pts = simplify(&piece, 0.9);
            let min_len = if l.kind == Kind::Minor { 14.0 } else { 4.0 };
            if pts.len() >= 2 && length(&pts) >= min_len {
                parts.push(Line { kind: l.kind, pts });
            }
        }
    }
    let priority = |k: Kind| match k {
        Kind::Motorway => 0,
        Kind::Main => 1,
        Kind::Water => 2,
        Kind::Tertiary => 3,
        Kind::Rail => 4,
        Kind::Minor => 5,
        Kind::Park => 6,
    };
    parts.sort_by_key(|l| priority(l.kind));
    let mut budget = POINT_BUDGET;
    let mut kept: Vec<Line> = Vec::new();
    for l in parts {
        if l.pts.len() > budget {
            continue;
        }
        budget -= l.pts.len();
        kept.push(l);
    }
    // Draw order on the display: parks and water first, motorways last (on top).
    kept.sort_by_key(|l| std::cmp::Reverse(l.kind));

    let hp = view.px(hm);
    let sp = view.px(sm);
    Ok(json!({
        "hx": hp.0.round() as i64,
        "hy": hp.1.round() as i64,
        "sx": sp.0.round() as i64,
        "sy": sp.1.round() as i64,
        "mpx": (100.0 * mpu / s).round() as i64, // metres per 100 px
        "r": encode(&kept),
    }))
}

// ------------------------------------------------------------------ wire ---

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Lines as one string: each starts with its kind digit, then 4 characters per point
/// (x and y, 12 bits each, offset by 64); lines are separated by '.'.
fn encode(lines: &[Line]) -> String {
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        if i > 0 {
            out.push('.');
        }
        out.push((b'0' + l.kind as u8) as char);
        for &(x, y) in &l.pts {
            for v in [x, y] {
                let v = (v.round() as i64 + WIRE_OFFSET).clamp(0, 4095) as usize;
                out.push(ALPHABET[v >> 6] as char);
                out.push(ALPHABET[v & 63] as char);
            }
        }
    }
    out
}

// ---------------------------------------------------------------- geometry --

/// Splits a polyline into the pieces inside `b` (x1, y1, x2, y2), cutting at the edges.
fn clip(pts: &[(f64, f64)], b: (f64, f64, f64, f64)) -> Vec<Vec<(f64, f64)>> {
    let inside = |p: (f64, f64)| p.0 >= b.0 && p.0 <= b.2 && p.1 >= b.1 && p.1 <= b.3;
    let mut out = Vec::new();
    let mut cur: Vec<(f64, f64)> = Vec::new();
    for win in pts.windows(2) {
        let (a, c) = (win[0], win[1]);
        if let Some((p, q)) = clip_segment(a, c, b) {
            if cur.last() != Some(&p) {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                cur.push(p);
            }
            cur.push(q);
            if !inside(c) {
                out.push(std::mem::take(&mut cur));
            }
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if cur.len() >= 2 {
        out.push(cur);
    }
    out.retain(|p| p.len() >= 2);
    out
}

/// Liang-Barsky.
fn clip_segment(a: (f64, f64), c: (f64, f64), b: (f64, f64, f64, f64)) -> Option<((f64, f64), (f64, f64))> {
    let (dx, dy) = (c.0 - a.0, c.1 - a.1);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a.0 - b.0), (dx, b.2 - a.0), (-dy, a.1 - b.1), (dy, b.3 - a.1)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
            if t0 > t1 {
                return None;
            }
        }
    }
    Some(((a.0 + t0 * dx, a.1 + t0 * dy), (a.0 + t1 * dx, a.1 + t1 * dy)))
}

/// Douglas-Peucker.
fn simplify(pts: &[(f64, f64)], eps: f64) -> Vec<(f64, f64)> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    while let Some((i, j)) = stack.pop() {
        let (a, b) = (pts[i], pts[j]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt();
        let mut best = (0.0, i);
        for (k, p) in pts.iter().enumerate().take(j).skip(i + 1) {
            let d = if len < 1e-9 {
                ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt()
            } else {
                ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / len
            };
            if d > best.0 {
                best = (d, k);
            }
        }
        if best.0 > eps {
            keep[best.1] = true;
            stack.push((i, best.1));
            stack.push((best.1, j));
        }
    }
    pts.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

fn length(pts: &[(f64, f64)]) -> f64 {
    pts.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).sum()
}

// --------------------------------------------------------------------- mvt --
// Just enough of the Mapbox Vector Tile format (protobuf) for lines and outlines.

struct Pb<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Pb<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, i: 0 }
    }

    fn varint(&mut self) -> Option<u64> {
        let mut r = 0u64;
        for shift in (0..64).step_by(7) {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            r |= ((c & 0x7f) as u64) << shift;
            if c < 0x80 {
                return Some(r);
            }
        }
        None
    }

    /// Next field: (number, wire type, bytes for length-delimited / value for varint).
    fn field(&mut self) -> Option<(u64, u8, &'a [u8], u64)> {
        if self.i >= self.b.len() {
            return None;
        }
        let key = self.varint()?;
        let (num, wt) = (key >> 3, (key & 7) as u8);
        match wt {
            0 => {
                let v = self.varint()?;
                Some((num, wt, &[], v))
            }
            1 => {
                self.i += 8;
                Some((num, wt, &[], 0))
            }
            2 => {
                let len = self.varint()? as usize;
                let s = self.b.get(self.i..self.i + len)?;
                self.i += len;
                Some((num, wt, s, 0))
            }
            5 => {
                self.i += 4;
                Some((num, wt, &[], 0))
            }
            _ => None,
        }
    }
}

fn packed(b: &[u8]) -> Vec<u32> {
    let mut p = Pb::new(b);
    let mut out = Vec::new();
    while p.i < b.len() {
        match p.varint() {
            Some(v) => out.push(v as u32),
            None => break,
        }
    }
    out
}

fn kind_of(layer: &str, class: &str) -> Option<Kind> {
    match layer {
        "transportation" => match class {
            "motorway" | "trunk" => Some(Kind::Motorway),
            "primary" | "secondary" => Some(Kind::Main),
            "tertiary" => Some(Kind::Tertiary),
            "minor" => Some(Kind::Minor),
            "rail" => Some(Kind::Rail),
            _ => None,
        },
        "water" | "waterway" => Some(Kind::Water),
        "park" => Some(Kind::Park),
        _ => None,
    }
}

fn decode_tile(bytes: &[u8], z: u32, tx: u32, ty: u32, view: &View, out: &mut Vec<Line>) {
    let mut tile = Pb::new(bytes);
    while let Some((num, wt, layer, _)) = tile.field() {
        if num != 3 || wt != 2 {
            continue;
        }
        // first pass: name, keys, values, extent; features are kept as slices
        let mut name = "";
        let mut keys: Vec<&str> = Vec::new();
        let mut values: Vec<String> = Vec::new();
        let mut extent = 4096.0;
        let mut features: Vec<&[u8]> = Vec::new();
        let mut l = Pb::new(layer);
        while let Some((n, w, s, v)) = l.field() {
            match (n, w) {
                (1, 2) => name = std::str::from_utf8(s).unwrap_or(""),
                (2, 2) => features.push(s),
                (3, 2) => keys.push(std::str::from_utf8(s).unwrap_or("")),
                (4, 2) => {
                    let mut vp = Pb::new(s);
                    let mut text = String::new();
                    while let Some((vn, vw, vs, _)) = vp.field() {
                        if vn == 1 && vw == 2 {
                            text = String::from_utf8_lossy(vs).into_owned();
                        }
                    }
                    values.push(text);
                }
                (5, 0) => extent = v as f64,
                _ => {}
            }
        }
        if !matches!(name, "transportation" | "water" | "waterway" | "park") {
            continue;
        }
        let class_key = keys.iter().position(|k| *k == "class");
        let n = (1u64 << z) as f64;
        for f in features {
            let mut fp = Pb::new(f);
            let (mut tags, mut geom, mut gtype) = (Vec::new(), Vec::new(), 0u64);
            while let Some((fnum, fw, s, v)) = fp.field() {
                match (fnum, fw) {
                    (2, 2) => tags = packed(s),
                    (3, 0) => gtype = v,
                    (4, 2) => geom = packed(s),
                    _ => {}
                }
            }
            if gtype != 2 && gtype != 3 {
                continue;
            }
            let tag = |key: Option<usize>| -> &str {
                let Some(key) = key else { return "" };
                tags.chunks(2)
                    .find(|kv| kv.len() == 2 && kv[0] as usize == key)
                    .and_then(|kv| values.get(kv[1] as usize))
                    .map(String::as_str)
                    .unwrap_or("")
            };
            let Some(kind) = kind_of(name, tag(class_key)) else { continue };
            // geometry commands -> rings / lines in screen pixels
            let to_px = |gx: i64, gy: i64| {
                let wx = (tx as f64 + gx as f64 / extent) / n;
                let wy = (ty as f64 + gy as f64 / extent) / n;
                view.px((wx, wy))
            };
            let (mut cx, mut cy) = (0i64, 0i64);
            let mut cur: Vec<(f64, f64)> = Vec::new();
            let mut i = 0;
            while i < geom.len() {
                let (cmd, count) = (geom[i] & 7, (geom[i] >> 3) as usize);
                i += 1;
                match cmd {
                    1 | 2 => {
                        if cmd == 1 && cur.len() >= 2 {
                            out.push(Line { kind, pts: std::mem::take(&mut cur) });
                        } else if cmd == 1 {
                            cur.clear();
                        }
                        for _ in 0..count {
                            let (Some(&a), Some(&b)) = (geom.get(i), geom.get(i + 1)) else { break };
                            i += 2;
                            cx += ((a >> 1) as i64) ^ -((a & 1) as i64);
                            cy += ((b >> 1) as i64) ^ -((b & 1) as i64);
                            cur.push(to_px(cx, cy));
                        }
                    }
                    7 => {
                        if let Some(&first) = cur.first() {
                            cur.push(first);
                        }
                    }
                    _ => break,
                }
            }
            if cur.len() >= 2 {
                out.push(Line { kind, pts: cur });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_cuts_at_edges() {
        let parts = clip(&[(-10.0, 5.0), (5.0, 5.0), (20.0, 5.0)], (0.0, 0.0, 10.0, 10.0));
        assert_eq!(parts, vec![vec![(0.0, 5.0), (5.0, 5.0), (10.0, 5.0)]]);
        let parts = clip(&[(5.0, 5.0), (5.0, 50.0), (6.0, 50.0), (6.0, 5.0)], (0.0, 0.0, 10.0, 10.0));
        assert_eq!(parts.len(), 2);
    }

    #[test]
    fn simplify_drops_straight_points() {
        let s = simplify(&[(0.0, 0.0), (1.0, 0.01), (2.0, 0.0), (3.0, 5.0)], 0.5);
        assert_eq!(s, vec![(0.0, 0.0), (2.0, 0.0), (3.0, 5.0)]);
    }

    #[test]
    fn encodes_points_in_four_characters() {
        let s = encode(&[Line { kind: Kind::Main, pts: vec![(0.0, 0.0), (10.0, 300.0)] }]);
        // '1', then (64, 64) and (74, 364)
        assert_eq!(s, "1BABABKFs");
        assert_eq!(s.len(), 1 + 2 * 4);
    }

    #[test]
    fn decodes_a_hand_made_tile() {
        // layer "transportation", keys ["class"], values ["primary"], one line (0,0)->(4096,4096)
        fn ld(num: u8, body: &[u8]) -> Vec<u8> {
            let mut v = vec![(num << 3) | 2, body.len() as u8];
            v.extend_from_slice(body);
            v
        }
        let value = ld(1, b"primary");
        // geometry: MoveTo(1) 0,0 ; LineTo(1) +100,+100  (zigzag 200)
        let geom = [9u8, 0, 0, 10, 200, 1, 200, 1];
        let mut feature = ld(2, &[0, 0]);
        feature.extend([3 << 3, 2]);
        feature.extend(ld(4, &geom));
        let mut layer = ld(1, b"transportation");
        layer.extend(ld(2, &feature));
        layer.extend(ld(3, b"class"));
        layer.extend(ld(4, &value));
        layer.extend([5 << 3, 0x80, 0x20]); // extent 4096
        let tile = ld(3, &layer);
        let view = View { cx: 0.0, cy: 0.0, s: 4096.0, w: 0.0, h: 0.0 };
        let mut out = Vec::new();
        decode_tile(&tile, 0, 0, 0, &view, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].kind, Kind::Main);
        assert_eq!(out[0].pts, vec![(0.0, 0.0), (100.0, 100.0)]);
    }
}

#[cfg(test)]
mod live {
    /// `cargo test live_map -- --ignored`: draws real maps (Erlangen) as samples for the
    /// display simulator, firmware/display/sim/maps/map-<w>x<h>.txt.
    #[test]
    #[ignore]
    fn live_map() {
        let http = crate::providers::http_agent();
        let mut tiles = super::Tiles::new();
        for (w, h) in [(302, 152), (222, 232)] {
            let v = super::render(&mut tiles, &http, (48.1452, 11.4440), (48.1418, 11.4598), w, h).unwrap();
            let text = format!("{} {} {} {} {}\n{}\n", v["hx"], v["hy"], v["sx"], v["sy"], v["mpx"], v["r"].as_str().unwrap());
            std::fs::write(format!("../firmware/display/sim/maps/map-{w}x{h}.txt"), text).unwrap();
        }
    }
}
