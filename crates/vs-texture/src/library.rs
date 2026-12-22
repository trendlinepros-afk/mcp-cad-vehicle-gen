//! Online texture library: searches and downloads CC0 PBR textures from
//! ambientCG (about 2,000 materials) and Poly Haven (about 700), caches
//! them on disk, and loads them for baking. Fully automatic: nothing to
//! download by hand. Works offline with whatever is cached; without a
//! texture the baker falls back to its own procedural materials.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use vs_scene::Finish;

/// A texture choice: `"ambientcg:Leather026"` or `"polyhaven:fabric_pattern_07"`.
pub type Spec = String;

/// The default texture for each kind of surface, picked by hand from the
/// libraries (neutral colour: the material's own colour tints it).
pub fn default_for(f: Finish) -> Option<&'static str> {
    Some(match f {
        Finish::Paint => "ambientcg:Metal038",
        Finish::BareSteel => "ambientcg:Metal038",
        Finish::Chrome => "ambientcg:Metal050C",
        Finish::Rubber => "ambientcg:Rubber004",
        Finish::Leather => "ambientcg:Leather026",
        Finish::Fabric => "ambientcg:Fabric061",
        Finish::Plastic => "ambientcg:Plastic006",
        Finish::FloorMat => "ambientcg:Rubber004",
        Finish::TreadPlate => "ambientcg:DiamondPlate008A",
        Finish::Glass | Finish::Screen | Finish::CastIron => return None,
    })
}

/// How big one repeat of the texture is on the machine (metres).
pub fn default_tile(f: Finish) -> f32 {
    match f {
        Finish::Leather => 0.45,
        Finish::Fabric => 0.25,
        Finish::Plastic => 0.4,
        Finish::FloorMat => 0.6,
        Finish::TreadPlate => 0.5,
        Finish::Rubber => 0.5,
        Finish::Chrome => 0.8,
        _ => 1.2,
    }
}

pub const RUST: &str = "ambientcg:Rust009";
pub const MUD: &str = "ambientcg:Ground054";

/// One search result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Candidate {
    pub spec: Spec,
    pub name: String,
    pub category: String,
    pub tags: Vec<String>,
    pub preview_url: String,
}

/// A loaded texture set (all maps the same size, row 0 at the top).
pub struct LibTexture {
    pub spec: Spec,
    pub width: usize,
    pub height: usize,
    /// sRGB colour.
    color: Vec<[u8; 3]>,
    /// OpenGL-style normal map (+Y up), if the set has one.
    normal: Option<Vec<[u8; 3]>>,
    rough: Option<Vec<u8>>,
    ao: Option<Vec<u8>>,
    disp: Option<Vec<u8>>,
    metal: Option<Vec<u8>>,
    /// Mean colour (linear) and luminance, for tinting.
    pub mean: Vec3,
    pub mean_lum: f32,
}

/// What one texel of a library texture says.
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    /// Linear colour.
    pub color: Vec3,
    /// Tangent-space normal (+Y up in the texture).
    pub normal: Vec3,
    pub rough: Option<f32>,
    pub ao: f32,
    /// 0..1 displacement (0.5 = mid).
    pub disp: f32,
    pub metal: Option<f32>,
}

fn srgb(c: u8) -> f32 {
    vs_scene::texture::srgb_to_linear(c as f32 / 255.0)
}

impl LibTexture {
    fn idx(&self, x: i64, y: i64) -> usize {
        let w = self.width as i64;
        let h = self.height as i64;
        (y.rem_euclid(h) * w + x.rem_euclid(w)) as usize
    }

    /// Bilinear sample at texture coordinates (wrapping, +v up).
    pub fn sample(&self, uv: Vec2) -> Sample {
        let fx = uv.x * self.width as f32 - 0.5;
        let fy = (1.0 - uv.y) * self.height as f32 - 0.5;
        let (x0, y0) = (fx.floor() as i64, fy.floor() as i64);
        let (tx, ty) = (fx - fx.floor(), fy - fy.floor());
        let w = [
            (x0, y0, (1.0 - tx) * (1.0 - ty)),
            (x0 + 1, y0, tx * (1.0 - ty)),
            (x0, y0 + 1, (1.0 - tx) * ty),
            (x0 + 1, y0 + 1, tx * ty),
        ];
        let mut color = Vec3::ZERO;
        let mut normal = Vec3::ZERO;
        let (mut rough, mut ao, mut disp, mut metal) = (0.0, 0.0, 0.0, 0.0);
        for (x, y, k) in w {
            let i = self.idx(x, y);
            let c = self.color[i];
            color += Vec3::new(srgb(c[0]), srgb(c[1]), srgb(c[2])) * k;
            if let Some(n) = &self.normal {
                let n = n[i];
                normal += Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32) / 127.5 * k;
            }
            if let Some(r) = &self.rough {
                rough += r[i] as f32 / 255.0 * k;
            }
            ao += self.ao.as_ref().map(|a| a[i] as f32 / 255.0).unwrap_or(1.0) * k;
            disp += self
                .disp
                .as_ref()
                .map(|d| d[i] as f32 / 255.0)
                .unwrap_or(0.5)
                * k;
            if let Some(m) = &self.metal {
                metal += m[i] as f32 / 255.0 * k;
            }
        }
        let normal = if self.normal.is_some() {
            (normal - Vec3::ONE).normalize_or(Vec3::Z)
        } else {
            Vec3::Z
        };
        Sample {
            color,
            normal,
            rough: self.rough.as_ref().map(|_| rough),
            ao,
            disp,
            metal: self.metal.as_ref().map(|_| metal),
        }
    }
}

/// The on-disk cache and the HTTP client.
pub struct Library {
    dir: PathBuf,
    loaded: Mutex<HashMap<Spec, Option<Arc<LibTexture>>>>,
    /// Off: use only what's cached (tests, offline).
    pub online: bool,
}

/// Where downloaded textures are kept (shared by all projects).
pub fn default_cache_dir() -> PathBuf {
    std::env::var_os("VEHICLE_STUDIO_TEXTURES")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .or_else(|| std::env::var_os("XDG_CACHE_HOME"))
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
                .unwrap_or_else(std::env::temp_dir)
                .join("Vehicle Studio")
                .join("texture-library")
        })
}

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .user_agent("VehicleStudio/0.1 (texture library client)")
        .build()
        .map_err(|e| e.to_string())
}

fn get_json(url: &str) -> Result<serde_json::Value, String> {
    let r = client()?
        .get(url)
        .send()
        .map_err(|e| format!("texture library unreachable: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("texture library answered {}", r.status()));
    }
    r.json().map_err(|e| e.to_string())
}

fn get_bytes(url: &str) -> Result<Vec<u8>, String> {
    let r = client()?
        .get(url)
        .send()
        .map_err(|e| format!("download failed: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("download failed: HTTP {}", r.status()));
    }
    Ok(r.bytes().map_err(|e| e.to_string())?.to_vec())
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn safe_id(id: &str) -> Result<&str, String> {
    if !id.is_empty()
        && id.len() < 100
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        Ok(id)
    } else {
        Err(format!("bad texture id `{id}`"))
    }
}

/// Map file names to our map kinds.
fn kind_of(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    if !(n.ends_with(".jpg") || n.ends_with(".jpeg") || n.ends_with(".png")) {
        return None;
    }
    let stem = n.rsplit_once('.').map(|x| x.0).unwrap_or(&n);
    Some(
        if stem.ends_with("_color")
            || stem.contains("_diff")
            || stem.ends_with("_basecolor")
            || stem.ends_with("_albedo")
        {
            "color"
        } else if stem.ends_with("_normalgl") || stem.contains("_nor_gl") {
            "normal"
        } else if stem.ends_with("_roughness") || stem.contains("_rough") {
            "rough"
        } else if stem.ends_with("_ambientocclusion")
            || stem.ends_with("_ao")
            || stem.contains("_ao_")
        {
            "ao"
        } else if stem.ends_with("_displacement") || stem.contains("_disp") {
            "disp"
        } else if stem.ends_with("_metalness") || stem.contains("_metal") {
            "metal"
        } else {
            return None;
        },
    )
}

impl Library {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            loaded: Mutex::new(HashMap::new()),
            online: true,
        }
    }

    fn folder(&self, spec: &str) -> Result<PathBuf, String> {
        let (src, id) = spec
            .split_once(':')
            .ok_or("texture spec must be source:id")?;
        let id = safe_id(id)?;
        match src {
            "ambientcg" | "polyhaven" | "local" => Ok(self.dir.join(src).join(id)),
            _ => Err(format!("unknown texture source `{src}`")),
        }
    }

    pub fn is_cached(&self, spec: &str) -> bool {
        self.folder(spec)
            .is_ok_and(|d| d.join("color.jpg").is_file() || d.join("color.png").is_file())
    }

    /// Download a texture set into the cache (no-op when cached).
    pub fn fetch(&self, spec: &str) -> Result<PathBuf, String> {
        let dir = self.folder(spec)?;
        if self.is_cached(spec) {
            return Ok(dir);
        }
        if !self.online {
            return Err(format!("{spec} is not downloaded"));
        }
        let (src, id) = spec.split_once(':').unwrap();
        let tmp = dir.with_extension("part");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        match src {
            "ambientcg" => {
                let zip = get_bytes(&format!("https://ambientcg.com/get?file={id}_1K-JPG.zip"))?;
                let mut z =
                    zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| e.to_string())?;
                for i in 0..z.len() {
                    let mut f = z.by_index(i).map_err(|e| e.to_string())?;
                    let name = f.name().to_owned();
                    if let Some(kind) = kind_of(&name) {
                        let ext = if name.to_lowercase().ends_with(".png") {
                            "png"
                        } else {
                            "jpg"
                        };
                        let mut out = std::fs::File::create(tmp.join(format!("{kind}.{ext}")))
                            .map_err(|e| e.to_string())?;
                        std::io::copy(&mut f, &mut out).map_err(|e| e.to_string())?;
                    }
                }
            }
            "polyhaven" => {
                let files = get_json(&format!("https://api.polyhaven.com/files/{id}"))?;
                // Colour is "Diffuse" on most sets; some only have variants
                // (col_1, col_2, ...): take the first.
                let colour_key = if files.get("Diffuse").is_some() {
                    "Diffuse".to_string()
                } else {
                    let mut keys: Vec<String> = files
                        .as_object()
                        .into_iter()
                        .flatten()
                        .map(|(k, _)| k.clone())
                        .filter(|k| {
                            k.to_lowercase().starts_with("col")
                                || k.to_lowercase().starts_with("diff")
                        })
                        .collect();
                    keys.sort();
                    keys.into_iter().next().unwrap_or_default()
                };
                if let Some(url) = files[colour_key.as_str()]["1k"]["jpg"]["url"].as_str() {
                    if url.starts_with("https://dl.polyhaven.org/") {
                        std::fs::write(tmp.join("color.jpg"), get_bytes(url)?)
                            .map_err(|e| e.to_string())?;
                    }
                }
                for (key, kind) in [
                    ("nor_gl", "normal"),
                    ("Rough", "rough"),
                    ("AO", "ao"),
                    ("Displacement", "disp"),
                    ("Metal", "metal"),
                ] {
                    if let Some(url) = files[key]["1k"]["jpg"]["url"].as_str() {
                        if url.starts_with("https://dl.polyhaven.org/") {
                            std::fs::write(tmp.join(format!("{kind}.jpg")), get_bytes(url)?)
                                .map_err(|e| e.to_string())?;
                        }
                    }
                }
            }
            _ => return Err(format!("{spec} can't be downloaded")),
        }
        if !(tmp.join("color.jpg").is_file() || tmp.join("color.png").is_file()) {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(format!("{spec} has no colour map"));
        }
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::rename(&tmp, &dir).map_err(|e| e.to_string())?;
        Ok(dir)
    }

    /// Load a texture set, with the reason when it can't (for diagnostics).
    pub fn load_checked(&self, spec: &str) -> Result<Arc<LibTexture>, String> {
        let dir = self.fetch(spec)?;
        load_dir(spec, &dir).map(Arc::new)
    }

    /// Load a texture set (downloading it first if needed). Failures are
    /// remembered so a bake doesn't retry a dead download for every surface.
    pub fn load(&self, spec: &str) -> Option<Arc<LibTexture>> {
        if let Some(t) = self.loaded.lock().ok()?.get(spec) {
            return t.clone();
        }
        let t = self
            .fetch(spec)
            .ok()
            .and_then(|d| load_dir(spec, &d).ok())
            .map(Arc::new);
        self.loaded.lock().ok()?.insert(spec.to_owned(), t.clone());
        t
    }

    /// Search both libraries. `source`: "ambientcg", "polyhaven" or None for both.
    pub fn search(
        &self,
        query: &str,
        source: Option<&str>,
        limit: usize,
    ) -> Result<Vec<Candidate>, String> {
        let mut out = Vec::new();
        let mut errors = Vec::new();
        if source.is_none_or(|s| s == "ambientcg") {
            match search_ambientcg(query, limit) {
                Ok(v) => out.extend(v),
                Err(e) => errors.push(e),
            }
        }
        if source.is_none_or(|s| s == "polyhaven") {
            match search_polyhaven(query, limit) {
                Ok(v) => out.extend(v),
                Err(e) => errors.push(e),
            }
        }
        if out.is_empty() && !errors.is_empty() {
            return Err(errors.join("; "));
        }
        Ok(out)
    }
}

fn search_ambientcg(query: &str, limit: usize) -> Result<Vec<Candidate>, String> {
    let v = get_json(&format!(
        "https://ambientcg.com/api/v2/full_json?type=Material&q={}&limit={}&sort=Popular&include=tagData,imageData",
        enc(query),
        limit.clamp(1, 50)
    ))?;
    Ok(v["foundAssets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let id = a["assetId"].as_str()?;
            Some(Candidate {
                spec: format!("ambientcg:{id}"),
                name: a["displayName"].as_str().unwrap_or(id).to_owned(),
                category: a["displayCategory"].as_str().unwrap_or("").to_owned(),
                tags: a["tags"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|t| t.as_str().map(str::to_owned))
                    .collect(),
                preview_url: a["previewImage"]["256-PNG"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("https://acg-media.struffelproductions.com/file/ambientCG-Web/media/thumbnail/256-PNG/{id}.png")),
            })
        })
        .collect())
}

fn search_polyhaven(query: &str, limit: usize) -> Result<Vec<Candidate>, String> {
    let v = get_json("https://api.polyhaven.com/assets?t=textures")?;
    let words: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let mut hits: Vec<(usize, Candidate)> = v
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(id, a)| {
            let name = a["name"].as_str().unwrap_or(id);
            let tags: Vec<String> = a["tags"]
                .as_array()
                .into_iter()
                .flatten()
                .chain(a["categories"].as_array().into_iter().flatten())
                .filter_map(|t| t.as_str().map(|s| s.trim().to_lowercase()))
                .collect();
            let hay = format!("{} {} {}", id, name.to_lowercase(), tags.join(" "));
            let score = words.iter().filter(|w| hay.contains(w.as_str())).count();
            (score == words.len() && score > 0).then(|| {
                (
                    a["download_count"].as_u64().unwrap_or(0) as usize,
                    Candidate {
                        spec: format!("polyhaven:{id}"),
                        name: name.to_owned(),
                        category: a["category"].as_str().unwrap_or("").to_owned(),
                        tags,
                        preview_url: format!(
                            "https://cdn.polyhaven.com/asset_img/thumbs/{id}.png?width=256"
                        ),
                    },
                )
            })
        })
        .collect();
    hits.sort_by_key(|h| std::cmp::Reverse(h.0));
    Ok(hits.into_iter().take(limit).map(|h| h.1).collect())
}

fn load_dir(spec: &str, dir: &Path) -> Result<LibTexture, String> {
    let open = |kind: &str| -> Option<image::DynamicImage> {
        ["jpg", "png"]
            .iter()
            .map(|e| dir.join(format!("{kind}.{e}")))
            .find(|p| p.is_file())
            .and_then(|p| image::open(p).ok())
    };
    let color = open("color").ok_or("no colour map")?.to_rgb8();
    let (w, h) = (color.width(), color.height());
    let fit = |img: image::DynamicImage| {
        if img.width() == w && img.height() == h {
            img
        } else {
            img.resize_exact(w, h, image::imageops::FilterType::Triangle)
        }
    };
    let gray = |kind: &str| open(kind).map(|i| fit(i).to_luma8().into_raw());
    let normal = open("normal").map(|i| fit(i).to_rgb8().pixels().map(|p| p.0).collect::<Vec<_>>());
    let color: Vec<[u8; 3]> = color.pixels().map(|p| p.0).collect();
    let n = color.len().max(1) as f32;
    let mean = color
        .iter()
        .map(|c| Vec3::new(srgb(c[0]), srgb(c[1]), srgb(c[2])))
        .fold(Vec3::ZERO, |a, b| a + b)
        / n;
    Ok(LibTexture {
        spec: spec.to_owned(),
        width: w as usize,
        height: h as usize,
        color,
        normal,
        rough: gray("rough"),
        ao: gray("ao"),
        disp: gray("disp"),
        metal: gray("metal"),
        mean_lum: luminance(mean).max(1e-4),
        mean,
    })
}

pub fn luminance(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_map_files() {
        assert_eq!(kind_of("Leather037_1K-JPG_Color.jpg"), Some("color"));
        assert_eq!(kind_of("Leather037_1K-JPG_NormalGL.jpg"), Some("normal"));
        assert_eq!(kind_of("Leather037_1K-JPG_NormalDX.jpg"), None);
        assert_eq!(kind_of("x_1K-JPG_Roughness.jpg"), Some("rough"));
        assert_eq!(kind_of("x_1K-JPG_AmbientOcclusion.jpg"), Some("ao"));
        assert_eq!(kind_of("bi_stretch_diff_1k.jpg"), Some("color"));
        assert_eq!(kind_of("Leather037.png"), None);
        assert_eq!(kind_of("x.usdc"), None);
    }

    #[test]
    fn rejects_bad_specs() {
        let lib = Library::new(std::env::temp_dir().join("vs-tex-test"));
        assert!(lib.folder("ambientcg:../../etc").is_err());
        assert!(lib.folder("evil:Leather026").is_err());
        assert!(lib.folder("ambientcg:Leather026").is_ok());
    }

    #[test]
    fn loads_a_local_set_and_samples_it() {
        let dir = std::env::temp_dir().join(format!("vs-tex-local-{}", std::process::id()));
        let set = dir.join("local").join("Test01");
        std::fs::create_dir_all(&set).unwrap();
        image::RgbImage::from_pixel(8, 8, image::Rgb([200, 100, 50]))
            .save(set.join("color.png"))
            .unwrap();
        image::RgbImage::from_pixel(8, 8, image::Rgb([128, 128, 255]))
            .save(set.join("normal.png"))
            .unwrap();
        let mut lib = Library::new(dir.clone());
        lib.online = false;
        let t = lib.load("local:Test01").unwrap();
        let s = t.sample(Vec2::new(0.3, 0.7));
        assert!((s.color.x - srgb(200)).abs() < 1e-3);
        assert!(s.normal.z > 0.99);
        assert!(lib.load("ambientcg:NotThere").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
