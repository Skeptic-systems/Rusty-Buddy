//! Live bridge: the display sends what it shows (changed bands, run-length encoded)
//! while the settings window watches. The device thread puts the bands together and
//! writes the picture to `<data>/mirror.bin`; the settings window reads it from there.
//!
//! File: "RBM1", width and height (u16 little endian), then RGB565 pixels (u16 little endian).

use std::{
    path::PathBuf,
    time::{Duration, Instant, SystemTime},
};

use base64::Engine as _;
use serde_json::Value;

const MAGIC: &[u8; 4] = b"RBM1";
/// At most this often to disk (about 15 pictures a second).
const WRITE_EVERY: Duration = Duration::from_millis(66);

pub fn path() -> PathBuf {
    crate::paths::data_dir().join("mirror.bin")
}

/// The screen as the display last reported it.
pub struct Frame {
    w: usize,
    h: usize,
    px: Vec<u16>,
    dirty: bool,
    written: Instant,
}

impl Frame {
    pub fn new() -> Self {
        Self { w: 0, h: 0, px: Vec::new(), dirty: false, written: Instant::now() }
    }

    /// Takes one `fb` message. Returns false for a broken one.
    pub fn apply(&mut self, v: &Value) -> bool {
        let n = |k: &str| v[k].as_u64().unwrap_or(0) as usize;
        let (sw, sh, x, y, w, h) = (n("W"), n("H"), n("x"), n("y"), n("w"), n("h"));
        if sw == 0 || sh == 0 || sw > 1024 || sh > 1024 || x + w > sw || y + h > sh {
            return false;
        }
        if (sw, sh) != (self.w, self.h) {
            // new size (rotation changed): start over
            self.w = sw;
            self.h = sh;
            self.px = vec![0; sw * sh];
        }
        let Some(d) = v["d"].as_str() else { return false };
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(d) else { return false };
        let mut i = 0usize;
        let total = w * h;
        for run in bytes.as_chunks::<3>().0 {
            let color = u16::from_le_bytes([run[1], run[2]]);
            for _ in 0..run[0] {
                if i >= total {
                    return false;
                }
                self.px[(y + i / w) * sw + x + i % w] = color;
                i += 1;
            }
        }
        self.dirty = true;
        i == total
    }

    /// Writes the picture when something changed and the last write is a moment ago.
    pub fn save_if_due(&mut self) {
        if !self.dirty || self.written.elapsed() < WRITE_EVERY || self.w == 0 {
            return;
        }
        self.dirty = false;
        self.written = Instant::now();
        let mut out = Vec::with_capacity(8 + self.px.len() * 2);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(self.w as u16).to_le_bytes());
        out.extend_from_slice(&(self.h as u16).to_le_bytes());
        for p in &self.px {
            out.extend_from_slice(&p.to_le_bytes());
        }
        let _ = crate::paths::write_atomic(&path(), &out);
    }
}

/// The last picture: width, height and RGBA bytes, with the time it was written.
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
    pub at: SystemTime,
}

pub fn modified() -> Option<SystemTime> {
    std::fs::metadata(path()).and_then(|m| m.modified()).ok()
}

pub fn read() -> Option<Picture> {
    let at = modified()?;
    let bytes = std::fs::read(path()).ok()?;
    if bytes.len() < 8 || &bytes[..4] != MAGIC {
        return None;
    }
    let w = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    let h = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
    let px = &bytes[8..];
    if px.len() != w * h * 2 {
        return None;
    }
    let mut rgba = Vec::with_capacity(w * h * 4);
    for c in px.as_chunks::<2>().0 {
        let c = u16::from_le_bytes([c[0], c[1]]);
        let (r, g, b) = ((c >> 11) & 0x1f, (c >> 5) & 0x3f, c & 0x1f);
        rgba.extend_from_slice(&[(r << 3 | r >> 2) as u8, (g << 2 | g >> 4) as u8, (b << 3 | b >> 2) as u8, 255]);
    }
    Some(Picture { w, h, rgba, at })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn applies_runs_into_the_band() {
        let mut f = Frame::new();
        // 4x2 screen, band at x 1, y 1, 3 px wide, 1 row: two of 0xF800, one of 0x001F
        let d = base64::engine::general_purpose::STANDARD.encode([2u8, 0x00, 0xF8, 1, 0x1F, 0x00]);
        assert!(f.apply(&json!({"t": "fb", "W": 4, "H": 2, "x": 1, "y": 1, "w": 3, "h": 1, "d": d})));
        assert_eq!(f.px, vec![0, 0, 0, 0, 0, 0xF800, 0xF800, 0x001F]);
        // too many pixels for the band
        let d = base64::engine::general_purpose::STANDARD.encode([9u8, 0, 0]);
        assert!(!f.apply(&json!({"t": "fb", "W": 4, "H": 2, "x": 0, "y": 0, "w": 2, "h": 1, "d": d})));
    }
}
