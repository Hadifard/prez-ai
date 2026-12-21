// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! The app icon, drawn in code: thin white lines on black, two uprights,
//! two short diagonals and one long diagonal through the middle, which is
//! drawn thicker. The same geometry is in assets/prez.svg.

/// RGBA pixels, `size` x `size`, top row first.
pub fn rgba(size: u32) -> Vec<u8> {
    const SS: u32 = 4; // supersampling per axis
    let n = size as f32;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (mut r, mut g, mut b, mut a) = (0f32, 0f32, 0f32, 0f32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = (x as f32 + (sx as f32 + 0.5) / SS as f32) / n;
                    let py = (y as f32 + (sy as f32 + 0.5) / SS as f32) / n;
                    if let Some((cr, cg, cb)) = sample(px, py) {
                        r += cr;
                        g += cg;
                        b += cb;
                        a += 1.0;
                    }
                }
            }
            let k = (SS * SS) as f32;
            if a > 0.0 {
                out.extend_from_slice(&[(r / a) as u8, (g / a) as u8, (b / a) as u8, (255.0 * a / k) as u8]);
            } else {
                out.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    out
}

/// Thin lines: left and right uprights, and the short diagonals from the
/// top-left and bottom-right corners. The long middle diagonal is thicker.
const THIN: [((f32, f32), (f32, f32)); 4] = [
    ((0.15, 0.295), (0.15, 0.695)),
    ((0.85, 0.295), (0.85, 0.695)),
    ((0.15, 0.295), (0.40, 0.44)),
    ((0.85, 0.695), (0.60, 0.55)),
];
const MIDDLE: ((f32, f32), (f32, f32)) = ((0.15, 0.695), (0.85, 0.295));

/// Color at (x, y) in 0..1, or None outside the shape.
fn sample(x: f32, y: f32) -> Option<(f32, f32, f32)> {
    let (m, rad) = (0.03, 0.2);
    if !in_round_rect(x, y, m, m, 1.0 - m, 1.0 - m, rad) {
        return None;
    }
    let on_middle = seg_dist(x, y, MIDDLE.0, MIDDLE.1) <= 0.034;
    if on_middle || THIN.iter().any(|&(p, q)| seg_dist(x, y, p, q) <= 0.016) {
        return Some((242.0, 244.0, 246.0));
    }
    Some((0.0, 0.0, 0.0))
}

fn seg_dist(x: f32, y: f32, p: (f32, f32), q: (f32, f32)) -> f32 {
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    let t = (((x - p.0) * dx + (y - p.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((x - p.0 - t * dx).powi(2) + (y - p.1 - t * dy).powi(2)).sqrt()
}

fn in_round_rect(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> bool {
    if x < x0 || x > x1 || y < y0 || y > y1 {
        return false;
    }
    // max/min instead of clamp: when r is half the size, rounding can make lo > hi.
    let cx = x.max(x0 + r).min((x1 - r).max(x0 + r));
    let cy = y.max(y0 + r).min((y1 - r).max(y0 + r));
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

/// A Windows .ico file with several sizes (32-bit BMP entries).
pub fn ico() -> Vec<u8> {
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut images: Vec<Vec<u8>> = Vec::new();
    for &s in &sizes {
        let px = rgba(s);
        let mask_row = s.div_ceil(32) * 4;
        let mut img = Vec::new();
        for v in [40u32, s, s * 2] {
            img.extend_from_slice(&v.to_le_bytes());
        }
        img.extend_from_slice(&1u16.to_le_bytes());
        img.extend_from_slice(&32u16.to_le_bytes());
        for v in [0u32, s * s * 4 + mask_row * s, 0, 0, 0, 0] {
            img.extend_from_slice(&v.to_le_bytes());
        }
        for y in (0..s).rev() {
            for x in 0..s {
                let i = ((y * s + x) * 4) as usize;
                img.extend_from_slice(&[px[i + 2], px[i + 1], px[i], px[i + 3]]);
            }
        }
        img.extend(std::iter::repeat_n(0u8, (mask_row * s) as usize));
        images.push(img);
    }
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (s, img) in sizes.iter().zip(&images) {
        let d = if *s >= 256 { 0 } else { *s as u8 };
        out.extend_from_slice(&[d, d, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(img.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += img.len() as u32;
    }
    for img in images {
        out.extend(img);
    }
    out
}
