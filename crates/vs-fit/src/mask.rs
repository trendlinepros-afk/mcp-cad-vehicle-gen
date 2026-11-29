//! Machine masks and silhouette overlap.

/// A boolean mask, row-major.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    pub data: Vec<bool>,
}

impl Mask {
    pub fn get(&self, x: u32, y: u32) -> bool {
        self.data[(y * self.width + x) as usize]
    }

    pub fn count(&self) -> usize {
        self.data.iter().filter(|&&b| b).count()
    }

    /// Mask from an RGBA render whose background was cleared to transparent black.
    pub fn from_alpha(rgba: &[u8], width: u32, height: u32) -> Mask {
        Mask {
            width,
            height,
            data: rgba.chunks_exact(4).map(|p| p[3] > 127).collect(),
        }
    }

    /// Nearest-neighbour resize (to compare masks of different sizes).
    pub fn resized(&self, width: u32, height: u32) -> Mask {
        let mut data = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                let sx = (x as u64 * self.width as u64 / width as u64) as u32;
                let sy = (y as u64 * self.height as u64 / height as u64) as u32;
                data.push(self.get(sx, sy));
            }
        }
        Mask {
            width,
            height,
            data,
        }
    }
}

/// Intersection over union of two masks of the same size.
pub fn iou(a: &Mask, b: &Mask) -> f64 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let (mut inter, mut union) = (0usize, 0usize);
    for (x, y) in a.data.iter().zip(&b.data) {
        inter += (*x && *y) as usize;
        union += (*x || *y) as usize;
    }
    if union == 0 {
        1.0
    } else {
        inter as f64 / union as f64
    }
}

fn rgb_to_hsv(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let s = if max > 0.0 { (max - min) / max } else { 0.0 };
    (0.0, s, max)
}

/// Estimate the machine mask in a studio-style photo or render: the
/// background is learnt from the image border; machine pixels differ from it
/// in colour, or are much darker than any shadow. A first pass for clean
/// backgrounds: busy real-world photos get a segmentation model.
pub fn photo_mask(rgb: &[u8], width: u32, height: u32) -> Mask {
    let px = |x: u32, y: u32| {
        let i = ((y * width + x) * 3) as usize;
        (
            rgb[i] as f64 / 255.0,
            rgb[i + 1] as f64 / 255.0,
            rgb[i + 2] as f64 / 255.0,
        )
    };
    // Background model per row: the border colour on the left and right edges
    // (studio backdrops shade vertically).
    let band = (width / 40).max(2);
    let row_bg: Vec<(f64, f64, f64)> = (0..height)
        .map(|y| {
            let mut acc = (0.0, 0.0, 0.0);
            let mut n = 0.0;
            for x in (0..band).chain(width - band..width) {
                let p = px(x, y);
                acc = (acc.0 + p.0, acc.1 + p.1, acc.2 + p.2);
                n += 1.0;
            }
            (acc.0 / n, acc.1 / n, acc.2 / n)
        })
        .collect();
    let mut data = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        let bg = row_bg[y as usize];
        let (_, bs, bv) = rgb_to_hsv(bg.0, bg.1, bg.2);
        for x in 0..width {
            let p = px(x, y);
            let (_, s, v) = rgb_to_hsv(p.0, p.1, p.2);
            // Chromatic difference from the backdrop (paint, rust, glass tint).
            let chroma =
                s > bs + 0.22 && (p.0 - bg.0).abs() + (p.1 - bg.1).abs() + (p.2 - bg.2).abs() > 0.2;
            // Very dark: tracks, black paint, tyres (shadows stay lighter).
            let dark = v < bv * 0.4;
            // Much brighter: chrome and lit glass.
            let bright = v > (bv + 0.25).min(0.97) && s < 0.25;
            data.push(chroma || dark || bright);
        }
    }
    let mask = Mask {
        width,
        height,
        data,
    };
    clean(&mask)
}

/// Remove speckle: a pixel is kept if most of its 3x3 neighbourhood agrees.
fn clean(m: &Mask) -> Mask {
    let mut data = m.data.clone();
    for y in 1..m.height.saturating_sub(1) {
        for x in 1..m.width.saturating_sub(1) {
            let mut n = 0;
            for dy in 0..3 {
                for dx in 0..3 {
                    n += m.get(x + dx - 1, y + dy - 1) as u32;
                }
            }
            data[(y * m.width + x) as usize] = n >= 5;
        }
    }
    Mask { data, ..*m }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iou_basics() {
        let a = Mask {
            width: 2,
            height: 1,
            data: vec![true, false],
        };
        let b = Mask {
            width: 2,
            height: 1,
            data: vec![true, true],
        };
        assert_eq!(iou(&a, &a), 1.0);
        assert_eq!(iou(&a, &b), 0.5);
    }

    #[test]
    fn finds_a_yellow_block_on_grey_and_ignores_its_shadow() {
        let (w, h) = (60u32, 40u32);
        let mut rgb = vec![120u8; (w * h * 3) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 3) as usize;
                if (20..40).contains(&x) && (10..30).contains(&y) {
                    rgb[i..i + 3].copy_from_slice(&[230, 180, 20]); // machine
                } else if (40..55).contains(&x) && (25..35).contains(&y) {
                    rgb[i..i + 3].copy_from_slice(&[75, 75, 78]); // shadow
                }
            }
        }
        let m = photo_mask(&rgb, w, h);
        assert!(m.get(30, 20));
        assert!(!m.get(47, 30), "shadow counted as machine");
        assert!(!m.get(5, 5));
        let truth = Mask {
            width: w,
            height: h,
            data: (0..w * h)
                .map(|i| (20..40).contains(&(i % w)) && (10..30).contains(&(i / w)))
                .collect(),
        };
        assert!(iou(&m, &truth) > 0.9);
    }
}
