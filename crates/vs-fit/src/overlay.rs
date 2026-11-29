//! Comparison images: the photo with the model's silhouette edge drawn on
//! it, and per-pixel agreement colouring.

use crate::mask::Mask;

/// Photo (RGB) with mismatch tinting: model-only pixels blue, photo-only
/// pixels red, and the model's outline in white.
pub fn agreement(photo_rgb: &[u8], photo_mask: &Mask, model: &Mask) -> Vec<u8> {
    let (w, h) = (model.width, model.height);
    let mut out = photo_rgb.to_vec();
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            let (p, m) = (photo_mask.get(x, y), model.get(x, y));
            let tint: Option<[u8; 3]> = match (p, m) {
                (true, false) => Some([230, 40, 40]),
                (false, true) => Some([40, 90, 240]),
                _ => None,
            };
            if let Some(c) = tint {
                for k in 0..3 {
                    out[i + k] = ((out[i + k] as u16 + c[k] as u16 * 2) / 3) as u8;
                }
            }
            let edge = m
                && (x == 0
                    || y == 0
                    || x + 1 == w
                    || y + 1 == h
                    || !model.get(x - 1, y)
                    || !model.get(x + 1, y)
                    || !model.get(x, y - 1)
                    || !model.get(x, y + 1));
            if edge {
                out[i..i + 3].copy_from_slice(&[255, 255, 255]);
            }
        }
    }
    out
}

/// Two RGB images of equal height placed side by side.
pub fn side_by_side(a: &[u8], b: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * 2 * height * 3) as usize);
    let row = (width * 3) as usize;
    for y in 0..height as usize {
        out.extend_from_slice(&a[y * row..(y + 1) * row]);
        out.extend_from_slice(&b[y * row..(y + 1) * row]);
    }
    out
}
