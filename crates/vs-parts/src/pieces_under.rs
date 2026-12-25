//! Undercarriage pieces: the crawler side frame and centre carbody of an
//! excavator, the track shoes (steel chain and rubber belt), and the lifted
//! wheel parts (tyre, sprocket, idler, roller). Pure mesh, like
//! [`crate::generators`].

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use vs_scene::MeshData;

use crate::custom::CrawlerTrack;
use crate::smooth::{merge, place};

/// How a crawler track's shoes are made.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum TrackStyle {
    /// A steel chain: triple-grouser shoes bolted to links.
    #[default]
    Steel,
    /// A continuous rubber belt with moulded lugs outside and drive lugs
    /// inside (mini excavators, compact track loaders).
    Rubber,
}

// ---------------------------------------------------------------------------
// Mesh helpers

fn quad(m: &mut MeshData, q: [Vec3; 4]) {
    let nrm = (q[1] - q[0])
        .cross(q[3] - q[0])
        .try_normalize()
        .or_else(|| (q[2] - q[1]).cross(q[3] - q[1]).try_normalize())
        .unwrap_or(Vec3::Z);
    let base = m.positions.len() as u32;
    for p in q {
        m.positions.push(p.to_array());
        m.normals.push(nrm.to_array());
    }
    m.indices
        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn area(p: &[Vec2]) -> f32 {
    let n = p.len();
    (0..n).map(|i| p[i].perp_dot(p[(i + 1) % n])).sum::<f32>() * 0.5
}

/// An outline in the X-Z plane (any shape without holes) run along Y from
/// `y0` to `y1`: flat-shaded sides and caps.
fn extrude_y(outline: &[Vec2], y0: f32, y1: f32) -> MeshData {
    let mut o = outline.to_vec();
    if area(&o) < 0.0 {
        o.reverse();
    }
    let n = o.len();
    let mut m = MeshData::default();
    let p = |v: Vec2, y: f32| Vec3::new(v.x, y, v.y);
    for i in 0..n {
        let j = (i + 1) % n;
        // Counter-clockwise in (x, z) seen from -Y: outward is to the right.
        quad(&mut m, [p(o[i], y1), p(o[j], y1), p(o[j], y0), p(o[i], y0)]);
    }
    let tris = crate::profile::triangulate(&o, &[]);
    for (y, ny) in [(y0, -1.0f32), (y1, 1.0)] {
        let base = m.positions.len() as u32;
        for v in &o {
            m.positions.push(p(*v, y).to_array());
            m.normals.push([0.0, ny, 0.0]);
        }
        for t in &tris {
            if ny < 0.0 {
                m.indices.extend([base + t[0], base + t[1], base + t[2]]);
            } else {
                m.indices.extend([base + t[0], base + t[2], base + t[1]]);
            }
        }
    }
    m
}

/// A plain box between two corners, flat-shaded.
fn boxm(lo: Vec3, hi: Vec3) -> MeshData {
    extrude_y(
        &[
            Vec2::new(lo.x, lo.z),
            Vec2::new(hi.x, lo.z),
            Vec2::new(hi.x, hi.z),
            Vec2::new(lo.x, hi.z),
        ],
        lo.y,
        hi.y,
    )
}

// ---------------------------------------------------------------------------
// Track shoes

/// The steel shoe's side profile (x along travel, z out from the loop;
/// origin on the pitch line): plate with three grousers.
fn steel_profile(t: &CrawlerTrack) -> Vec<Vec2> {
    let pitch = t.shoe_pitch as f32;
    let tip = t
        .grouser_height
        .unwrap_or(0.55 * t.shoe_pitch)
        .max(0.3 * t.shoe_pitch) as f32;
    let (v0, v1) = (0.24 * pitch, 0.38 * pitch);
    let mut p = vec![
        Vec2::new(-pitch * 0.5, v0),
        Vec2::new(pitch * 0.5, v0),
        Vec2::new(pitch * 0.5, v1),
    ];
    for c in [0.32f32, 0.0, -0.32] {
        let u = c * pitch;
        p.push(Vec2::new(u + 0.07 * pitch, v1));
        p.push(Vec2::new(u + 0.035 * pitch, tip));
        p.push(Vec2::new(u - 0.035 * pitch, tip));
        p.push(Vec2::new(u - 0.07 * pitch, v1));
    }
    p.push(Vec2::new(-pitch * 0.5, v1));
    p
}

/// Where the two link rails sit across a steel shoe: (inner gap, rail width).
fn link_rails(t: &CrawlerTrack) -> (f32, f32) {
    let (pitch, w) = (t.shoe_pitch as f32, t.shoe_width as f32);
    let link_w = 0.37 * pitch;
    let gap = (w * 0.42).max(0.95 * pitch).min(w - 2.0 * link_w - 0.01);
    (gap, link_w)
}

/// The rubber belt's sizes from the track's: (carcass inner z, carcass outer
/// z, lug tip z).
fn belt_levels(t: &CrawlerTrack) -> (f32, f32, f32) {
    let pitch = t.shoe_pitch as f32;
    let tip = t
        .grouser_height
        .unwrap_or(0.55 * t.shoe_pitch)
        .max(0.3 * t.shoe_pitch) as f32;
    (0.0, (tip - 0.28 * pitch).max(0.4 * tip), tip)
}

/// One shoe in few triangles (at most 600), for the game's drawn track:
/// the same outline as the studio's shoe without bolts, bevels and link
/// eyes. Frame as the studio shoe: X along travel, Y across, Z out from the
/// loop, origin on the pitch line.
pub fn shoe_export(t: &CrawlerTrack) -> MeshData {
    let (pitch, w) = (t.shoe_pitch as f32, t.shoe_width as f32);
    match t.style {
        TrackStyle::Steel => {
            let mut m = extrude_y(&steel_profile(t), -w * 0.5, w * 0.5);
            let (gap, lw) = link_rails(t);
            let rail = 0.26 * pitch;
            for y in [-gap * 0.5 - lw, gap * 0.5] {
                merge(
                    &mut m,
                    boxm(
                        Vec3::new(-pitch * 0.5, y, -rail),
                        Vec3::new(pitch * 0.5, y + lw, 0.245 * pitch),
                    ),
                );
            }
            m
        }
        TrackStyle::Rubber => {
            let (z0, z1, tip) = belt_levels(t);
            let mut m = boxm(
                Vec3::new(-pitch * 0.5, -w * 0.5, z0),
                Vec3::new(pitch * 0.5, w * 0.5, z1),
            );
            // Two staggered tread bars, tapered to the tip.
            for (s, x) in [(1.0f32, -0.25 * pitch), (-1.0, 0.25 * pitch)] {
                let (ya, yb) = (0.03 * w * s, 0.49 * w * s);
                let o = [
                    Vec2::new(x - 0.2 * pitch, z1 - 0.002),
                    Vec2::new(x + 0.2 * pitch, z1 - 0.002),
                    Vec2::new(x + 0.13 * pitch, tip),
                    Vec2::new(x - 0.13 * pitch, tip),
                ];
                merge(&mut m, extrude_y(&o, ya.min(yb), ya.max(yb)));
            }
            // Drive lugs inside, either side of the wheel path.
            let dh = 0.3 * pitch;
            for s in [1.0f32, -1.0] {
                let y = 0.2 * w * s;
                let o = [
                    Vec2::new(-0.22 * pitch, z0 + 0.002),
                    Vec2::new(-0.12 * pitch, z0 - dh),
                    Vec2::new(0.12 * pitch, z0 - dh),
                    Vec2::new(0.22 * pitch, z0 + 0.002),
                ];
                merge(&mut m, extrude_y(&o, y - 0.06 * w, y + 0.06 * w));
            }
            m
        }
    }
}

#[allow(dead_code)]
fn unused() -> (f32, f32, f32, Quat) {
    let _ = place;
    (FRAC_PI_2, PI, TAU, Quat::IDENTITY)
}
