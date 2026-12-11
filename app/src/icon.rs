// The Rusty Buddy face, drawn procedurally so the repo needs no binary art.
// Shared by the app (tray + window icon) and build.rs (Windows .ico).

/// RGBA pixels of a `size` x `size` buddy face.
pub fn buddy_rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let mut px = vec![0u8; (size * size * 4) as usize];
    let face = [0xF2u8, 0xB9, 0x8E];
    let cocoa = [0x3Au8, 0x2A, 0x20];
    let blush = [0xE9u8, 0x8A, 0x7A];

    // Signed distance to a rounded square centred in the canvas.
    let half = s * 0.46;
    let radius = s * 0.16;
    let rounded = |x: f32, y: f32| {
        let qx = (x - s / 2.0).abs() - (half - radius);
        let qy = (y - s / 2.0).abs() - (half - radius);
        let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
        outside + qx.max(qy).min(0.0) - radius
    };
    let ellipse = |x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32| {
        let dx = (x - cx) / rx;
        let dy = (y - cy) / ry;
        (dx * dx + dy * dy).sqrt() - 1.0
    };

    for yi in 0..size {
        for xi in 0..size {
            let x = xi as f32 + 0.5;
            let y = yi as f32 + 0.5;
            let d = rounded(x, y);
            let coverage = (0.5 - d).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            let mut c = face;
            // blush
            for cx in [s * 0.25, s * 0.75] {
                if ellipse(x, y, cx, s * 0.62, s * 0.08, s * 0.06) < 0.0 {
                    c = blush;
                }
            }
            // eyes
            for cx in [s * 0.36, s * 0.64] {
                if ellipse(x, y, cx, s * 0.42, s * 0.055, s * 0.11) < 0.0 {
                    c = cocoa;
                }
            }
            // smile: lower part of a ring
            let (mx, my) = (s * 0.5, s * 0.52);
            let r = ((x - mx).powi(2) + (y - my).powi(2)).sqrt();
            let ring = (r - s * 0.16).abs() < s * 0.035;
            if ring && y > my + s * 0.05 {
                c = cocoa;
            }
            let i = ((yi * size + xi) * 4) as usize;
            px[i] = c[0];
            px[i + 1] = c[1];
            px[i + 2] = c[2];
            px[i + 3] = (coverage * 255.0) as u8;
        }
    }
    px
}
