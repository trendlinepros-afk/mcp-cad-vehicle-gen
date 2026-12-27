//! The mark every exported model carries, so a website can tell where it was
//! made (docs/WATERMARK.md; `tools/check-watermark.mjs` reads it).
//!
//! Two marks: a tag in the glTF `asset.extras`, and a pattern in the shape.
//! The pattern is the last bit of every vertex coordinate, set by a hash of
//! the bits above it. That moves a point by less than a thousandth of a
//! millimetre. Elsewhere such bits agree with the hash half of the time;
//! here always. It depends on nothing but the number itself, so corners that
//! meet still meet, and it survives renaming, new paint, cutting parts out,
//! and swapped or mirrored axes. Moving, scaling or compressing the points
//! loses it.
//!
//! It holds nothing about the user, their PC or the project. It is a label,
//! not a proof: the code is public, so it can be removed or imitated.

/// The tag's key and value in the glTF `asset.extras`.
pub const TAG_KEY: &str = "mark";
pub const TAG: &str = "vs1";

/// Coordinates nearer to zero than this are left alone (and not counted).
const MIN: f32 = 1e-4;
/// Fewer different coordinates than this say nothing.
const ENOUGH: usize = 64;
/// Standard deviations above chance that count as marked.
const SURE: f64 = 8.0;

fn wanted(bits: u32) -> u32 {
    let mut h = ((bits & 0x7fff_ffff) >> 1).wrapping_mul(0x9E37_79B1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85EB_CA77);
    h ^= h >> 13;
    (h >> 16) & 1
}

/// The coordinate with its mark.
pub fn mark(v: f32) -> f32 {
    if !v.is_finite() || v.abs() < MIN {
        return v;
    }
    let bits = v.to_bits();
    f32::from_bits((bits & !1) | wanted(bits))
}

/// Mark the coordinates of a mesh.
pub fn mark_points(points: &[[f32; 3]]) -> Vec<[f32; 3]> {
    points.iter().map(|p| p.map(mark)).collect()
}

/// What the pattern says about a model's coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    /// Different coordinates looked at.
    pub checked: usize,
    /// How many carry the bit the hash asks for (half of them by chance).
    pub matching: usize,
    pub marked: bool,
}

/// Look for the pattern. Each different number counts once, since a flat
/// face repeats one many times.
pub fn find(coordinates: impl IntoIterator<Item = f32>) -> Found {
    let mut seen: Vec<u32> = coordinates
        .into_iter()
        .filter(|v| v.is_finite() && v.abs() >= MIN)
        .map(|v| v.to_bits() & 0x7fff_ffff)
        .collect();
    seen.sort_unstable();
    seen.dedup();
    let n = seen.len();
    let matching = seen.iter().filter(|&&b| b & 1 == wanted(b)).count();
    let sigma = (2.0 * matching as f64 - n as f64) / (n.max(1) as f64).sqrt();
    Found {
        checked: n,
        matching,
        marked: n >= ENOUGH && sigma >= SURE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(n: usize) -> Vec<f32> {
        let mut x = 12345u32;
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                (x >> 8) as f32 / 16_777_216.0 * 12.0 - 6.0
            })
            .collect()
    }

    #[test]
    fn a_marked_shape_is_found_and_hardly_moves() {
        let raw = numbers(5000);
        let marked: Vec<f32> = raw.iter().map(|&v| mark(v)).collect();
        for (a, b) in raw.iter().zip(&marked) {
            assert!((a - b).abs() < 1e-6, "{a} {b}");
            assert_eq!(mark(*b), *b, "marking twice changes nothing");
        }
        let f = find(marked.iter().copied());
        assert!(f.marked && f.matching == f.checked, "{f:?}");
        // Mirrored, and half of it mixed into somebody else's model.
        assert!(find(marked.iter().map(|v| -v)).marked);
        assert!(find(marked.iter().take(2500).chain(&raw).copied()).marked);
    }

    #[test]
    fn other_shapes_are_not() {
        for k in [80, 1000, 50_000] {
            let f = find(numbers(k));
            assert!(!f.marked, "{f:?}");
        }
        // Round sizes, as drawn by hand or on a grid.
        let grid = |step: f32| (1..4000).map(move |i| i as f32 * step);
        for step in [0.001, 0.0025, 0.01, 0.0254, 0.125, 1.0] {
            let f = find(grid(step));
            assert!(!f.marked, "{step}: {f:?}");
        }
        assert!(!find([]).marked);
    }

    /// The numbers `tools/check-watermark.mjs` has to agree with.
    #[test]
    fn fixed_values() {
        let got: Vec<u32> = [1.0f32, 0.5, 1.234, 2.5, 3.75, 0.017, 9.81, 100.25]
            .iter()
            .map(|v| wanted(v.to_bits()))
            .collect();
        assert_eq!(got, FIXED);
    }
    const FIXED: [u32; 8] = [1, 1, 0, 1, 1, 0, 0, 0];
}
