//! How each kind of surface looks, texel by texel: a real scanned texture
//! from the library (tinted to the material's colour) under procedural
//! layers driven by the baked geometry: edge wear through paint to primer
//! and steel, rust, dirt in cavities, dust on top faces, mud low down,
//! stitched seams on upholstery, boot prints on the floor mat, a lit
//! display on screens.

use glam::{Vec2, Vec3};
use vs_scene::{Finish, Layers};

use crate::library::{luminance, LibTexture, Sample};
use crate::noise::{fbm3, hash3, smoothstep, unit, value2, worley2};

fn fbm2(p: Vec2, seed: u32) -> f32 {
    crate::noise::fbm2(p, 4, seed)
}

/// Everything the baker knows about one texel.
#[derive(Debug, Clone, Copy)]
pub struct Ctx {
    /// Object-space position (metres), for noise that sticks to the part.
    pub p: Vec3,
    /// World position and normal in the default pose.
    pub pw: Vec3,
    pub nw: Vec3,
    /// Flat pattern coordinates on the surface (metres).
    pub q: Vec2,
    /// Direction along the nearest chart border (unit, in `q` space).
    pub border_dir: Vec2,
    /// Distance to the nearest chart border (metres): seams.
    pub border: f32,
    /// Distance to the nearest sharp convex edge (metres).
    pub edge: f32,
    /// Ambient occlusion, small radius (cavities) and large (under parts).
    pub ao: f32,
    pub ao_far: f32,
    /// Rubbed by soil and rock (0..1), and the point across, up from and
    /// along the scratches (metres).
    pub rub: f32,
    pub rub_c: Vec3,
    /// How close the nearest wheel, track or wet drum throws mud (0..1).
    pub splash: f32,
    /// How close the nearest greased pin is (0..1).
    pub grease: f32,
    /// Position inside this chart's box, 0..1 (+y up), and the box size.
    pub chart_uv: Vec2,
    pub chart_size: Vec2,
    /// Machine scale (1 = 20 t class) and ground height.
    pub scale: f32,
    /// Size of one texel on the surface (metres): no detail finer than ~2
    /// texels is drawn, so nothing aliases into jagged lines.
    pub texel: f32,
}

/// The material's settings after the texture step.
pub struct Recipe<'a> {
    pub finish: Finish,
    /// Linear base colour.
    pub color: Vec3,
    pub rough: f32,
    pub metal: f32,
    pub wear: f32,
    pub layers: Layers,
    pub condition: f32,
    pub base: Option<&'a LibTexture>,
    pub tile: f32,
    pub rust: Option<&'a LibTexture>,
    pub mud: Option<&'a LibTexture>,
    pub seed: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct Texel {
    /// Linear albedo.
    pub albedo: Vec3,
    pub rough: f32,
    pub metal: f32,
    /// Surface relief (metres) for the normal map.
    pub height: f32,
    /// Tangent-space detail normal from the library texture.
    pub detail: Vec3,
    pub ao: f32,
    /// 0..1: how much of this texel glows (screens).
    pub glow: f32,
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn sample(t: Option<&LibTexture>, q: Vec2, tile: f32) -> Option<Sample> {
    t.map(|t| t.sample(q / tile))
}

/// Library (or procedural) colour re-tinted to `color`, keeping its
/// light/dark detail; `mean`: the pattern's mean luminance.
fn tinted(color: Vec3, s: &Option<Sample>, mean: f32, strength: f32) -> Vec3 {
    match s {
        Some(s) => {
            let detail = (luminance(s.color) / mean.max(1e-3)).clamp(0.3, 2.2);
            color * lerp(1.0, detail, strength)
        }
        None => color,
    }
}

/// The app's own surface patterns, used when no library texture is chosen
/// (always, with own textures): a height field per finish, its normal from
/// the slope, faded out where a texel is too coarse to show it. Returns the
/// sample and its mean luminance.
pub fn procedural(finish: Finish, q: Vec2, texel: f32, seed: u32) -> Option<(Sample, f32)> {
    // Height (0..1) and the size of the pattern's smallest feature (m).
    let h = |q: Vec2| -> Option<(f32, f32)> {
        Some(match finish {
            // Woven seat cloth: over-under yarns, 1.6 mm pitch, with fibre fuzz.
            Finish::Fabric => {
                let p = 0.0016;
                let (u, v) = (q.x / p, q.y / p);
                let (iu, iv) = (u.floor() as i32, v.floor() as i32);
                let over = (iu + iv).rem_euclid(2) == 0;
                let (fu, fv) = (u.fract(), v.fract());
                let yarn = |f: f32| (std::f32::consts::PI * f).sin();
                let w = if over { yarn(fv) } else { yarn(fu) };
                (0.35 + 0.55 * w + 0.1 * value2(q * 2500.0, seed), p)
            }
            // Pebble-grained vinyl/leather: cells about 1.2 mm.
            Finish::Leather => {
                let (d1, d2, _) = worley2(q / 0.0012, seed);
                (smoothstep(0.0, 0.25, d2 - d1), 0.0012)
            }
            // Raised lugs in a herringbone of diamonds, 30 mm apart.
            Finish::TreadPlate => {
                let s = 0.03;
                let c = (q / s).floor();
                let f = q / s - c - Vec2::splat(0.5);
                let turn = (c.x as i32 + c.y as i32).rem_euclid(2) == 0;
                let a = if turn { 0.785 } else { -0.785 };
                let (sn, cs) = (a as f32).sin_cos();
                let r = Vec2::new(f.x * cs - f.y * sn, f.x * sn + f.y * cs);
                // A lug: long thin lozenge with rounded flanks.
                let d = (r.x.abs() / 0.42 + r.y.abs() / 0.11).min(2.0);
                (1.0 - smoothstep(0.85, 1.0, d), 0.004)
            }
            // Sand-cast iron: pitted, slightly lumpy.
            Finish::CastIron => {
                let (d1, _, id) = worley2(q / 0.0025, seed);
                let pit = (1.0 - smoothstep(0.0, 0.35, d1)) * (unit(id) < 0.35) as i32 as f32;
                (0.6 + 0.3 * fbm2(q * 300.0, seed) - 0.45 * pit, 0.0025)
            }
            // Moulded rubber and plastic: fine stipple.
            Finish::Rubber | Finish::Plastic => (value2(q * 1400.0, seed), 0.0007),
            // Mill-scale and grinding marks on bare steel.
            Finish::BareSteel => (
                0.5 + 0.35 * fbm2(Vec2::new(q.x * 40.0, q.y * 900.0), seed),
                0.0011,
            ),
            _ => return None,
        })
    };
    let (h0, feature) = h(q)?;
    // Too fine for this texel: flat.
    let show = smoothstep(1.0, 2.5, feature / texel.max(1e-6));
    let e = (texel * 0.5).max(feature * 0.15);
    let hx = h(q + Vec2::new(e, 0.0))?.0;
    let hy = h(q + Vec2::new(0.0, e))?.0;
    let relief = match finish {
        Finish::TreadPlate => 0.004,
        Finish::Fabric => 0.0006,
        Finish::CastIron => 0.0005,
        _ => 0.0002,
    } * show;
    let normal = Vec3::new(-(hx - h0) / e * relief, -(hy - h0) / e * relief, 1.0).normalize();
    let shade = 1.0 + (h0 - 0.5) * 0.35 * show;
    let color = Vec3::splat(0.5 * shade);
    let rough = match finish {
        Finish::TreadPlate => Some(lerp(0.75, 0.4, h0 * show)),
        Finish::CastIron => Some(0.82 + 0.1 * (1.0 - h0)),
        _ => None,
    };
    Some((
        Sample {
            color,
            normal,
            rough,
            ao: lerp(1.0, 0.75 + 0.25 * h0, show),
            disp: lerp(0.5, h0, show),
            metal: None,
        },
        0.5,
    ))
}

/// Distance-to-edge wear mask with a broken, chipped border.
fn edge_wear(ctx: &Ctx, reach: f32, seed: u32) -> f32 {
    let n = fbm3(ctx.p * 38.0, 4, seed);
    let r = reach * (0.35 + 1.3 * n);
    // Never thinner than a few texels; fade out where it would be.
    let min_r = 3.0 * ctx.texel;
    let fade = (r / min_r).min(1.0);
    let r = r.max(min_r);
    (1.0 - smoothstep(r * 0.4, r, ctx.edge)) * fade
}

/// Stitched seam near chart borders: (groove depth 0..1, stitch 0..1).
fn seam(ctx: &Ctx) -> (f32, f32) {
    let groove = 1.0 - smoothstep(0.0, 0.004, ctx.border);
    let row = |d: f32| 1.0 - smoothstep(0.0004, 0.0009, (ctx.border - d).abs());
    let along = ctx.q.dot(ctx.border_dir);
    let dash = |phase: f32| {
        let t = ((along + phase) / 0.0055).rem_euclid(1.0);
        smoothstep(0.08, 0.16, t) * (1.0 - smoothstep(0.62, 0.7, t))
    };
    let stitch = (row(0.007) * dash(0.0)).max(row(0.0125) * dash(0.0027));
    (groove, stitch)
}

/// Boot prints on a floor: 0..1 dirt deposit.
fn footprints(q: Vec2, density: f32, seed: u32) -> f32 {
    let cell = 0.34;
    let c = (q / cell).floor();
    let mut best = 0.0f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (c.x as i32 + dx, c.y as i32 + dy);
            let h = hash3(cx, cy, 7, seed);
            if unit(h) > density {
                continue;
            }
            let centre = (Vec2::new(cx as f32, cy as f32)
                + Vec2::new(unit(h.rotate_left(5)), unit(h.rotate_left(13))))
                * cell;
            let ang = unit(h.rotate_left(21)) * std::f32::consts::TAU;
            let (s, co) = ang.sin_cos();
            let d = q - centre;
            let l = Vec2::new(d.x * co + d.y * s, -d.x * s + d.y * co);
            // Sole: an ellipse with a narrower waist; lugs inside.
            let len = l.y / 0.15;
            let width = 0.05 * (1.0 - 0.25 * (1.0 - (len * 1.3).abs().min(1.0)).powi(2));
            let inside = 1.0 - smoothstep(0.85, 1.0, len * len + (l.x / width).powi(2));
            if inside <= 0.0 {
                continue;
            }
            let lug = {
                let g = Vec2::new(l.x / 0.012, l.y / 0.016);
                let f = g - g.floor() - Vec2::splat(0.5);
                1.0 - smoothstep(0.25, 0.35, f.x.abs().max(f.y.abs()))
            };
            let fade = 0.35 + 0.65 * unit(h.rotate_left(27));
            best = best.max(inside * (0.35 + 0.65 * lug) * fade);
        }
    }
    best
}

/// The machine's display: a generic, brand-free monitor page.
fn screen(uv: Vec2) -> (Vec3, f32) {
    let inset = 0.06;
    let inside = uv.x > inset && uv.x < 1.0 - inset && uv.y > inset && uv.y < 1.0 - inset;
    if !inside {
        return (Vec3::splat(0.02), 0.0);
    }
    let s = (uv - Vec2::splat(inset)) / (1.0 - 2.0 * inset);
    let mut c = mix(
        Vec3::new(0.01, 0.018, 0.035),
        Vec3::new(0.02, 0.04, 0.07),
        s.y,
    );
    // Top status bar with small indicator blocks.
    if s.y > 0.88 {
        c = Vec3::new(0.03, 0.05, 0.08);
        for i in 0..6 {
            let x0 = 0.04 + i as f32 * 0.07;
            if s.x > x0 && s.x < x0 + 0.045 && s.y > 0.91 && s.y < 0.97 {
                c = if i == 2 {
                    Vec3::new(0.05, 0.4, 0.08)
                } else {
                    Vec3::new(0.25, 0.3, 0.35)
                };
            }
        }
        if s.x > 0.78 && s.x < 0.96 && s.y > 0.91 && s.y < 0.97 {
            c = Vec3::new(0.5, 0.55, 0.6);
        }
    }
    // Two round gauges.
    for (cx, val, col) in [
        (0.22, 0.7, Vec3::new(0.9, 0.55, 0.05)),
        (0.55, 0.35, Vec3::new(0.15, 0.6, 0.95)),
    ] {
        let d = (s - Vec2::new(cx, 0.55)) * Vec2::new(1.0, 0.75);
        let r = d.length();
        let a = d.y.atan2(d.x); // -pi..pi, arc from 210 to -30 degrees
        let t = (std::f32::consts::PI * 7.0 / 6.0
            - a.rem_euclid(std::f32::consts::TAU)
                .min(std::f32::consts::PI * 7.0 / 6.0 + 0.001))
            / (std::f32::consts::PI * 4.0 / 3.0);
        let on_arc = (r - 0.14).abs() < 0.012
            && (!(-std::f32::consts::PI * 5.0 / 6.0..=-std::f32::consts::FRAC_PI_6).contains(&a)
                || a > 0.0);
        if on_arc {
            c = if (0.0..=val).contains(&t) {
                col
            } else {
                Vec3::splat(0.12)
            };
        }
        // Needle.
        let na = std::f32::consts::PI * 7.0 / 6.0 - val * std::f32::consts::PI * 4.0 / 3.0;
        let dir = Vec2::new(na.cos(), na.sin());
        let along = d.dot(dir);
        let off = (d - dir * along).length();
        if along > 0.0 && along < 0.12 && off < 0.006 {
            c = Vec3::new(0.95, 0.95, 0.95);
        }
        if r < 0.018 {
            c = Vec3::splat(0.6);
        }
    }
    // Bar graph and a column of soft keys on the right.
    for i in 0..5 {
        let x0 = 0.08 + i as f32 * 0.09;
        let h = 0.1 + 0.12 * unit(hash3(i, 3, 1, 9));
        if s.x > x0 && s.x < x0 + 0.05 && s.y > 0.1 && s.y < 0.1 + h {
            c = Vec3::new(0.1, 0.65, 0.25);
        }
    }
    for i in 0..5 {
        let y0 = 0.12 + i as f32 * 0.15;
        if s.x > 0.82 && s.x < 0.96 && s.y > y0 && s.y < y0 + 0.1 {
            c = Vec3::new(0.12, 0.16, 0.22);
            if (s.x - 0.89).abs() < 0.03 && (s.y - (y0 + 0.05)).abs() < 0.012 {
                c = Vec3::splat(0.75);
            }
        }
    }
    // Text-like rows.
    if s.x > 0.08 && s.x < 0.5 && s.y > 0.3 && s.y < 0.36 {
        let k = ((s.x - 0.08) / 0.025).floor() as i32;
        if unit(hash3(k, 5, 2, 4)) > 0.3 && ((s.x - 0.08) / 0.025).fract() < 0.75 {
            c = Vec3::splat(0.6);
        }
    }
    (c, 1.0)
}

/// Shade one texel.
pub fn shade(r: &Recipe, ctx: &Ctx) -> Texel {
    let c = r.condition.clamp(0.0, 1.0);
    let l = &r.layers;
    let wear = r.wear.clamp(0.0, 1.0);
    let up = ctx.nw.z.max(0.0);
    let vertical = 1.0 - ctx.nw.z.abs();
    let low = 1.0 - smoothstep(0.15 * ctx.scale, 1.3 * ctx.scale, ctx.pw.z);
    // The library texture, or the app's own pattern for this finish.
    let (base_s, mean) = match r.base {
        Some(b) => (sample(Some(b), ctx.q, r.tile), b.mean_lum),
        None => match procedural(r.finish, ctx.q, ctx.texel, r.seed) {
            Some((s, m)) => (Some(s), m),
            None => (None, 0.5),
        },
    };
    let mut t = Texel {
        albedo: r.color,
        rough: r.rough,
        metal: r.metal,
        height: 0.0,
        detail: Vec3::Z,
        ao: ctx.ao,
        glow: 0.0,
    };
    let lib_rough = |s: &Option<Sample>, fallback: f32, k: f32| {
        s.and_then(|s| s.rough)
            .map(|v| lerp(fallback, v, k))
            .unwrap_or(fallback)
    };
    let detail = |s: &Option<Sample>, k: f32| {
        s.map(|s| Vec3::new(s.normal.x * k, s.normal.y * k, s.normal.z).normalize())
            .unwrap_or(Vec3::Z)
    };

    match r.finish {
        Finish::Paint => {
            t.albedo = tinted(r.color, &base_s, mean, 0.18);
            t.rough = lib_rough(&base_s, r.rough, 0.25);
            t.detail = detail(&base_s, 0.35);
            // Orange peel.
            t.height += (value2(ctx.q * 900.0, r.seed) - 0.5) * 0.00002;
            // Edge wear and impact chips through the paint.
            // Only some stretches of an edge are chipped, more as it ages.
            let along = crate::noise::fbm3(ctx.p * 9.0, 3, r.seed ^ 41);
            let exposed = smoothstep(0.66 - 0.28 * c, 0.8 - 0.26 * c, along);
            let edges = edge_wear(ctx, 0.001 + 0.007 * c, r.seed)
                * exposed
                * l.chips
                * (0.5 + 1.2 * c)
                * (0.5 + wear);
            // Stone strikes: rare, mostly low down and on the front.
            let (d1, _, id) = worley2(ctx.q * 28.0, r.seed ^ 77);
            let odds = (0.002 + 0.03 * c * wear) * (0.25 + 2.5 * low);
            let impact = (1.0 - smoothstep(0.04, 0.08 + 0.14 * unit(id), d1))
                * (unit(id.rotate_left(9)) < odds) as i32 as f32
                * l.chips;
            let chip = (edges + impact).clamp(0.0, 1.0);
            let breakup = fbm2(ctx.q * 140.0, r.seed ^ 3);
            let primer = smoothstep(0.25, 0.4, chip * (0.6 + breakup));
            let bare = smoothstep(0.55, 0.75, chip * (0.5 + breakup));
            t.albedo = mix(t.albedo, Vec3::new(0.09, 0.085, 0.08), primer);
            t.rough = lerp(t.rough, 0.6, primer);
            let steel = Vec3::new(0.32, 0.31, 0.3) * (0.85 + 0.3 * fbm2(ctx.q * 300.0, r.seed));
            t.albedo = mix(t.albedo, steel, bare);
            t.metal = lerp(t.metal, 0.9, bare);
            t.rough = lerp(t.rough, 0.35, bare);
            t.height -= primer * 0.00008 + bare * 0.00012;
            // Fine scratches where things rub: hairline, soft-edged, lighter
            // than the paint (they expose primer and polished steel), and
            // only in a few patches on lower, exposed surfaces.
            let ang = (value2(ctx.q * 2.0, r.seed) - 0.5) * 1.2;
            let (s, co) = ang.sin_cos();
            let line = (ctx.q.x * s + ctx.q.y * co) * 180.0 + fbm2(ctx.q * 6.0, r.seed) * 7.0;
            let width = 0.025;
            let d = (line.fract() - 0.5).abs();
            let hair = 1.0 - smoothstep(width * 0.3, width, d);
            let patch = smoothstep(0.72, 0.9, fbm2(ctx.q * 4.0, r.seed ^ 11)) * (0.4 + 0.6 * low);
            let scratch = (hair * patch * l.streaks * (0.15 + 0.6 * c)).clamp(0.0, 0.6);
            let lighter = t.albedo * 0.55 + Vec3::new(0.2, 0.2, 0.19);
            t.albedo = mix(t.albedo, lighter, scratch);
            t.rough = lerp(t.rough, 0.3, scratch);
            t.height -= scratch * 0.00002;
            // Rust in bare spots, bleeding down.
            let rust_s = sample(r.rust, ctx.q, 0.8);
            let rust_col = rust_s
                .map(|s| s.color)
                .unwrap_or(Vec3::new(0.25, 0.09, 0.03));
            let bleed = fbm3(
                Vec3::new(ctx.pw.x * 30.0, ctx.pw.y * 30.0, ctx.pw.z * 3.0),
                4,
                r.seed ^ 5,
            );
            let rust = ((bare * smoothstep(0.3, 0.8, c) * 1.3)
                + edges * vertical * smoothstep(0.55, 0.9, bleed) * smoothstep(0.5, 1.0, c) * 0.5)
                * l.rust;
            t.albedo = mix(t.albedo, rust_col, rust.clamp(0.0, 0.95));
            t.metal *= 1.0 - rust.clamp(0.0, 1.0);
            t.rough = lerp(t.rough, 0.9, rust);
            // Scraped by the ground: streaks of bare steel along the way
            // the part cuts, solid at the edge, broken further back.
            if ctx.rub > 0.0 {
                let s = ctx.rub_c;
                // Broad scoured areas with soft borders, thinning paint in
                // between, and single scratches running out of them.
                let fine = fbm3(
                    Vec3::new(s.x * 70.0, s.y * 70.0, s.z * 11.0),
                    4,
                    r.seed ^ 51,
                );
                let broad = fbm3(Vec3::new(s.x * 3.2, s.y * 3.2, s.z * 2.4), 4, r.seed ^ 52);
                let aged = smoothstep(0.02, 0.35, c) * (0.8 + 0.35 * wear) * l.chips.min(1.3);
                let on = smoothstep(0.0, 0.1, l.chips);
                let mottle = fbm3(
                    Vec3::new(s.x * 21.0, s.y * 21.0, s.z * 17.0),
                    4,
                    r.seed ^ 56,
                );
                let worn = ctx.rub * aged * 1.6
                    + (broad - 0.5) * 0.75
                    + (mottle - 0.5) * 0.42
                    + (fine - 0.5) * 0.1;
                let score = {
                    let g = fbm3(
                        Vec3::new(s.x * 260.0, s.y * 260.0, s.z * 2.2),
                        2,
                        r.seed ^ 54,
                    );
                    // Stones cut at all angles a little off the way it moves.
                    let cut = |a: f32, k: u32| {
                        let q = Vec3::new(s.x + a * s.z, s.y + a * s.z, s.z);
                        fbm3(q * Vec3::new(330.0, 330.0, 3.0), 2, r.seed ^ k)
                    };
                    let g = g.max(cut(0.32, 57)).max(cut(-0.21, 58));
                    smoothstep(0.74, 0.82, g) * smoothstep(0.2, 0.6, worn)
                };
                let thin = smoothstep(0.5, 0.66, worn) * on;
                t.albedo = mix(
                    t.albedo,
                    t.albedo * 0.6 + Vec3::new(0.06, 0.055, 0.05),
                    thin * 0.6,
                );
                t.rough = lerp(t.rough, 0.5, thin);
                // Where it stood bare for a while, thin brown rust.
                let brown = smoothstep(0.56, 0.64, worn)
                    * (1.0 - smoothstep(0.72, 0.95, worn))
                    * smoothstep(0.38, 0.62, mottle * 0.6 + broad * 0.4);
                let bare = (smoothstep(0.6, 0.7, worn) + 0.7 * score).min(1.0) * on;
                let grain = fbm3(
                    Vec3::new(s.x * 420.0, s.y * 420.0, s.z * 9.0),
                    3,
                    r.seed ^ 53,
                );
                // Soil polishes the face it slides over most.
                let shine = smoothstep(0.85, 1.35, worn);
                let steel =
                    Vec3::new(0.3, 0.292, 0.28) * (0.65 + 0.7 * grain) * (1.0 + 0.7 * shine);
                t.albedo = mix(t.albedo, steel, bare);
                t.metal = lerp(t.metal, 0.85, bare);
                t.rough = lerp(t.rough, 0.38 + 0.2 * grain - 0.1 * shine, bare);
                let brown = (brown * on * (0.3 + c)).clamp(0.0, 0.75);
                t.albedo = mix(
                    t.albedo,
                    Vec3::new(0.15, 0.085, 0.05) * (0.7 + 0.6 * grain),
                    brown,
                );
                t.metal *= 1.0 - brown;
                t.rough = lerp(t.rough, 0.82, brown);
                t.height += bare * ((grain - 0.5) * 0.00006 - 0.0001);
                // Soil smeared on just behind the bare steel.
                let soil = smoothstep(0.2, 0.55, ctx.rub)
                    * smoothstep(0.45, 0.75, broad * 0.7 + fine * 0.35)
                    * (1.0 - bare)
                    * (0.35 + 0.6 * c)
                    * l.mud.min(1.5);
                t.albedo = mix(t.albedo, Vec3::new(0.2, 0.145, 0.1), soil.clamp(0.0, 0.8));
                t.rough = lerp(t.rough, 0.95, soil.clamp(0.0, 1.0));
            }
            // Sun fade on top faces.
            let grey = Vec3::splat(luminance(t.albedo) * 1.1 + 0.02);
            t.albedo = mix(t.albedo, grey, up * c * 0.15 * l.fade);
            t.rough = lerp(t.rough, 0.6, up * c * 0.25 * l.fade);
        }
        Finish::CastIron => {
            t.albedo = tinted(r.color, &base_s, mean, 0.5);
            t.rough = lib_rough(&base_s, r.rough.max(0.75), 0.8);
            t.metal = r.metal.min(0.6);
            t.detail = detail(&base_s, 1.0);
            let rust_s = sample(r.rust, ctx.q, 0.9);
            let n2 = fbm3(ctx.p * 40.0, 4, r.seed ^ 61);
            let patches = smoothstep(
                0.55,
                1.05,
                fbm3(ctx.p * 5.0, 4, r.seed) * 0.75 + n2 * 0.35 + (1.0 - ctx.ao) * 0.4,
            ) * (0.15 + c)
                * l.rust;
            let rust_col = rust_s.map(|s| s.color).unwrap_or(mix(
                Vec3::new(0.07, 0.045, 0.034),
                Vec3::new(0.18, 0.085, 0.045),
                smoothstep(0.42, 0.62, n2),
            ));
            t.albedo = mix(t.albedo, rust_col, patches.clamp(0.0, 0.85));
        }
        Finish::BareSteel => {
            t.albedo = tinted(r.color, &base_s, mean, 0.6);
            t.rough = lib_rough(&base_s, r.rough, 0.5);
            t.detail = detail(&base_s, 0.6);
            let rust_s = sample(r.rust, ctx.q, 0.9);
            // Rust is a thin brown bloom in corners and along lower edges,
            // darker where it is old; never round orange clouds.
            let n1 = fbm3(ctx.p * 5.0, 5, r.seed);
            let n2 = fbm3(ctx.p * 46.0, 4, r.seed ^ 61);
            let sheltered = (1.0 - ctx.ao) * 0.9;
            let polished = if ctx.rub > 0.0 {
                let s = ctx.rub_c;
                let broad = fbm3(Vec3::new(s.x * 3.5, s.y * 3.5, s.z * 1.2), 4, r.seed ^ 62);
                smoothstep(
                    0.3,
                    0.75,
                    ctx.rub * 1.15 + (broad - 0.5) * 0.7 - sheltered * 0.5,
                )
            } else {
                0.0
            };
            let patches = smoothstep(0.55, 1.05, n1 * 0.75 + n2 * 0.35 + sheltered * 0.55)
                * (0.25 + 1.1 * c)
                * l.rust
                * (1.0 - 0.92 * polished);
            let rust_col = rust_s.map(|s| s.color).unwrap_or(mix(
                Vec3::new(0.075, 0.045, 0.032),
                Vec3::new(0.2, 0.09, 0.042),
                smoothstep(0.42, 0.62, n2),
            ));
            t.albedo = mix(t.albedo, rust_col, patches.clamp(0.0, 0.85));
            t.metal *= 1.0 - patches.clamp(0.0, 0.8);
            t.rough = lerp(t.rough, 0.85, patches);
            if ctx.rub > 0.0 {
                // Scoured bright by rock along its way, soil packed where
                // nothing slides.
                let s = ctx.rub_c;
                let grain = fbm3(
                    Vec3::new(s.x * 330.0, s.y * 330.0, s.z * 5.0),
                    3,
                    r.seed ^ 63,
                );
                let long = fbm3(Vec3::new(s.x * 60.0, s.y * 60.0, s.z * 1.6), 3, r.seed ^ 64);
                let steel = Vec3::new(0.36, 0.35, 0.335) * (0.55 + 0.6 * grain + 0.3 * long);
                t.albedo = mix(t.albedo, steel, polished);
                t.metal = lerp(t.metal, 0.88, polished);
                t.rough = lerp(t.rough, 0.3 + 0.28 * grain, polished);
                t.height += polished * (grain - 0.5) * 0.00008;
                let packed = smoothstep(0.35, 0.8, sheltered * 1.3 + n1 * 0.5)
                    * (1.0 - polished)
                    * (0.4 + 0.8 * c)
                    * l.mud.min(1.4);
                t.albedo = mix(
                    t.albedo,
                    Vec3::new(0.19, 0.14, 0.095) * (0.75 + 0.5 * n2),
                    packed.clamp(0.0, 0.9),
                );
                t.metal *= 1.0 - packed.clamp(0.0, 1.0);
                t.rough = lerp(t.rough, 0.97, packed);
                t.height += packed * 0.0012 * n2;
            }
            // Polished where it rubs: sharp edges.
            let polish = edge_wear(ctx, 0.004, r.seed) * 0.6;
            t.albedo = mix(t.albedo, Vec3::new(0.5, 0.49, 0.47), polish);
            t.rough = lerp(t.rough, 0.25, polish);
            t.metal = lerp(t.metal, 0.95, polish);
        }
        Finish::Chrome => {
            t.rough = lib_rough(&base_s, r.rough, 0.15).min(0.25);
            t.detail = detail(&base_s, 0.15);
        }
        Finish::Rubber => {
            t.albedo = tinted(r.color, &base_s, mean, 0.7);
            t.rough = lib_rough(&base_s, r.rough.max(0.7), 0.5);
            t.detail = detail(&base_s, 0.7);
            let grey = Vec3::splat(luminance(t.albedo) + 0.04);
            t.albedo = mix(t.albedo, grey, up * c * 0.5 * l.fade);
        }
        Finish::Leather | Finish::Fabric => {
            let fabric = r.finish == Finish::Fabric;
            t.albedo = tinted(r.color, &base_s, mean, if fabric { 0.9 } else { 0.7 });
            t.rough = lib_rough(&base_s, r.rough.max(if fabric { 0.85 } else { 0.45 }), 0.6);
            t.detail = detail(&base_s, if fabric { 0.8 } else { 1.0 });
            let (groove, stitch) = seam(ctx);
            t.height -= groove * 0.0015;
            t.ao *= 1.0 - groove * 0.55;
            let thread = mix(r.color, Vec3::splat(luminance(r.color)) * 1.6 + 0.03, 0.6);
            t.albedo = mix(t.albedo, thread, stitch);
            t.rough = lerp(t.rough, 0.75, stitch);
            t.height += stitch * 0.0004;
            // Wear where the operator sits and leans: lighter, smoother (leather) or pilled (fabric).
            let sit = up * smoothstep(0.35, 0.9, fbm2(ctx.q * 4.0, r.seed)) * c;
            if fabric {
                t.albedo = mix(t.albedo, t.albedo * 1.25 + 0.01, sit * 0.6);
            } else {
                t.albedo = mix(t.albedo, t.albedo * 1.5 + 0.02, sit * 0.5);
                t.rough = lerp(t.rough, 0.3, sit * 0.6);
                // Cracking on old seats.
                let (d1, d2, _) = worley2(ctx.q * 90.0, r.seed);
                let crack = (1.0 - smoothstep(0.0, 0.04, d2 - d1)) * smoothstep(0.6, 1.0, c) * sit;
                t.albedo = mix(t.albedo, Vec3::splat(0.12), crack);
                t.height -= crack * 0.0002;
            }
            // Stains.
            let (d1, _, id) = worley2(ctx.q * 6.0, r.seed ^ 9);
            let stain =
                (1.0 - smoothstep(0.2, 0.5, d1)) * (unit(id) < 0.15 * c) as i32 as f32 * 0.35;
            t.albedo *= 1.0 - stain;
        }
        Finish::Plastic => {
            t.albedo = tinted(r.color, &base_s, mean, 0.6);
            t.rough = lib_rough(&base_s, r.rough.max(0.5), 0.5);
            t.detail = detail(&base_s, 0.6);
            let scuff = edge_wear(ctx, 0.008, r.seed) * c * 0.6;
            t.albedo = mix(t.albedo, t.albedo * 1.6 + 0.03, scuff);
            t.rough = lerp(t.rough, 0.35, scuff);
        }
        Finish::FloorMat => {
            t.albedo = tinted(r.color, &base_s, mean, 0.6);
            t.rough = lib_rough(&base_s, 0.85, 0.5);
            t.detail = detail(&base_s, 0.5);
            // Ribs.
            let rib = smoothstep(0.35, 0.5, (ctx.q.x / 0.012).fract())
                * (1.0 - smoothstep(0.75, 0.9, (ctx.q.x / 0.012).fract()));
            t.height += rib * 0.0015;
            // Dirt packed in the grooves, boot prints on top.
            let dirt_col = Vec3::new(0.17, 0.13, 0.09);
            let groove_dirt =
                (1.0 - rib) * (0.12 + 0.4 * c) * smoothstep(0.45, 0.8, fbm2(ctx.q * 12.0, r.seed));
            let prints = footprints(ctx.q, 0.25 + 0.6 * c, r.seed) * (0.4 + 0.6 * c);
            let dust = smoothstep(0.5, 0.85, fbm2(ctx.q * 30.0, r.seed ^ 2)) * 0.2 * c;
            let d = (groove_dirt * 0.8 + prints + dust).clamp(0.0, 0.95);
            t.albedo = mix(
                t.albedo,
                dirt_col * (0.8 + 0.4 * fbm2(ctx.q * 60.0, r.seed)),
                d,
            );
            t.rough = lerp(t.rough, 0.97, d);
            t.height += prints * 0.0002;
        }
        Finish::TreadPlate => {
            let s = base_s;
            t.albedo = match &s {
                Some(s) => r.color * (luminance(s.color) / mean).clamp(0.3, 2.0),
                None => r.color,
            };
            t.rough = lib_rough(&s, r.rough, 0.6);
            t.detail = detail(&s, 1.0);
            // Raised tops polished by boots.
            let top = s.map(|s| smoothstep(0.55, 0.8, s.disp)).unwrap_or(0.0);
            t.albedo = mix(t.albedo, Vec3::new(0.45, 0.44, 0.42), top * 0.6 * (0.3 + c));
            t.metal = lerp(t.metal, 0.85, top * 0.6);
            t.rough = lerp(t.rough, 0.3, top * 0.6);
            let groove = s
                .map(|s| 1.0 - smoothstep(0.3, 0.55, s.disp))
                .unwrap_or(0.0);
            t.albedo = mix(
                t.albedo,
                Vec3::new(0.15, 0.12, 0.09),
                groove * 0.55 * c * l.dust.min(1.5),
            );
        }
        Finish::Glass => {
            // Dust film thicker at the bottom of each pane, wiper-free.
            let bottom = 1.0 - smoothstep(0.0, 0.35, ctx.chart_uv.y);
            let film = (bottom * 0.6 + smoothstep(0.55, 0.85, fbm2(ctx.q * 9.0, r.seed)) * 0.3) * c;
            t.albedo = mix(t.albedo, Vec3::new(0.35, 0.32, 0.27), film * 0.5);
            t.rough = lerp(r.rough, 0.6, film);
        }
        Finish::Screen => {
            let (col, glow) = screen(ctx.chart_uv);
            // Only the large front face is the display.
            let face = (ctx.chart_size.x * ctx.chart_size.y > 0.008) as i32 as f32;
            t.albedo = mix(Vec3::splat(0.02), col, face);
            t.glow = glow * face;
            t.rough = lerp(0.5, 0.08, face);
            t.metal = 0.0;
        }
    }

    // ---- Grime common to everything outside the cab --------------------
    if !matches!(
        r.finish,
        Finish::Screen | Finish::Leather | Finish::Fabric | Finish::FloorMat | Finish::Plastic
    ) {
        let grime = wear * (0.3 + c);
        // Dirt in cavities and under parts.
        let cav = (1.0 - ctx.ao).powf(1.4) * grime * 1.2;
        let under = (1.0 - ctx.ao_far) * grime * 0.5;
        let dirt = Vec3::new(0.06, 0.05, 0.04);
        t.albedo = mix(t.albedo, dirt, (cav + under).clamp(0.0, 0.85));
        t.rough = lerp(t.rough, 0.95, cav + under);
        t.metal *= 1.0 - (cav + under).clamp(0.0, 1.0);
        // Rain streaks on vertical faces.
        let streak_n = fbm3(
            Vec3::new(ctx.pw.x * 40.0, ctx.pw.y * 40.0, ctx.pw.z * 2.5),
            3,
            r.seed ^ 13,
        );
        let streak = smoothstep(0.6, 0.9, streak_n) * vertical * grime * 0.5 * l.streaks;
        t.albedo *= 1.0 - streak * 0.5;
        // Dust on top faces.
        let dust_n = fbm2(ctx.q * 7.0, r.seed ^ 17);
        // It gathers in corners and patches; open panels are wiped clean by
        // rain, wind and hands.
        let settled = smoothstep(0.4, 0.95, dust_n * 0.75 + (1.0 - ctx.ao) * 0.9);
        // A thin film stays everywhere it can lie, and a fainter one on the
        // sides, thicker toward the ground.
        let height = (ctx.pw.z / (2.2 * ctx.scale)).clamp(0.0, 1.0);
        // (Even with a fine grain: strong patches would look like clouds.)
        let speck = fbm3(ctx.pw * 60.0, 3, r.seed ^ 71);
        let even = (0.65 + 0.7 * dust_n) * (0.6 + 0.8 * speck);
        let film = (up * 0.3 + vertical * (1.0 - height).powi(2) * 0.3) * even;
        let film = film * smoothstep(0.02, 0.3, c) * (0.55 + 0.6 * wear).min(1.2);
        let dust = ((settled * up * up * grime + film) * l.dust).clamp(0.0, 0.8);
        t.albedo = mix(t.albedo, Vec3::new(0.38, 0.34, 0.27), dust);
        t.rough = lerp(t.rough, 0.95, dust);
        t.metal *= 1.0 - dust;
        t.height += dust * 0.0001;
        // Mud low down, splatter above it.
        let mud_s = sample(r.mud, ctx.q, 0.7);
        let mud_col = mud_s
            .map(|s| s.color * 0.55)
            .unwrap_or(Vec3::new(0.14, 0.11, 0.07));
        let mud_n = fbm3(ctx.pw * Vec3::new(9.0, 9.0, 4.0), 5, r.seed ^ 19);
        // Clods and films in corners first; open faces only in patches, and
        // edges knock it off.
        let body = smoothstep(
            0.42,
            0.85,
            low * 0.6 + mud_n * 0.85 + (1.0 - ctx.ao) * 0.75 - 0.52,
        ) * (1.0 - edge_wear(ctx, 0.012, r.seed ^ 5).clamp(0.0, 1.0) * 0.85);
        let (d1, _, id) = worley2(ctx.q * 40.0, r.seed ^ 23);
        let splat = (1.0 - smoothstep(0.1, 0.25, d1)) * (unit(id) < 0.35 * low) as i32 as f32;
        // Soil packs into corners and lies on ledges near the ground, however
        // tough the surface: this is where a working machine is never clean.
        let near = 1.0 - smoothstep(0.35 * ctx.scale, 1.9 * ctx.scale, ctx.pw.z);
        let nook = (1.0 - ctx.ao) * 1.1 + up * 0.28 + near * 0.18;
        let grit = fbm3(ctx.pw * 26.0, 4, r.seed ^ 67);
        let soil = smoothstep(0.62, 1.02, nook + (mud_n - 0.5) * 0.7 + (grit - 0.5) * 0.35)
            * near.sqrt()
            * (0.15 + 1.6 * c).min(1.0)
            * l.mud.min(1.3)
            * (1.0 - smoothstep(0.2, 0.7, ctx.rub));
        let soil_col = Vec3::new(0.2, 0.152, 0.105) * (0.7 + 0.6 * grit);
        let soil = soil.clamp(0.0, 0.92);
        t.albedo = mix(t.albedo, soil_col, soil);
        t.rough = lerp(t.rough, 0.98, soil);
        t.metal *= 1.0 - soil;
        t.height += soil * 0.0012 * grit;
        let mud = ((body + splat * 0.8) * (0.3 + 0.9 * c) * wear * l.mud).clamp(0.0, 0.95);
        t.albedo = mix(t.albedo, mud_col, mud);
        t.rough = lerp(t.rough, 1.0, mud);
        t.metal *= 1.0 - mud;
        t.height += mud * 0.0008 * mud_s.map(|s| s.disp + 0.5).unwrap_or(1.0);
        let used = smoothstep(0.02, 0.3, c) * l.mud.min(1.3);
        // Thrown up by the wheels and tracks: a film that has run down and
        // dried, thick near them, and single splashes further out.
        if ctx.splash > 0.0 && used > 0.0 {
            let sp = ctx.splash;
            let runs = fbm3(ctx.pw * Vec3::new(26.0, 26.0, 1.7), 3, r.seed ^ 81);
            let film = smoothstep(
                0.5,
                0.95,
                sp * 0.72 + (mud_n - 0.5) * 1.05 + (1.0 - ctx.ao) * 0.45 + (runs - 0.5) * 0.35,
            ) * (0.55 + 0.7 * grit);
            let mut dots = 0.0f32;
            for (k, f) in [34.0f32, 75.0, 150.0].into_iter().enumerate() {
                let (d, _, id) = worley2(ctx.q * f, r.seed ^ (91 + k as u32));
                let size = 0.05 + 0.3 * unit(id.rotate_left(7)).powi(2);
                if unit(id) < sp * sp * 0.22 {
                    dots = dots.max(1.0 - smoothstep(size * 0.7, size, d + (grit - 0.5) * 0.12));
                }
            }
            let k = ((film * 0.85 + dots * 0.5) * used).clamp(0.0, 0.8);
            let col = Vec3::new(0.2, 0.168, 0.13) * (0.65 + 0.55 * grit);
            t.albedo = mix(t.albedo, col, k);
            t.rough = lerp(t.rough, 0.97, k);
            t.metal *= 1.0 - k;
            t.height += k * 0.0005 * grit;
        }
        // Old grease pressed out round the pins, dust stuck to its rim.
        if ctx.grease > 0.0 && used > 0.0 {
            let n = fbm3(ctx.p * 55.0, 4, r.seed ^ 83);
            let g = ctx.grease;
            // Solid at the joint itself, in the gap where the parts meet.
            let black = smoothstep(
                0.62,
                0.95,
                g * 0.85 + (n - 0.5) * 0.35 + (1.0 - ctx.ao) * 0.4 * g,
            );
            // Round it a smooth grey film of dust on oil. (Never a tint of
            // the paint in patches: dark yellow reads as spots of rust.)
            let film = smoothstep(0.1, 0.9, g) * (0.75 + 0.5 * n);
            let dust = Vec3::new(0.085, 0.076, 0.064);
            t.albedo = mix(t.albedo, dust, (film * 0.42 * used).clamp(0.0, 0.5));
            t.rough = lerp(t.rough, 0.75, (film * 0.5 * used).clamp(0.0, 0.5));
            let k = (black * 0.85 * used).clamp(0.0, 0.85);
            t.albedo = mix(t.albedo, Vec3::new(0.03, 0.026, 0.022), k);
            t.rough = lerp(t.rough, 0.42 + 0.3 * n, k);
            t.metal *= 1.0 - k;
        }
        if mud > 0.3 {
            t.detail = mix(t.detail, mud_s.map(|s| s.normal).unwrap_or(Vec3::Z), mud).normalize();
        }
    }
    // Very fine variation so large panels never look flat.
    t.albedo *= 0.96 + 0.08 * value2(ctx.q * 400.0, r.seed ^ 29);
    t.albedo = t.albedo.clamp(Vec3::ZERO, Vec3::ONE);
    t.rough = t.rough.clamp(0.03, 1.0);
    t.metal = t.metal.clamp(0.0, 1.0);
    t
}
