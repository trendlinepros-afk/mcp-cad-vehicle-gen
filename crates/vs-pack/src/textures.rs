//! Textured packs: one set of pictures for the whole machine, in the
//! game's four layers. Each baked surface's square of texture is packed
//! into one power-of-two sheet (its UVs moved with it); the clean bake is
//! the base layer, and what the weathered bakes add on top of it becomes
//! the wear and dirt layers (their alpha: where they show), so no dirt is
//! baked into the base colour.

use std::collections::{BTreeMap, HashMap};

/// One surface's maps from the three bakes, RGBA8, `size` square:
/// sRGB albedo clean, with wear only, with dirt only; the clean bake's
/// tangent-space normal (OpenGL) and occlusion/roughness/metal.
pub struct Layered {
    pub size: u32,
    pub base: Vec<u8>,
    pub wear: Vec<u8>,
    pub dirt: Vec<u8>,
    pub normal: Vec<u8>,
    pub orm: Vec<u8>,
}

/// Baked maps for a textured pack: by texture key, and each scene
/// surface's key as (node, surface).
#[derive(Default)]
pub struct TextureInput {
    pub maps: HashMap<u64, Layered>,
    pub key_of: HashMap<(usize, usize), u64>,
}

/// The packed sheet: where each key's square went (x, y, side) and the
/// files for the pack's `textures/` folder.
pub struct Atlas {
    /// Width; the height is `height` (the width or half of it).
    pub size: u32,
    pub height: u32,
    pub place: HashMap<u64, (u32, u32, u32)>,
    pub files: Vec<(String, Vec<u8>)>,
}

pub const MAX_SIDE: u32 = 4096;

fn png(w: u32, h: u32, rgba: &[u8], channels: u8) -> Vec<u8> {
    let mut out = Vec::new();
    // The top `h` rows.
    let rgba = &rgba[..(w * h * 4) as usize];
    let data: Vec<u8> = match channels {
        1 => rgba.chunks_exact(4).map(|p| p[0]).collect(),
        3 => rgba
            .chunks_exact(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect(),
        _ => rgba.to_vec(),
    };
    let kind = match channels {
        1 => image::ExtendedColorType::L8,
        3 => image::ExtendedColorType::Rgb8,
        _ => image::ExtendedColorType::Rgba8,
    };
    image::write_buffer_with_format(
        &mut std::io::Cursor::new(&mut out),
        &data,
        w,
        h,
        kind,
        image::ImageFormat::Png,
    )
    .expect("png");
    out
}

/// Halve a square RGBA map (2 x 2 average).
fn halve(src: &[u8], size: u32) -> Vec<u8> {
    let (s, h) = (size as usize, (size / 2) as usize);
    let mut out = vec![0u8; h * h * 4];
    for y in 0..h {
        for x in 0..h {
            for c in 0..4 {
                let v: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .iter()
                    .map(|(dx, dy)| src[((2 * y + dy) * s + 2 * x + dx) * 4 + c] as u32)
                    .sum();
                out[(y * h + x) * 4 + c] = (v / 4) as u8;
            }
        }
    }
    out
}

/// Resample a square RGBA map to `to` a side (area average).
fn resample(src: &[u8], size: u32, to: u32) -> Vec<u8> {
    let (s, t) = (size as usize, to as usize);
    let mut out = vec![0u8; t * t * 4];
    let r = s as f32 / t as f32;
    for y in 0..t {
        let (y0, y1) = (
            (y as f32 * r) as usize,
            (((y + 1) as f32 * r).ceil() as usize).min(s),
        );
        for x in 0..t {
            let (x0, x1) = (
                (x as f32 * r) as usize,
                (((x + 1) as f32 * r).ceil() as usize).min(s),
            );
            let mut acc = [0u32; 4];
            for yy in y0..y1 {
                for xx in x0..x1 {
                    for (c, a) in acc.iter_mut().enumerate() {
                        *a += src[(yy * s + xx) * 4 + c] as u32;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)).max(1) as u32;
            for c in 0..4 {
                out[(y * t + x) * 4 + c] = (acc[c] / n) as u8;
            }
        }
    }
    out
}

/// The power of two at or below `n`.
fn floor_pow2(n: u32) -> u32 {
    if n.is_power_of_two() {
        n
    } else {
        n.next_power_of_two() / 2
    }
}

/// Interleave bits: the n-th square of a side in Z order.
fn morton(n: u32) -> (u32, u32) {
    let (mut x, mut y) = (0, 0);
    for b in 0..16 {
        x |= ((n >> (2 * b)) & 1) << b;
        y |= ((n >> (2 * b + 1)) & 1) << b;
    }
    (x, y)
}

/// Pack the squares of `keys` into one sheet, at most 4096 a side
/// (everything halved until it fits), and write the layer pictures.
pub fn atlas(input: &TextureInput, keys: &[u64]) -> Result<Atlas, String> {
    let mut sizes: BTreeMap<u64, u32> = BTreeMap::new();
    for k in keys {
        let m = input
            .maps
            .get(k)
            .ok_or("a surface has no baked maps: bake again")?;
        if m.size < 4 {
            return Err(format!("a baked map is only {} px", m.size));
        }
        sizes.insert(*k, floor_pow2(m.size));
    }
    if sizes.is_empty() {
        return Err("nothing to texture: no painted surface has baked maps".into());
    }
    let mut shift = 0u32;
    let side = loop {
        let area: u64 = sizes
            .values()
            .map(|s| ((s >> shift).max(4) as u64).pow(2))
            .sum();
        let side = ((area as f64).sqrt().ceil() as u32).next_power_of_two();
        if side <= MAX_SIDE {
            break side;
        }
        shift += 1;
    };
    // Largest first: each lands on a multiple of its own size (Z order).
    let mut order: Vec<(u64, u32)> = sizes
        .iter()
        .map(|(k, s)| (*k, (s >> shift).max(4)))
        .collect();
    order.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut place = HashMap::new();
    let mut used: u64 = 0;
    for (k, s) in &order {
        let n = (used / (*s as u64 * *s as u64)) as u32;
        let (cx, cy) = morton(n);
        place.insert(*k, (cx * s, cy * s, *s));
        used += (*s as u64).pow(2);
    }
    // Z order fills the top half first: crop it when the bottom is empty.
    let height = if used <= (side as u64).pow(2) / 2 && side > 4 {
        side / 2
    } else {
        side
    };
    let a = side as usize;
    let mut sheets: Vec<Vec<u8>> = vec![vec![0u8; a * a * 4]; 5];
    // Empty space: neutral normal, mid roughness, no wear or dirt.
    for p in sheets[3].chunks_exact_mut(4) {
        p.copy_from_slice(&[128, 128, 255, 255]);
    }
    for p in sheets[4].chunks_exact_mut(4) {
        p.copy_from_slice(&[255, 128, 0, 255]);
    }
    for (k, &(x0, y0, s)) in &place {
        let m = &input.maps[k];
        let mut maps = [
            m.base.clone(),
            m.wear.clone(),
            m.dirt.clone(),
            m.normal.clone(),
            m.orm.clone(),
        ];
        let mut size = m.size;
        if !size.is_power_of_two() {
            let to = floor_pow2(size);
            for mm in &mut maps {
                *mm = resample(mm, size, to);
            }
            size = to;
        }
        while size > s {
            for mm in &mut maps {
                *mm = halve(mm, size);
            }
            size /= 2;
        }
        let s = s as usize;
        for y in 0..s {
            for (i, mm) in maps.iter().enumerate() {
                let src = &mm[y * s * 4..(y + 1) * s * 4];
                let at = ((y0 as usize + y) * a + x0 as usize) * 4;
                sheets[i][at..at + s * 4].copy_from_slice(src);
            }
        }
    }
    // Wear and dirt: their colour where they differ from the clean base.
    let layer = |w: &[u8]| -> Vec<u8> {
        let mut out = w.to_vec();
        for (o, b) in out.chunks_exact_mut(4).zip(sheets[0].chunks_exact(4)) {
            let d = (0..3)
                .map(|c| (o[c] as i32 - b[c] as i32).unsigned_abs())
                .max()
                .unwrap_or(0);
            // Only real change shows: below ~3% it's the bake's own noise
            // and the overall fade, which the game does itself.
            o[3] = ((d.saturating_sub(8)) * 8).min(255) as u8;
        }
        out
    };
    let wear = layer(&sheets[1]);
    let dirt = layer(&sheets[2]);
    // Roughness and metal from the ORM map's green and blue, each its own
    // picture read from red.
    let channel = |c: usize| -> Vec<u8> {
        sheets[4]
            .chunks_exact(4)
            .flat_map(|p| [p[c], p[c], p[c], 255])
            .collect()
    };
    let files = vec![
        (
            "textures/base_c.png".to_string(),
            png(side, height, &sheets[0], 3),
        ),
        (
            "textures/base_r.png".to_string(),
            png(side, height, &channel(1), 1),
        ),
        (
            "textures/base_m.png".to_string(),
            png(side, height, &channel(2), 1),
        ),
        (
            "textures/base_n.png".to_string(),
            png(side, height, &sheets[3], 3),
        ),
        (
            "textures/wear_c.png".to_string(),
            png(side, height, &wear, 4),
        ),
        (
            "textures/dirt_c.png".to_string(),
            png(side, height, &dirt, 4),
        ),
    ];
    Ok(Atlas {
        size: side,
        height,
        place,
        files,
    })
}

/// The sheet's `textures` block for these materials.
pub fn sheet_block(materials: &[String]) -> serde_json::Value {
    serde_json::json!({
        "mapping": "uv",
        "normal_format": "opengl",
        "materials": materials,
        "base": {
            "color": "textures/base_c.png",
            "roughness": "textures/base_r.png",
            "metallic": "textures/base_m.png",
            "normal": "textures/base_n.png"
        },
        "wear": { "color": "textures/wear_c.png", "roughness": 0.85, "amount": 1.0 },
        "dirt": { "color": "textures/dirt_c.png", "roughness": 0.95, "amount": 1.0 }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(size: u32, v: [u8; 4]) -> Vec<u8> {
        (0..size * size).flat_map(|_| v).collect()
    }

    #[test]
    fn squares_pack_without_overlap_and_layers_hold_only_the_difference() {
        let mut input = TextureInput::default();
        for (k, s) in [
            (1u64, 256u32),
            (2, 128),
            (3, 176),
            (4, 64),
            (5, 64),
            (6, 64),
        ] {
            let base = flat(s, [100, 90, 80, 255]);
            let mut wear = base.clone();
            // Wear on the first row only.
            for p in wear[..(s * 4) as usize].chunks_exact_mut(4) {
                p[0] = 200;
            }
            input.maps.insert(
                k,
                Layered {
                    size: s,
                    base: base.clone(),
                    wear,
                    dirt: base,
                    normal: flat(s, [128, 128, 255, 255]),
                    orm: flat(s, [255, 120, 10, 255]),
                },
            );
        }
        let keys: Vec<u64> = input.maps.keys().copied().collect();
        let a = atlas(&input, &keys).unwrap();
        assert_eq!((a.size, a.height), (512, 256));
        let rects: Vec<_> = a.place.values().collect();
        for (i, p) in rects.iter().enumerate() {
            assert!(p.0 + p.2 <= a.size && p.1 + p.2 <= a.height);
            for q in &rects[i + 1..] {
                let apart =
                    p.0 + p.2 <= q.0 || q.0 + q.2 <= p.0 || p.1 + p.2 <= q.1 || q.1 + q.2 <= p.1;
                assert!(apart, "{p:?} overlaps {q:?}");
            }
        }
        let read = |name: &str| {
            let f = &a.files.iter().find(|f| f.0 == name).unwrap().1;
            image::load_from_memory(f).unwrap().to_rgba8()
        };
        // Wear shows on the first row of a square, nowhere else; dirt nowhere.
        let (x, y, _) = a.place[&1];
        let wear = read("textures/wear_c.png");
        assert!(wear.get_pixel(x + 5, y).0[3] > 200);
        assert_eq!(wear.get_pixel(x + 5, y + 9).0[3], 0);
        let dirt = read("textures/dirt_c.png");
        assert!(dirt.pixels().all(|p| p.0[3] == 0));
        // Roughness picture: the ORM's green, in red.
        assert_eq!(
            read("textures/base_r.png").get_pixel(x + 3, y + 3).0[0],
            120
        );
    }
}
