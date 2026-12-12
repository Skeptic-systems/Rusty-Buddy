// The Rusty Buddy face, drawn procedurally so the repo needs no binary art.
// Shared by the app (tray + window icon) and build.rs (Windows .ico).
// Same little helper robot as the animated face in the settings window:
// outlined head, ear bolts, antenna with a light, shiny eyes.

type Rgb = [f32; 3];

const PEACH: Rgb = [242.0, 185.0, 142.0];
const PEACH_DEEP: Rgb = [217.0, 142.0, 102.0];
const COCOA: Rgb = [58.0, 42.0, 32.0];
const BLUSH: Rgb = [233.0, 138.0, 122.0];
const MINT: Rgb = [140.0, 224.0, 166.0];
const WHITE: Rgb = [255.0, 255.0, 255.0];

/// Signed distance to an axis-aligned rounded box.
fn rounded_box(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = (x - cx).abs() - (hw - r);
    let qy = (y - cy).abs() - (hh - r);
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
}

/// Approximate signed distance to an ellipse (good enough for small shapes).
fn ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
    let dx = (x - cx) / rx;
    let dy = (y - cy) / ry;
    ((dx * dx + dy * dy).sqrt() - 1.0) * rx.min(ry)
}

fn circle(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
    ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r
}

/// RGBA pixels of a `size` x `size` buddy face.
pub fn buddy_rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let mut px = vec![0u8; (size * size * 4) as usize];
    let line = (s * 0.035).max(1.0);
    let head = (s * 0.5, s * 0.57, s * 0.4, s * 0.35, s * 0.19);
    let ear_x = s * 0.41;

    for yi in 0..size {
        for xi in 0..size {
            let (x, y) = (xi as f32 + 0.5, yi as f32 + 0.5);
            let mut c: Rgb = [0.0; 3];
            let mut a = 0.0f32;
            let mut paint = |d: f32, color: Rgb, alpha: f32| {
                let cov = (0.5 - d).clamp(0.0, 1.0) * alpha;
                if cov > 0.0 {
                    let out = cov + a * (1.0 - cov);
                    for (ck, k) in c.iter_mut().zip(color) {
                        *ck = (k * cov + *ck * a * (1.0 - cov)) / out;
                    }
                    a = out;
                }
            };

            // antenna
            let stem = if (s * 0.1..=head.1 - head.3 + line).contains(&y) { (x - s * 0.5).abs() - line * 0.6 } else { f32::MAX };
            paint(stem, COCOA, 1.0);
            let bulb = circle(x, y, s * 0.5, s * 0.1, s * 0.065);
            paint(bulb - line, COCOA, 1.0);
            paint(bulb, MINT, 1.0);

            // ear bolts
            for side in [-1.0f32, 1.0] {
                let ear = rounded_box(x, y, s * 0.5 + side * ear_x, head.1 + s * 0.02, s * 0.05, s * 0.11, s * 0.04);
                paint(ear - line, COCOA, 1.0);
                paint(ear, PEACH_DEEP, 1.0);
            }

            // head with outline
            let d = rounded_box(x, y, head.0, head.1, head.2, head.3, head.4);
            paint(d, COCOA, 1.0);
            paint(d + line, PEACH, 1.0);

            // blush
            for side in [-1.0f32, 1.0] {
                paint(ellipse(x, y, s * 0.5 + side * s * 0.26, s * 0.65, s * 0.065, s * 0.04), BLUSH, 0.8);
            }
            // eyes with a shine
            for side in [-1.0f32, 1.0] {
                let ex = s * 0.5 + side * s * 0.16;
                paint(ellipse(x, y, ex, s * 0.52, s * 0.06, s * 0.09), COCOA, 1.0);
                paint(circle(x, y, ex + s * 0.02, s * 0.49, s * 0.025), WHITE, 0.95);
            }
            // smile: lower part of a ring
            let (mx, my) = (s * 0.5, s * 0.6);
            let ring = (((x - mx).powi(2) + (y - my).powi(2)).sqrt() - s * 0.1).abs() - s * 0.025;
            if y > my + s * 0.04 {
                paint(ring, COCOA, 1.0);
            }

            let i = ((yi * size + xi) * 4) as usize;
            px[i] = c[0].round() as u8;
            px[i + 1] = c[1].round() as u8;
            px[i + 2] = c[2].round() as u8;
            px[i + 3] = (a * 255.0).round() as u8;
        }
    }
    px
}


