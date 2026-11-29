//! Hash-based noise: value noise, fBm and cellular (Worley) noise.
//! Deterministic, no tables, cheap enough to run per texel.

use glam::{Vec2, Vec3};

#[inline]
pub fn hash3(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f)
        ^ seed.wrapping_mul(0x1656_67b1);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    h
}

/// 0..1 from a hash.
#[inline]
pub fn unit(h: u32) -> f32 {
    (h & 0x00ff_ffff) as f32 / 16_777_215.0
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Smooth value noise in 0..1.
pub fn value3(p: Vec3, seed: u32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let u = Vec3::new(fade(f.x), fade(f.y), fade(f.z));
    let c = |dx, dy, dz| unit(hash3(x + dx, y + dy, z + dz, seed));
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = lerp(c(0, 0, 0), c(1, 0, 0), u.x);
    let x10 = lerp(c(0, 1, 0), c(1, 1, 0), u.x);
    let x01 = lerp(c(0, 0, 1), c(1, 0, 1), u.x);
    let x11 = lerp(c(0, 1, 1), c(1, 1, 1), u.x);
    lerp(lerp(x00, x10, u.y), lerp(x01, x11, u.y), u.z)
}

pub fn value2(p: Vec2, seed: u32) -> f32 {
    value3(p.extend(0.37), seed)
}

/// Fractal noise, 0..1, `octaves` layers halving in size.
pub fn fbm3(p: Vec3, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm, mut q) = (0.0, 0.5, 0.0, p);
    for o in 0..octaves {
        sum += value3(q, seed.wrapping_add(o * 101)) * amp;
        norm += amp;
        amp *= 0.5;
        q = q * 2.03 + Vec3::splat(17.1);
    }
    sum / norm
}

pub fn fbm2(p: Vec2, octaves: u32, seed: u32) -> f32 {
    fbm3(p.extend(0.71), octaves, seed)
}

/// Cellular noise in 2D: (distance to nearest feature point, distance to
/// the second nearest, cell id of the nearest).
pub fn worley2(p: Vec2, seed: u32) -> (f32, f32, u32) {
    let i = p.floor();
    let (mut d1, mut d2, mut id) = (9.0f32, 9.0f32, 0u32);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (i.x as i32 + dx, i.y as i32 + dy);
            let h = hash3(cx, cy, 0, seed);
            let fp = Vec2::new(cx as f32 + unit(h), cy as f32 + unit(h.rotate_left(11)));
            let d = fp.distance(p);
            if d < d1 {
                d2 = d1;
                d1 = d;
                id = h;
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    (d1, d2, id)
}

/// Cellular noise in 3D: distance to the nearest feature point and its id.
pub fn worley3(p: Vec3, seed: u32) -> (f32, f32, u32) {
    let i = p.floor();
    let (mut d1, mut d2, mut id) = (9.0f32, 9.0f32, 0u32);
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (cx, cy, cz) = (i.x as i32 + dx, i.y as i32 + dy, i.z as i32 + dz);
                let h = hash3(cx, cy, cz, seed);
                let fp = Vec3::new(
                    cx as f32 + unit(h),
                    cy as f32 + unit(h.rotate_left(11)),
                    cz as f32 + unit(h.rotate_left(22)),
                );
                let d = fp.distance(p);
                if d < d1 {
                    d2 = d1;
                    d1 = d;
                    id = h;
                } else if d < d2 {
                    d2 = d;
                }
            }
        }
    }
    (d1, d2, id)
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_in_range_and_deterministic() {
        for i in 0..200 {
            let p = Vec3::new(i as f32 * 0.37, i as f32 * -0.11, i as f32 * 0.07);
            let v = fbm3(p, 4, 7);
            assert!((0.0..=1.0).contains(&v));
            assert_eq!(v, fbm3(p, 4, 7));
            let (d1, d2, _) = worley2(p.truncate(), 3);
            assert!(d1 <= d2);
        }
    }
}
