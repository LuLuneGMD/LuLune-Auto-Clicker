//! Window and tray icons re-tinted with the user's accent colour.
//!
//! The logo is drawn with flat colours (background #16191f, accent #2fd46b),
//! so each pixel can be split into "how much accent over the background" and
//! rebuilt with another accent, anti-aliasing included.

use tauri::image::Image;

const BASE_PNG: &[u8] = include_bytes!("../icons/128x128.png");
const BG: [f32; 3] = [22.0, 25.0, 31.0];
const ACCENT: [f32; 3] = [47.0, 212.0, 107.0];

pub fn parse_hex(color: &str) -> Option<[u8; 3]> {
    let hex = color.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

pub fn base() -> Image<'static> {
    Image::from_bytes(BASE_PNG).expect("embedded icon is a valid PNG").to_owned()
}

pub fn tinted(accent: [u8; 3]) -> Image<'static> {
    let image = base();
    let (width, height) = (image.width(), image.height());
    let mut rgba = image.rgba().to_vec();
    let axis = [ACCENT[0] - BG[0], ACCENT[1] - BG[1], ACCENT[2] - BG[2]];
    let axis_len2 = axis.iter().map(|v| v * v).sum::<f32>();
    let target = [f32::from(accent[0]), f32::from(accent[1]), f32::from(accent[2])];
    for px in rgba.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let d = [f32::from(px[0]) - BG[0], f32::from(px[1]) - BG[1], f32::from(px[2]) - BG[2]];
        let t = (d[0] * axis[0] + d[1] * axis[1] + d[2] * axis[2]) / axis_len2;
        let residual = (0..3).map(|i| (d[i] - t * axis[i]).powi(2)).sum::<f32>().sqrt();
        if t > 0.06 && t <= 1.08 && residual < 22.0 {
            for i in 0..3 {
                px[i] = (BG[i] + t.min(1.0) * (target[i] - BG[i])).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Image::new_owned(rgba, width, height)
}

/// A green dot in the bottom-right corner, ringed so it reads on any taskbar.
pub fn with_running_badge(image: &Image<'_>) -> Image<'static> {
    const DOT: [f32; 3] = [47.0, 212.0, 107.0];
    const RING: [f32; 3] = [16.0, 19.0, 24.0];
    let (width, height) = (image.width(), image.height());
    let mut rgba = image.rgba().to_vec();
    let size = width.min(height) as f32;
    let (radius, ring) = (size * 0.24, size * 0.07);
    let (cx, cy) = (width as f32 - radius - ring, height as f32 - radius - ring);
    for (i, px) in rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i as u32 % width) as f32 + 0.5, (i as u32 / width) as f32 + 0.5);
        let distance = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        // One-pixel soft edges.
        let ring_cover = (radius + ring - distance + 0.5).clamp(0.0, 1.0);
        let dot_cover = (radius - distance + 0.5).clamp(0.0, 1.0);
        if ring_cover <= 0.0 {
            continue;
        }
        for c in 0..3 {
            let under = f32::from(px[c]) * (1.0 - ring_cover) + RING[c] * ring_cover;
            px[c] = (under * (1.0 - dot_cover) + DOT[c] * dot_cover).round() as u8;
        }
        px[3] = px[3].max((ring_cover * 255.0).round() as u8);
    }
    Image::new_owned(rgba, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_pixels_follow_the_new_colour() {
        let red = tinted([220, 40, 40]);
        let base = base();
        let mut changed = 0;
        for (a, b) in base.rgba().chunks_exact(4).zip(red.rgba().chunks_exact(4)) {
            if a != b {
                changed += 1;
                assert!(b[0] > b[1], "re-tinted pixels lean red");
            }
        }
        assert!(changed > 50);
        assert_eq!(parse_hex("#2fd46b"), Some([47, 212, 107]));
        assert_eq!(parse_hex("2fd46b"), None);
    }

    #[test]
    fn running_badge_marks_the_corner_only() {
        let plain = base();
        let badged = with_running_badge(&plain);
        let (w, h) = (plain.width() as usize, plain.height() as usize);
        let at = |img: &Image<'_>, x: usize, y: usize| img.rgba()[(y * w + x) * 4..][..4].to_vec();
        let spot = (w as f32 * 0.7) as usize;
        let corner = at(&badged, spot, h - (w - spot));
        assert!(corner[1] > 180 && corner[0] < 90, "the dot is green: {corner:?}");
        assert_eq!(at(&plain, w / 4, h / 4), at(&badged, w / 4, h / 4), "the rest is untouched");
    }
}
